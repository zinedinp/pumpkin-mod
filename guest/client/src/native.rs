//! The entry points pumpkin-native-wit looks for in a native module library
//! (`cdylib` on a non-WASM target): the allocator the host copies arguments
//! with, and where the host hands in the functions behind the imports.
//! WASM components need neither.

use core::ptr::NonNull;

/// The host's context pointer, passed back to its resolver as is.
struct Context(*mut ());

// SAFETY: the host hands a context that is valid from any thread for as long
// as the library is loaded.
unsafe impl Send for Context {}
// SAFETY: as for `Send`; the resolver only reads it.
unsafe impl Sync for Context {}

/// Allocates or resizes guest memory for the host, as `cabi_realloc` does
/// in a component.
///
/// # Safety
/// The canonical ABI's `cabi_realloc` contract: `old_ptr`/`old_len`/`align`
/// describe an allocation of this library, or `old_ptr` is null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __pumpkin_native_wit_cabi_realloc(
    old_ptr: *mut u8,
    old_len: usize,
    align: usize,
    new_len: usize,
) -> *mut u8 {
    // SAFETY: forwarded unchanged; the caller keeps the contract.
    unsafe { wit_bindgen::rt::cabi_realloc(old_ptr, old_len, align, new_len) }
}

/// Registers the host's import resolver. The host calls it once per world
/// it loads from this library; each resolver answers for its own imports.
///
/// # Safety
/// `resolver` and `ctx` stay valid while the library is loaded, and the
/// resolver may be called from any thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __pumpkin_native_wit_set_import_resolver(
    resolver: unsafe extern "C" fn(*mut (), *const u8, usize, *const u8, usize) -> *mut (),
    ctx: *mut (),
) {
    let ctx = Context(ctx);
    // SAFETY: the caller keeps `resolver` and `ctx` valid for the library's life.
    unsafe {
        wit_bindgen::rt::register_import_resolver(move |module, name| {
            let ctx = &ctx;
            NonNull::new(resolver(
                ctx.0,
                module.as_ptr(),
                module.len(),
                name.as_ptr(),
                name.len(),
            ))
        });
    }
}
