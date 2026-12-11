//! Packets of a [`ChannelSpec`] to bytes and back: the header word, then
//! the fields in spec order. Modules see [`Packet`]s; the host does the
//! bytes.

use super::spec::{Bits, ChannelSpec, Direction, FieldSpec, MAX_PAYLOAD, PacketSpec, Type};
use crate::proto::wire::{read_var_int, read_var_long, take, write_var_int, write_var_long};

/// One value of a field, as the WIT `scalar` has it.
#[derive(Clone, Debug, PartialEq)]
pub enum Scalar {
    Bool(bool),
    Signed(i64),
    Unsigned(u64),
    Float(f64),
    Text(String),
    Bytes(Vec<u8>),
    /// `8-4-4-4-12` hex digits.
    Uuid(String),
    Pos(i32, i32, i32),
}

/// A field's value: one, or a list's.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    One(Scalar),
    Many(Vec<Scalar>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    pub name: String,
    pub value: Value,
}

/// A packet by name, its fields by name.
#[derive(Clone, Debug, PartialEq)]
pub struct Packet {
    pub name: String,
    pub fields: Vec<Field>,
}

impl Packet {
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&Value> {
        self.fields
            .iter()
            .find(|f| f.name == name)
            .map(|f| &f.value)
    }
}

/// Which side a packet comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sender {
    Client,
    Server,
}

impl Direction {
    const fn allows(self, from: Sender) -> bool {
        matches!(
            (self, from),
            (Self::Both, _) | (Self::ToClient, Sender::Server) | (Self::ToServer, Sender::Client)
        )
    }
}

fn gated(feature: Option<usize>, present: u64) -> bool {
    feature.is_none_or(|i| present >> i & 1 == 1)
}

/// `packet` as `from` sends it on `spec`'s channel, with the features in
/// `active` (bits as [`ChannelSpec::feature_bits`]). Fields of features
/// that are not active are left out, given or not.
///
/// # Errors
/// An unknown packet or field, a missing one, a value that does not fit its
/// type, the wrong direction, or more than [`MAX_PAYLOAD`] bytes.
pub fn encode(
    spec: &ChannelSpec,
    packet: &Packet,
    active: u64,
    from: Sender,
) -> Result<Vec<u8>, String> {
    let packet_spec = spec
        .packet(&packet.name)
        .ok_or_else(|| format!("{}: no packet `{}`", spec.name, packet.name))?;
    if !packet_spec.direction.allows(from) {
        return Err(format!(
            "{}: `{}` is not sent this way",
            spec.name, packet.name
        ));
    }
    let known = |name: &str| {
        packet_spec.fields.iter().any(|f| match f {
            FieldSpec::One { name: n, .. } | FieldSpec::List { name: n, .. } => n == name,
            FieldSpec::Packed { bits, .. } => bits.iter().any(|b| b.name == name),
        })
    };
    if let Some(field) = packet.fields.iter().find(|f| !known(&f.name)) {
        return Err(format!("`{}` has no field `{}`", packet.name, field.name));
    }
    let active = active & spec.feature_bits(&spec.features);
    let mut body = Vec::new();
    for field in &packet_spec.fields {
        write_field(&mut body, field, packet, active)
            .map_err(|e| format!("`{}`: {e}", packet.name))?;
    }
    let header = &spec.header;
    let mut word = header.kind.put(0, packet_spec.kind);
    if let Some((mask, value)) = header.magic {
        word = mask.put(word, value);
    }
    if let Some(mask) = header.version {
        word = mask.put(word, spec.version.major);
    }
    if let Some(mask) = header.features {
        word = mask.put(word, active);
    }
    if let Some(mask) = header.length {
        let len = body.len() as u64;
        if len > mask.max() {
            return Err(format!(
                "`{}`: {len} bytes do not fit the length mask",
                packet.name
            ));
        }
        word = mask.put(word, len);
    }
    let mut out = word.to_be_bytes()[8 - header.bytes..].to_vec();
    out.extend_from_slice(&body);
    if out.len() > MAX_PAYLOAD {
        return Err(format!(
            "`{}`: {} bytes, more than {MAX_PAYLOAD}",
            packet.name,
            out.len()
        ));
    }
    Ok(out)
}

