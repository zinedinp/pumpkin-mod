//! Host runtime for native (`cdylib`) WIT mod modules called sequentially.
//!
//! [`bindgen!`] generates a native world's host bindings in the sequential mode that Pumpkin's
//! `pumpkin-native-wit` dropped: each export call takes the caller's Wasmtime store, installs it on
//! the current thread ([`install_store`]), and the library's host imports run straight on that
//! store ([`with_active_store`]), one call at a time. That keeps an import at a function call
//! instead of a hop to the concurrent bridge.
//!
//! The generated code calls this crate for those store and resource-handle helpers, and
//! `pumpkin_native_wit` for everything else (loading, allocator, traps, metadata checks): depend
//! on both. [`exports_native_wit_world`] tells which worlds a library exports before loading it.

use std::any::TypeId;
use std::cell::Cell;

pub use pumpkin_mod_native_macro::bindgen;

mod metadata;

pub use metadata::exports_native_wit_world;

thread_local! {
    static ACTIVE_STORE: Cell<Option<(*mut (), TypeId)>> = const { Cell::new(None) };
}

/// Restores the thread-local active Wasmtime store pointer on drop.
#[doc(hidden)]
pub struct StoreGuard(Option<(*mut (), TypeId)>);

impl Drop for StoreGuard {
    fn drop(&mut self) {
        ACTIVE_STORE.set(self.0);
    }
}

/// Installs `store` on the current thread for the duration of a synchronous native guest export.
///
/// # Safety
/// The returned [`StoreGuard`] must drop before `store` goes out of scope.
#[doc(hidden)]
#[must_use]
pub unsafe fn install_store<T: 'static>(
    store: &mut wasmtime::StoreContextMut<'_, T>,
) -> StoreGuard {
    let entry = (std::ptr::from_mut(store).cast::<()>(), TypeId::of::<T>());
    StoreGuard(ACTIVE_STORE.replace(Some(entry)))
}

/// Temporarily takes the active Wasmtime store from thread-local storage for a host import call.
///
/// Replacing the slot with `None` while `f` executes prevents overlapping `&mut StoreContextMut`
/// borrows when a host import re-enters the guest through `StoreExecutor` (`pump_blocking` /
/// `pump_reentry`).
///
/// # Safety
/// Must be called from a native import callback invoked synchronously inside [`install_store`]
/// for the same store data type `T`.
#[doc(hidden)]
#[expect(
    clippy::panic,
    reason = "calling a native WIT import without an installed store or with a mismatched store type is an unrecoverable ABI violation"
)]
pub unsafe fn with_active_store<T: 'static, R>(
    import_name: &str,
    f: impl FnOnce(&mut wasmtime::StoreContextMut<'_, T>) -> R,
) -> R {
    let entry = ACTIVE_STORE.replace(None).unwrap_or_else(|| {
        panic!(
            "native WIT plugin called import `{import_name}` on a thread with no active store; \
             host imports may only be called during an active plugin export"
        )
    });
    let _restore = StoreGuard(Some(entry));
    assert_eq!(
        entry.1,
        TypeId::of::<T>(),
        "native WIT import `{import_name}` store data type mismatch"
    );
    // SAFETY: `entry.0` came from `install_store::<T>` on an enclosing stack frame of this
    // thread, `TypeId` matches `T`, and `ACTIVE_STORE` was cleared above so no other mutable
    // reference to this `StoreContextMut` exists during `f`.
    let store = unsafe { &mut *entry.0.cast::<wasmtime::StoreContextMut<'_, T>>() };
    f(store)
}

/// Bit set on sequential native wire handles passed to a guest as `borrow<T>`.
///
/// `wit-bindgen` wraps borrowed imported handles in a temporary `Drop` value and calls
/// `[resource-drop]` when the export returns; the host ignores `[resource-drop]` for handles
/// carrying this bit so the host's owned `ResourceTable` entry stays alive until the host drops it.
const BORROW_HANDLE_BIT: u32 = 1 << 31;

/// Bitmask for the 31-bit 1-indexed resource rep stored inside a sequential native handle.
const SEQ_REP_MASK: u32 = !BORROW_HANDLE_BIT;

/// Maximum 0-indexed `ResourceTable` rep representable in a sequential native handle.
const MAX_SEQ_REP: u32 = SEQ_REP_MASK - 1;

/// Returns whether a sequential wire handle was created for a `borrow<T>` parameter.
#[doc(hidden)]
#[must_use]
pub const fn handle_is_borrow(handle: u32) -> bool {
    (handle & BORROW_HANDLE_BIT) != 0
}

/// Converts a 1-indexed wire resource handle into a 0-indexed `ResourceTable` rep.
#[doc(hidden)]
#[must_use]
#[expect(
    clippy::expect_used,
    reason = "handle 0 is explicitly invalid in the Component Model Canonical ABI"
)]
pub const fn handle_to_rep(handle: u32) -> u32 {
    (handle & SEQ_REP_MASK)
        .checked_sub(1)
        .expect("native WIT plugin passed invalid resource handle 0")
}

