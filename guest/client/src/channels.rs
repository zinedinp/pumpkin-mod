//! The mod's channels (`wit/client/deps/channels`), as its
//! `data/<ns>/channels/*.toml` define them. The host negotiates them at
//! login, encodes and decodes the packets and checks them against the spec.
//! Send with [`send`]; packets arrive as the `packet` event, and the
//! `channels` event says which are active after a join.
//!
//! Server counterpart: `pumpkin_mod_server::channels`.

pub use crate::wit::mod_client::channels::channels::{active, send};
pub use crate::wit::mod_client::channels::types::{Field, Negotiated, Packet, Scalar, Value};

/// A packet named `name` with `fields`.
#[must_use]
pub fn packet<'a>(name: &str, fields: impl IntoIterator<Item = (&'a str, Value)>) -> Packet {
    Packet {
        name: name.to_owned(),
        fields: fields
            .into_iter()
            .map(|(name, value)| Field {
                name: name.to_owned(),
                value,
            })
            .collect(),
    }
}

/// The value of field `name` of `packet`.
#[must_use]
pub fn field<'a>(packet: &'a Packet, name: &str) -> Option<&'a Value> {
    packet
        .fields
        .iter()
        .find(|field| field.name == name)
        .map(|field| &field.value)
}