/// Reads a packet `from` sent on `spec`'s channel, which may use the
/// features in `active`.
///
/// # Errors
/// A wrong magic, major version or length, an unknown kind, the wrong
/// direction, a feature not agreed on, or a body that does not read.
pub fn decode(
    spec: &ChannelSpec,
    data: &[u8],
    active: u64,
    from: Sender,
) -> Result<Packet, String> {
    let header = &spec.header;
    if data.len() < header.bytes {
        return Err("shorter than the header".into());
    }
    let (head, mut body) = data.split_at(header.bytes);
    let word = head
        .iter()
        .fold(0u64, |word, byte| word << 8 | u64::from(*byte));
    if let Some((mask, value)) = header.magic
        && mask.get(word) != value
    {
        return Err(format!("magic {:#x}, not {value:#x}", mask.get(word)));
    }
    if let Some(mask) = header.version {
        let major = mask.get(word);
        if major != spec.version.major & mask.max() {
            return Err(format!(
                "protocol version {major}, not {}",
                spec.version.major
            ));
        }
    }
    let kind = header.kind.get(word);
    let packet_spec = spec
        .packets
        .iter()
        .find(|p| p.kind == kind)
        .ok_or_else(|| format!("no packet of kind {kind:#x}"))?;
    if !packet_spec.direction.allows(from) {
        return Err(format!("`{}` is not sent this way", packet_spec.name));
    }
    let present = match header.features {
        Some(mask) => {
            let present = mask.get(word);
            if present & !active != 0 {
                return Err(format!("features {present:#b}, agreed on {active:#b}"));
            }
            present
        }
        None => active,
    };
    if let Some(mask) = header.length {
        let len = mask.get(word);
        if len != body.len() as u64 {
            return Err(format!("length {len}, body {}", body.len()));
        }
    }
    let fields = read_fields(packet_spec, &mut body, present)
        .map_err(|e| format!("`{}`: {e}", packet_spec.name))?;
    if !body.is_empty() {
        return Err(format!(
            "`{}`: {} bytes left over",
            packet_spec.name,
            body.len()
        ));
    }
    Ok(Packet {
        name: packet_spec.name.clone(),
        fields,
    })
}

fn write_field(
    out: &mut Vec<u8>,
    field: &FieldSpec,
    packet: &Packet,
    active: u64,
) -> Result<(), String> {
    let value = |name: &str| {
        packet
            .get(name)
            .ok_or_else(|| format!("field `{name}` missing"))
    };
    match field {
        FieldSpec::One { name, ty, feature } => {
            if gated(*feature, active) {
                let Value::One(scalar) = value(name)? else {
                    return Err(format!("field `{name}` is one value, not a list"));
                };
                write_scalar(out, *ty, scalar).map_err(|e| format!("field `{name}`: {e}"))?;
            }
        }
        FieldSpec::List {
            name,
            of,
            max,
            feature,
        } => {
            if gated(*feature, active) {
                let Value::Many(list) = value(name)? else {
                    return Err(format!("field `{name}` is a list"));
                };
                if list.len() > *max {
                    return Err(format!(
                        "field `{name}`: {} values, at most {max}",
                        list.len()
                    ));
                }
                write_var_int(out, list.len() as i32);
                for scalar in list {
                    write_scalar(out, *of, scalar).map_err(|e| format!("field `{name}`: {e}"))?;
                }
            }
        }
        FieldSpec::Packed {
            word,
            bits,
            feature,
        } => {
            if gated(*feature, active) {
                let packed = pack(bits, packet, active)?;
                write_scalar(out, *word, &Scalar::Unsigned(packed))?;
            }
        }
    }
    Ok(())
}