/// Converts a 0-indexed `ResourceTable` rep into a 1-indexed owned wire resource handle.
#[doc(hidden)]
#[must_use]
#[expect(
    clippy::expect_used,
    reason = "reps exceeding MAX_SEQ_REP are unrecoverable"
)]
pub fn rep_to_handle(rep: u32) -> u32 {
    assert!(
        rep <= MAX_SEQ_REP,
        "resource table rep {rep} exceeds 31-bit sequential native handle limit"
    );
    rep.checked_add(1).expect("rep within MAX_SEQ_REP")
}

/// Converts a 0-indexed `ResourceTable` rep into a 1-indexed borrowed wire resource handle.
#[doc(hidden)]
#[must_use]
pub fn rep_to_borrow_handle(rep: u32) -> u32 {
    BORROW_HANDLE_BIT | rep_to_handle(rep)
}

#[cfg(test)]
mod tests {
    use super::{
        MAX_SEQ_REP, handle_is_borrow, handle_to_rep, install_store, rep_to_borrow_handle,
        rep_to_handle, with_active_store,
    };
    use wasmtime::AsContextMut as _;

    #[test]
    fn handles_round_trip_without_zero() {
        assert_eq!(rep_to_handle(0), 1);
        assert_eq!(handle_to_rep(1), 0);
        assert!(!handle_is_borrow(rep_to_handle(41)));
        assert_eq!(handle_to_rep(rep_to_handle(41)), 41);

        let borrowed = rep_to_borrow_handle(41);
        assert!(handle_is_borrow(borrowed));
        assert_eq!(handle_to_rep(borrowed), 41);
    }

    #[test]
    fn largest_rep_round_trips() {
        let owned = rep_to_handle(MAX_SEQ_REP);
        assert!(!handle_is_borrow(owned));
        assert_eq!(handle_to_rep(owned), MAX_SEQ_REP);
        assert_eq!(
            handle_to_rep(rep_to_borrow_handle(MAX_SEQ_REP)),
            MAX_SEQ_REP
        );
    }

    #[test]
    #[should_panic(expected = "invalid resource handle 0")]
    fn handle_zero_is_rejected() {
        let _ = handle_to_rep(0);
    }

    #[test]
    #[should_panic(expected = "exceeds 31-bit sequential native handle limit")]
    fn rep_past_31_bits_is_rejected() {
        let _ = rep_to_handle(MAX_SEQ_REP + 1);
    }

    #[test]
    fn active_store_is_taken_for_the_import_and_restored() {
        let engine = wasmtime::Engine::default();
        let mut store = wasmtime::Store::new(&engine, 7u32);
        let mut ctx = store.as_context_mut();
        // SAFETY: the guard drops at the end of this block, before `ctx`.
        let _guard = unsafe { install_store(&mut ctx) };
        for expected in [7, 8] {
            // SAFETY: called on the thread that installed a `u32` store, which is still alive.
            let seen = unsafe {
                with_active_store::<u32, _>("test#outer", |store| {
                    *store.data_mut() += 1;
                    *store.data() - 1
                })
            };
            assert_eq!(seen, expected);
        }
    }

    #[test]
    #[should_panic(expected = "no active store")]
    fn import_without_store_is_rejected() {
        // SAFETY: no store is installed, which the call reports by panicking.
        unsafe { with_active_store::<u32, _>("test#none", |_| ()) };
    }

    #[test]
    #[should_panic(expected = "no active store")]
    fn nested_import_does_not_alias_the_store() {
        let engine = wasmtime::Engine::default();
        let mut store = wasmtime::Store::new(&engine, 0u32);
        let mut ctx = store.as_context_mut();
        // SAFETY: the guard drops at the end of this function, before `ctx`.
        let _guard = unsafe { install_store(&mut ctx) };
        // SAFETY: a `u32` store is installed on this thread; the nested call finds it taken.
        unsafe {
            with_active_store::<u32, _>("test#outer", |_| {
                with_active_store::<u32, _>("test#inner", |_| ());
            });
        }
    }

    #[test]
    #[should_panic(expected = "store data type mismatch")]
    fn mismatched_store_type_is_rejected() {
        let engine = wasmtime::Engine::default();
        let mut store = wasmtime::Store::new(&engine, 0u32);
        let mut ctx = store.as_context_mut();
        // SAFETY: the guard drops at the end of this function, before `ctx`.
        let _guard = unsafe { install_store(&mut ctx) };
        // SAFETY: the type check runs before the store pointer is used.
        unsafe { with_active_store::<u64, _>("test#typed", |_| ()) };
    }
}
