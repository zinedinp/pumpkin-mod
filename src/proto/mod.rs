//! Melon's plugin channels between its clients and a Pumpkin server with
//! the mod host: the payloads only. The server's handlers live in the mod
//! host, the client's in Melon.

pub mod look;
pub mod mod_list;
pub mod mods;
pub mod movement;
pub mod swap;
pub(crate) mod wire;