fn pack(bits: &[Bits], packet: &Packet, active: u64) -> Result<u64, String> {
    let mut word = 0;
    for bit in bits.iter().filter(|b| gated(b.feature, active)) {
        let name = &bit.name;
        let Some(Value::One(scalar)) = packet.get(name) else {
            return Err(format!("field `{name}` missing"));
        };
        let value = match scalar {
            Scalar::Bool(b) => u64::from(*b),
            Scalar::Unsigned(n) => *n,
            Scalar::Signed(n) => u64::try_from(*n).map_err(|_| format!("field `{name}` < 0"))?,
            _ => return Err(format!("field `{name}` is a number")),
        };
        if value > bit.mask.max() {
            return Err(format!(
                "field `{name}`: {value} does not fit {} bits",
                bit.mask.width
            ));
        }
        word = bit.mask.put(word, value);
    }
    Ok(word)
}

fn read_fields(spec: &PacketSpec, r: &mut &[u8], present: u64) -> Result<Vec<Field>, String> {
    let mut fields = Vec::new();
    for field in &spec.fields {
        match field {
            FieldSpec::One { name, ty, feature } => {
                if gated(*feature, present) {
                    let value = read_scalar(r, *ty).map_err(|e| format!("field `{name}`: {e}"))?;
                    fields.push(Field {
                        name: name.clone(),
                        value: Value::One(value),
                    });
                }
            }
            FieldSpec::List {
                name,
                of,
                max,
                feature,
            } => {
                if gated(*feature, present) {
                    let in_field = |e: &str| format!("field `{name}`: {e}");
                    let count = usize::try_from(read_var_int(r).map_err(in_field)?)
                        .ok()
                        .filter(|n| n <= max)
                        .ok_or_else(|| in_field("count out of range"))?;
                    let mut list = Vec::with_capacity(count.min(r.len()));
                    for _ in 0..count {
                        list.push(read_scalar(r, *of).map_err(|e| in_field(&e))?);
                    }
                    fields.push(Field {
                        name: name.clone(),
                        value: Value::Many(list),
                    });
                }
            }
            FieldSpec::Packed {
                word,
                bits,
                feature,
            } => {
                if gated(*feature, present) {
                    let Scalar::Unsigned(packed) = read_scalar(r, *word)? else {
                        return Err("packed word is not a number".into());
                    };
                    for bit in bits.iter().filter(|b| gated(b.feature, present)) {
                        let value = bit.mask.get(packed);
                        fields.push(Field {
                            name: bit.name.clone(),
                            value: Value::One(if bit.mask.width == 1 {
                                Scalar::Bool(value == 1)
                            } else {
                                Scalar::Unsigned(value)
                            }),
                        });
                    }
                }
            }
        }
    }
    Ok(fields)
}

/// `scalar` as an integer in `min..=max`.
fn int(scalar: &Scalar, min: i128, max: i128) -> Result<i128, String> {
    let n = match scalar {
        Scalar::Bool(b) => i128::from(*b),
        Scalar::Signed(n) => i128::from(*n),
        Scalar::Unsigned(n) => i128::from(*n),
        other => return Err(format!("{other:?} is not a whole number")),
    };
    if (min..=max).contains(&n) {
        Ok(n)
    } else {
        Err(format!("{n} is not in {min}..={max}"))
    }
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "`int` checked the range"
)]
fn write_scalar(out: &mut Vec<u8>, ty: Type, scalar: &Scalar) -> Result<(), String> {
    match ty {
        Type::Bool => match scalar {
            Scalar::Bool(b) => out.push(u8::from(*b)),
            other => return Err(format!("{other:?} is not a bool")),
        },
        Type::U8 => out.push(int(scalar, 0, u8::MAX.into())? as u8),
        Type::U16 => out.extend((int(scalar, 0, u16::MAX.into())? as u16).to_be_bytes()),
        Type::U32 => out.extend((int(scalar, 0, u32::MAX.into())? as u32).to_be_bytes()),
        Type::U64 => out.extend((int(scalar, 0, u64::MAX.into())? as u64).to_be_bytes()),
        Type::I8 => out.extend((int(scalar, i8::MIN.into(), i8::MAX.into())? as i8).to_be_bytes()),
        Type::I16 => {
            out.extend((int(scalar, i16::MIN.into(), i16::MAX.into())? as i16).to_be_bytes());
        }
        Type::I32 => {
            out.extend((int(scalar, i32::MIN.into(), i32::MAX.into())? as i32).to_be_bytes());
        }
        Type::I64 => {
            out.extend((int(scalar, i64::MIN.into(), i64::MAX.into())? as i64).to_be_bytes());
        }
        Type::VarInt => write_var_int(out, int(scalar, i32::MIN.into(), i32::MAX.into())? as i32),
        Type::VarLong => write_var_long(out, int(scalar, i64::MIN.into(), i64::MAX.into())? as i64),
        Type::F32 | Type::F64 => {
            let x = match scalar {
                Scalar::Float(x) => *x,
                Scalar::Signed(n) => *n as f64,
                Scalar::Unsigned(n) => *n as f64,
                other => return Err(format!("{other:?} is not a number")),
            };
            if ty == Type::F32 {
                out.extend((x as f32).to_be_bytes());
            } else {
                out.extend(x.to_be_bytes());
            }
        }
        Type::String(max) => {
            let Scalar::Text(text) = scalar else {
                return Err(format!("{scalar:?} is not text"));
            };
            if text.len() > max {
                return Err(format!("{} bytes of text, at most {max}", text.len()));
            }
            write_var_int(out, text.len() as i32);
            out.extend_from_slice(text.as_bytes());
        }
        Type::Bytes(max) => {
            let Scalar::Bytes(bytes) = scalar else {
                return Err(format!("{scalar:?} is not bytes"));
            };
            if bytes.len() > max {
                return Err(format!("{} bytes, at most {max}", bytes.len()));
            }
            write_var_int(out, bytes.len() as i32);
            out.extend_from_slice(bytes);
        }
        Type::Uuid => {
            let Scalar::Uuid(text) = scalar else {
                return Err(format!("{scalar:?} is not a uuid"));
            };
            out.extend(parse_uuid(text).ok_or_else(|| format!("`{text}` is not a uuid"))?);
        }
        Type::BlockPos => {
            let Scalar::Pos(x, y, z) = *scalar else {
                return Err(format!("{scalar:?} is not a block position"));
            };
            let fits = |v: i32, bits: u32| (-(1 << (bits - 1))..(1 << (bits - 1))).contains(&v);
            if !(fits(x, 26) && fits(z, 26) && fits(y, 12)) {
                return Err(format!(
                    "({x}, {y}, {z}) is out of a block position's range"
                ));
            }
            let packed = ((i64::from(x) & 0x3FF_FFFF) << 38)
                | ((i64::from(z) & 0x3FF_FFFF) << 12)
                | (i64::from(y) & 0xFFF);
            out.extend(packed.to_be_bytes());
        }
    }
    Ok(())
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    reason = "block position bit fields"
)]
fn read_scalar(r: &mut &[u8], ty: Type) -> Result<Scalar, String> {
    fn bytes<const N: usize>(r: &mut &[u8]) -> Result<[u8; N], String> {
        take(r, N)?.try_into().map_err(|_| "truncated".to_owned())
    }
    Ok(match ty {
        Type::Bool => match bytes::<1>(r)?[0] {
            0 => Scalar::Bool(false),
            1 => Scalar::Bool(true),
            other => return Err(format!("bool {other}")),
        },
        Type::U8 => Scalar::Unsigned(bytes::<1>(r)?[0].into()),
        Type::U16 => Scalar::Unsigned(u16::from_be_bytes(bytes(r)?).into()),
        Type::U32 => Scalar::Unsigned(u32::from_be_bytes(bytes(r)?).into()),
        Type::U64 => Scalar::Unsigned(u64::from_be_bytes(bytes(r)?)),
        Type::I8 => Scalar::Signed(i8::from_be_bytes(bytes(r)?).into()),
        Type::I16 => Scalar::Signed(i16::from_be_bytes(bytes(r)?).into()),
        Type::I32 => Scalar::Signed(i32::from_be_bytes(bytes(r)?).into()),
        Type::I64 => Scalar::Signed(i64::from_be_bytes(bytes(r)?)),
        Type::F32 => Scalar::Float(f32::from_be_bytes(bytes(r)?).into()),
        Type::F64 => Scalar::Float(f64::from_be_bytes(bytes(r)?)),
        Type::VarInt => Scalar::Signed(read_var_int(r)?.into()),
        Type::VarLong => Scalar::Signed(read_var_long(r)?),
        Type::String(max) => {
            let len = length(r, max)?;
            Scalar::Text(String::from_utf8(take(r, len)?.to_vec()).map_err(|_| "text not UTF-8")?)
        }
        Type::Bytes(max) => {
            let len = length(r, max)?;
            Scalar::Bytes(take(r, len)?.to_vec())
        }
        Type::Uuid => Scalar::Uuid(uuid_text(&bytes::<16>(r)?)),
        Type::BlockPos => {
            let packed = i64::from_be_bytes(bytes(r)?);
            Scalar::Pos(
                (packed >> 38) as i32,
                (packed << 52 >> 52) as i32,
                (packed << 26 >> 38) as i32,
            )
        }
    })
}

fn length(r: &mut &[u8], max: usize) -> Result<usize, String> {
    usize::try_from(read_var_int(r)?)
        .ok()
        .filter(|n| *n <= max)
        .ok_or_else(|| format!("length over {max}"))
}

/// 32 hex digits, with or without dashes.
#[must_use]
pub fn parse_uuid(text: &str) -> Option<[u8; 16]> {
    let hex: String = text.chars().filter(|c| *c != '-').collect();
    if hex.len() != 32 {
        return None;
    }
    let mut out = [0; 16];
    for (i, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(hex.get(i * 2..i * 2 + 2)?, 16).ok()?;
    }
    Some(out)
}

/// `8-4-4-4-12` lower-case hex digits.
#[must_use]
pub fn uuid_text(bytes: &[u8; 16]) -> String {
    let hex = hex::encode(bytes);
    format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    )
}

#[cfg(test)]
mod tests {
    use super::super::spec::tests::ENERGY;
    use super::*;

    fn spec() -> ChannelSpec {
        ChannelSpec::parse(ENERGY, "machines").unwrap()
    }

    fn one(name: &str, value: Scalar) -> Field {
        Field {
            name: name.into(),
            value: Value::One(value),
        }
    }

    fn update(with_names: bool) -> Packet {
        let mut fields = vec![
            one("pos", Scalar::Pos(-1, -64, 33_554_431)),
            one("energy", Scalar::Unsigned(4_000_000_000)),
            one("tier", Scalar::Unsigned(9)),
            one("active", Scalar::Bool(true)),
        ];
        if with_names {
            fields.push(Field {
                name: "slots".into(),
                value: Value::Many(vec![Scalar::Text("in".into()), Scalar::Text("out".into())]),
            });
        }
        Packet {
            name: "update".into(),
            fields,
        }
    }

    #[test]
    fn a_packet_round_trips_with_its_header() {
        let spec = spec();
        let all = spec.feature_bits(&spec.features);
        let bytes = encode(&spec, &update(true), all, Sender::Server).unwrap();
        let word = u32::from_be_bytes(bytes[..4].try_into().unwrap());
        assert_eq!(word >> 24, 0xA7, "magic");
        assert_eq!(word >> 20 & 0xF, 1, "major version");
        assert_eq!(word >> 16 & 0xF, 1, "kind");
        assert_eq!((word >> 4 & 0xFFF) as usize, bytes.len() - 4, "length");
        assert_eq!(word & 0xF, 0b11, "features");
        assert_eq!(
            bytes[4 + 8 + 4],
            0x91,
            "tier in the high nibble, active in bit 0"
        );
        assert_eq!(decode(&spec, &bytes, all, Sender::Server), Ok(update(true)));
    }

    #[test]
    fn inactive_features_leave_their_fields_out() {
        let spec = spec();
        let delta = spec.feature_bits(&["delta".into()]);
        let bytes = encode(&spec, &update(true), delta, Sender::Server).unwrap();
        assert_eq!(
            decode(&spec, &bytes, delta, Sender::Server),
            Ok(update(false))
        );
        let none = encode(&spec, &update(false), 0, Sender::Server).unwrap();
        let read = decode(&spec, &none, 0, Sender::Server).unwrap();
        assert!(read.get("active").is_none() && read.get("tier").is_some());
        // Features the receiver did not agree to.
        assert!(decode(&spec, &bytes, 0, Sender::Server).is_err());
    }

    #[test]
    fn every_type_round_trips() {
        let spec = spec();
        let ask = Packet {
            name: "ask".into(),
            fields: vec![
                one("pos", Scalar::Pos(30_000_000, 2047, -30_000_000)),
                one(
                    "who",
                    Scalar::Uuid("0123abcd-0000-4000-8000-00000000beef".into()),
                ),
                one("scale", Scalar::Float(0.5)),
                one("delta", Scalar::Signed(-5_000_000_000)),
                one("note", Scalar::Text("hi".into())),
            ],
        };
        let bytes = encode(&spec, &ask, 0, Sender::Client).unwrap();
        assert_eq!(decode(&spec, &bytes, 0, Sender::Client), Ok(ask));
    }

    #[test]
    fn bad_packets_are_refused() {
        let spec = spec();
        let all = spec.feature_bits(&spec.features);
        let good = encode(&spec, &update(true), all, Sender::Server).unwrap();
        assert!(
            encode(&spec, &update(true), all, Sender::Client).is_err(),
            "direction"
        );
        assert!(
            decode(&spec, &good, all, Sender::Client).is_err(),
            "direction"
        );
        let mut magic = good.clone();
        magic[0] = 0;
        assert!(
            decode(&spec, &magic, all, Sender::Server)
                .unwrap_err()
                .contains("magic")
        );
        let mut version = good.clone();
        version[1] = 0x21;
        assert!(
            decode(&spec, &version, all, Sender::Server)
                .unwrap_err()
                .contains("version")
        );
        assert!(decode(&spec, &good[..good.len() - 1], all, Sender::Server).is_err());
        let mut fields = update(true);
        fields.fields[2] = one("tier", Scalar::Unsigned(16));
        assert!(
            encode(&spec, &fields, all, Sender::Server)
                .unwrap_err()
                .contains("4 bits")
        );
        fields.fields[2] = one("nope", Scalar::Unsigned(1));
        assert!(
            encode(&spec, &fields, all, Sender::Server)
                .unwrap_err()
                .contains("no field")
        );
        let mut many = update(true);
        many.fields[4].value = Value::Many(vec![Scalar::Text("x".into()); 5]);
        assert!(
            encode(&spec, &many, all, Sender::Server)
                .unwrap_err()
                .contains("at most 4")
        );
        let mut energy = update(true);
        energy.fields[1] = one("energy", Scalar::Signed(-1));
        assert!(encode(&spec, &energy, all, Sender::Server).is_err());
    }
}
