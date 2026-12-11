//! A channel's spec, `data/<ns>/channels/<name>.toml`: its name, protocol
//! version and features, the header word with its parts as hex bit masks,
//! and each packet's kind, direction and fields.
//!
//! ```toml
//! name = "machines:energy"
//! version = "1.2.0"
//! required = false
//! features = ["delta"]
//!
//! [header]
//! bits = 32
//! magic   = { mask = "0xFF000000", value = "0xA7" }
//! version = { mask = "0x00F00000" }
//! kind    = { mask = "0x000F0000" }
//! length  = { mask = "0x0000FFFF" }
//!
//! [packet.update]
//! kind = "0x1"
//! direction = "s2c"
//! fields = [
//!   { name = "pos", type = "block-pos" },
//!   { name = "energy", type = "u32" },
//!   { packed = "u8", bits = [
//!     { name = "tier", mask = "0xF0" },
//!     { name = "active", mask = "0x01", feature = "delta" },
//!   ] },
//!   { name = "slots", type = "list", of = "string", max = 64 },
//! ]
//! ```

use semver::Version;
use serde::{Deserialize, Deserializer};
use std::collections::BTreeMap;

/// The longest payload a play custom payload packet carries.
pub const MAX_PAYLOAD: usize = 32767;
/// Most features a channel has: one bit each in a `u64`.
pub const MAX_FEATURES: usize = 64;

/// A parsed, checked channel spec.
#[derive(Clone, Debug, PartialEq)]
pub struct ChannelSpec {
    /// `<namespace>:<path>`, the plugin channel it is sent on.
    pub name: String,
    /// The protocol's version; compatible by Cargo's `^` rule.
    pub version: Version,
    /// A client without it may not join.
    pub required: bool,
    /// In order: feature `i` is bit `i`.
    pub features: Vec<String>,
    pub header: Header,
    /// By name.
    pub packets: Vec<PacketSpec>,
    /// The mod that defines it; its modules get the channel's packets.
    pub owner: String,
}

/// The header word in front of every packet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Header {
    /// 1, 2, 4 or 8.
    pub bytes: usize,
    /// A constant the word must carry.
    pub magic: Option<(Mask, u64)>,
    /// The protocol's major version.
    pub version: Option<Mask>,
    /// Which packet it is.
    pub kind: Mask,
    /// The body's length in bytes.
    pub length: Option<Mask>,
    /// The features the body is written with, one bit each.
    pub features: Option<Mask>,
}

/// A bit field of a word: contiguous bits, read and written shifted down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mask {
    pub mask: u64,
    pub shift: u32,
    pub width: u32,
}

impl Mask {
    /// # Errors
    /// When `mask` is empty, has gaps, or is wider than `bits`.
    pub fn new(mask: u64, bits: u32) -> Result<Self, String> {
        if mask == 0 {
            return Err("mask 0x0 has no bits".into());
        }
        let shift = mask.trailing_zeros();
        let width = 64 - mask.leading_zeros() - shift;
        if mask >> shift != ones(width) {
            return Err(format!("mask {mask:#x} has gaps"));
        }
        if bits < 64 && mask >> bits != 0 {
            return Err(format!("mask {mask:#x} is wider than {bits} bits"));
        }
        Ok(Self { mask, shift, width })
    }

    /// The largest value it holds.
    #[must_use]
    pub const fn max(&self) -> u64 {
        ones(self.width)
    }

    #[must_use]
    pub const fn get(&self, word: u64) -> u64 {
        (word & self.mask) >> self.shift
    }

    /// `word` with `value` (at most [`Self::max`]) in its bits.
    #[must_use]
    pub const fn put(&self, word: u64, value: u64) -> u64 {
        (word & !self.mask) | ((value << self.shift) & self.mask)
    }
}

const fn ones(width: u32) -> u64 {
    if width >= 64 {
        u64::MAX
    } else {
        (1 << width) - 1
    }
}

/// Who may send a packet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Direction {
    /// Server to client.
    #[serde(rename = "s2c")]
    ToClient,
    /// Client to server.
    #[serde(rename = "c2s")]
    ToServer,
    #[serde(rename = "both")]
    Both,
}

/// One packet of a channel.
#[derive(Clone, Debug, PartialEq)]
pub struct PacketSpec {
    pub name: String,
    /// Its value in the header's `kind` bits.
    pub kind: u64,
    pub direction: Direction,
    pub fields: Vec<FieldSpec>,
}

/// A single value's wire type. Numbers are big-endian; `varint`/`varlong`,
/// strings and block positions as in Minecraft's packets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Type {
    Bool,
    U8,
    U16,
    U32,
    U64,
    I8,
    I16,
    I32,
    I64,
    F32,
    F64,
    VarInt,
    VarLong,
    /// UTF-8 of at most this many bytes.
    String(usize),
    /// At most this many bytes.
    Bytes(usize),
    Uuid,
    BlockPos,
}

impl Type {
    fn parse(name: &str, max: Option<usize>) -> Result<Self, String> {
        let limit = max.unwrap_or(MAX_PAYLOAD);
        Ok(match name {
            "bool" => Self::Bool,
            "u8" => Self::U8,
            "u16" => Self::U16,
            "u32" => Self::U32,
            "u64" => Self::U64,
            "i8" => Self::I8,
            "i16" => Self::I16,
            "i32" => Self::I32,
            "i64" => Self::I64,
            "f32" => Self::F32,
            "f64" => Self::F64,
            "varint" => Self::VarInt,
            "varlong" => Self::VarLong,
            "string" => Self::String(limit),
            "bytes" => Self::Bytes(limit),
            "uuid" => Self::Uuid,
            "block-pos" => Self::BlockPos,
            other => return Err(format!("no type `{other}`")),
        })
    }

    /// The width of an unsigned word type, for `packed`.
    const fn word_bits(self) -> Option<u32> {
        match self {
            Self::U8 => Some(8),
            Self::U16 => Some(16),
            Self::U32 => Some(32),
            Self::U64 => Some(64),
            _ => None,
        }
    }
}

/// One entry of a packet's `fields`.
#[derive(Clone, Debug, PartialEq)]
pub enum FieldSpec {
    One {
        name: String,
        ty: Type,
        /// Index into [`ChannelSpec::features`]: only written with it.
        feature: Option<usize>,
    },
    /// A `VarInt` count, then that many values.
    List {
        name: String,
        of: Type,
        max: usize,
        feature: Option<usize>,
    },
    /// One unsigned word holding several fields.
    Packed {
        word: Type,
        bits: Vec<Bits>,
        feature: Option<usize>,
    },
}

/// A field in a [`FieldSpec::Packed`] word; one bit wide, it reads as a
/// bool.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bits {
    pub name: String,
    pub mask: Mask,
    pub feature: Option<usize>,
}

/// A number written in hex (`"0xFF"`), decimal (`"12"`) or as a TOML
/// integer.
#[derive(Clone, Copy, Debug)]
struct Num(u64);

impl<'de> Deserialize<'de> for Num {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Raw {
            Int(i64),
            Text(String),
        }
        let parsed = match Raw::deserialize(d)? {
            Raw::Int(n) => u64::try_from(n).ok(),
            Raw::Text(text) => {
                let text = text.replace('_', "");
                match text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
                    Some(hex) => u64::from_str_radix(hex, 16).ok(),
                    None => text.parse().ok(),
                }
            }
        };
        parsed
            .map(Self)
            .ok_or_else(|| serde::de::Error::custom("not a number (hex like \"0xFF\")"))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSpec {
    name: String,
    version: Version,
    #[serde(default)]
    required: bool,
    #[serde(default)]
    features: Vec<String>,
    header: RawHeader,
    #[serde(default)]
    packet: BTreeMap<String, RawPacket>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawHeader {
    bits: u32,
    #[serde(default)]
    magic: Option<RawPart>,
    #[serde(default)]
    version: Option<RawPart>,
    kind: RawPart,
    #[serde(default)]
    length: Option<RawPart>,
    #[serde(default)]
    features: Option<RawPart>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawPart {
    mask: Num,
    #[serde(default)]
    value: Option<Num>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawPacket {
    kind: Num,
    direction: Direction,
    #[serde(default)]
    fields: Vec<RawField>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawField {
    #[serde(default)]
    name: Option<String>,
    #[serde(default, rename = "type")]
    ty: Option<String>,
    #[serde(default)]
    of: Option<String>,
    #[serde(default)]
    max: Option<usize>,
    #[serde(default)]
    packed: Option<String>,
    #[serde(default)]
    bits: Vec<RawBits>,
    #[serde(default)]
    feature: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawBits {
    name: String,
    mask: Num,
    #[serde(default)]
    feature: Option<String>,
}

impl ChannelSpec {
    /// Parses and checks a spec; `owner` is the mod it comes with.
    ///
    /// # Errors
    /// What is wrong with it, naming the packet and field.
    pub fn parse(text: &str, owner: &str) -> Result<Self, String> {
        let raw: RawSpec = toml::from_str(text).map_err(|e| e.to_string())?;
        let Some((namespace, path)) = raw.name.split_once(':') else {
            return Err(format!("name `{}` needs a namespace", raw.name));
        };
        if namespace.is_empty() || path.is_empty() {
            return Err(format!("name `{}` needs a namespace and a path", raw.name));
        }
        if raw.features.len() > MAX_FEATURES {
            return Err(format!("more than {MAX_FEATURES} features"));
        }
        for (i, feature) in raw.features.iter().enumerate() {
            if raw.features[..i].contains(feature) {
                return Err(format!("feature `{feature}` twice"));
            }
        }
        let header = header(&raw.header, &raw.version, raw.features.len())?;
        let feature = |name: &Option<String>| -> Result<Option<usize>, String> {
            name.as_ref()
                .map(|name| {
                    raw.features
                        .iter()
                        .position(|f| f == name)
                        .ok_or_else(|| format!("no feature `{name}`"))
                })
                .transpose()
        };
        let mut packets: Vec<PacketSpec> = Vec::new();
        for (name, packet) in &raw.packet {
            let in_packet = |e: String| format!("packet `{name}`: {e}");
            let kind = packet.kind.0;
            if kind > header.kind.max() {
                return Err(in_packet(format!(
                    "kind {kind:#x} does not fit the kind mask {:#x}",
                    header.kind.mask
                )));
            }
            if let Some(other) = packets.iter().find(|p| p.kind == kind) {
                return Err(in_packet(format!(
                    "kind {kind:#x} is also `{}`'s",
                    other.name
                )));
            }
            let mut fields = Vec::new();
            let mut names: Vec<String> = Vec::new();
            for raw_field in &packet.fields {
                let field = field(raw_field, &feature).map_err(in_packet)?;
                let field_names: Vec<String> = match &field {
                    FieldSpec::One { name, .. } | FieldSpec::List { name, .. } => {
                        vec![name.clone()]
                    }
                    FieldSpec::Packed { bits, .. } => bits.iter().map(|b| b.name.clone()).collect(),
                };
                for field_name in field_names {
                    if names.contains(&field_name) {
                        return Err(in_packet(format!("field `{field_name}` twice")));
                    }
                    names.push(field_name);
                }
                fields.push(field);
            }
            packets.push(PacketSpec {
                name: name.clone(),
                kind,
                direction: packet.direction,
                fields,
            });
        }
        Ok(Self {
            name: raw.name,
            version: raw.version,
            required: raw.required,
            features: raw.features,
            header,
            packets,
            owner: owner.to_owned(),
        })
    }

    #[must_use]
    pub fn packet(&self, name: &str) -> Option<&PacketSpec> {
        self.packets.iter().find(|p| p.name == name)
    }

    /// The feature bits of `names`; unknown names are left out.
    #[must_use]
    pub fn feature_bits(&self, names: &[String]) -> u64 {
        self.features
            .iter()
            .enumerate()
            .filter(|(_, f)| names.contains(f))
            .fold(0, |bits, (i, _)| bits | 1 << i)
    }

    /// The names of the features in `bits`.
    #[must_use]
    pub fn feature_names(&self, bits: u64) -> Vec<String> {
        self.features
            .iter()
            .enumerate()
            .filter(|(i, _)| bits >> i & 1 == 1)
            .map(|(_, f)| f.clone())
            .collect()
    }
}

fn header(raw: &RawHeader, version: &Version, features: usize) -> Result<Header, String> {
    let bits = raw.bits;
    if ![8, 16, 32, 64].contains(&bits) {
        return Err(format!("header: bits = {bits}, not 8, 16, 32 or 64"));
    }
    let part = |name: &str, part: &RawPart| {
        Mask::new(part.mask.0, bits).map_err(|e| format!("header {name}: {e}"))
    };
    let mut used = 0u64;
    let mut claim = |name: &str, mask: Mask| {
        if used & mask.mask != 0 {
            return Err(format!(
                "header {name}: mask {:#x} overlaps another",
                mask.mask
            ));
        }
        used |= mask.mask;
        Ok(mask)
    };
    let magic = match &raw.magic {
        Some(raw) => {
            let mask = claim("magic", part("magic", raw)?)?;
            let value = raw.value.ok_or("header magic: needs a value")?.0;
            if value > mask.max() {
                return Err(format!("header magic: {value:#x} does not fit its mask"));
            }
            Some((mask, value))
        }
        None => None,
    };
    let version_mask = match &raw.version {
        Some(raw) => {
            let mask = claim("version", part("version", raw)?)?;
            if version.major > mask.max() {
                return Err(format!(
                    "header version: major {} does not fit its mask",
                    version.major
                ));
            }
            Some(mask)
        }
        None => None,
    };
    let kind = claim("kind", part("kind", &raw.kind)?)?;
    let length = match &raw.length {
        Some(raw) => Some(claim("length", part("length", raw)?)?),
        None => None,
    };
    let feature_mask = match &raw.features {
        Some(raw) => {
            let mask = claim("features", part("features", raw)?)?;
            if (mask.width as usize) < features {
                return Err(format!(
                    "header features: {} bits for {features} features",
                    mask.width
                ));
            }
            Some(mask)
        }
        None => None,
    };
    let valued = |part: &Option<RawPart>| part.as_ref().is_some_and(|p| p.value.is_some());
    if raw.kind.value.is_some()
        || valued(&raw.version)
        || valued(&raw.length)
        || valued(&raw.features)
    {
        return Err("header: only magic takes a value".into());
    }
    Ok(Header {
        bytes: bits as usize / 8,
        magic,
        version: version_mask,
        kind,
        length,
        features: feature_mask,
    })
}

fn field(
    raw: &RawField,
    feature: &impl Fn(&Option<String>) -> Result<Option<usize>, String>,
) -> Result<FieldSpec, String> {
    let gate = feature(&raw.feature)?;
    if let Some(word) = &raw.packed {
        if raw.name.is_some() || raw.ty.is_some() || raw.of.is_some() || raw.max.is_some() {
            return Err("a packed word has only `packed`, `bits` and `feature`".into());
        }
        let word_type = Type::parse(word, None)?;
        let width = word_type
            .word_bits()
            .ok_or_else(|| format!("packed `{word}`: needs u8, u16, u32 or u64"))?;
        if raw.bits.is_empty() {
            return Err("a packed word needs bits".into());
        }
        let mut used = 0;
        let mut bits = Vec::new();
        for raw_bits in &raw.bits {
            let mask = Mask::new(raw_bits.mask.0, width)
                .map_err(|e| format!("field `{}`: {e}", raw_bits.name))?;
            if used & mask.mask != 0 {
                return Err(format!(
                    "field `{}`: mask {:#x} overlaps another",
                    raw_bits.name, mask.mask
                ));
            }
            used |= mask.mask;
            bits.push(Bits {
                name: raw_bits.name.clone(),
                mask,
                feature: feature(&raw_bits.feature)?,
            });
        }
        return Ok(FieldSpec::Packed {
            word: word_type,
            bits,
            feature: gate,
        });
    }
    if !raw.bits.is_empty() {
        return Err("`bits` belongs to a packed word".into());
    }
    let name = raw.name.clone().ok_or("a field needs a name")?;
    let ty = raw
        .ty
        .as_deref()
        .ok_or_else(|| format!("field `{name}` needs a type"))?;
    if ty == "list" {
        let of = raw
            .of
            .as_deref()
            .ok_or_else(|| format!("field `{name}`: a list needs `of`"))?;
        let max = raw
            .max
            .ok_or_else(|| format!("field `{name}`: a list needs `max`"))?;
        return Ok(FieldSpec::List {
            of: Type::parse(of, None).map_err(|e| format!("field `{name}`: {e}"))?,
            name,
            max,
            feature: gate,
        });
    }
    if raw.of.is_some() {
        return Err(format!("field `{name}`: `of` belongs to a list"));
    }
    Ok(FieldSpec::One {
        ty: Type::parse(ty, raw.max).map_err(|e| format!("field `{name}`: {e}"))?,
        name,
        feature: gate,
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) const ENERGY: &str = r#"
name = "machines:energy"
version = "1.2.0"
features = ["delta", "names"]

[header]
bits = 32
magic   = { mask = "0xFF000000", value = "0xA7" }
version = { mask = "0x00F00000" }
kind    = { mask = "0x000F0000" }
length  = { mask = "0x0000FFF0" }
features = { mask = "0x0000000F" }

[packet.update]
kind = "0x1"
direction = "s2c"
fields = [
  { name = "pos", type = "block-pos" },
  { name = "energy", type = "u32" },
  { packed = "u8", bits = [
    { name = "tier", mask = "0xF0" },
    { name = "active", mask = "0x01", feature = "delta" },
  ] },
  { name = "slots", type = "list", of = "string", max = 4, feature = "names" },
]

[packet.ask]
kind = 2
direction = "c2s"
fields = [
  { name = "pos", type = "block-pos" },
  { name = "who", type = "uuid" },
  { name = "scale", type = "f32" },
  { name = "delta", type = "varlong" },
  { name = "note", type = "string", max = 8 },
]
"#;

    #[test]
    fn a_spec_reads_masks_and_packets() {
        let spec = ChannelSpec::parse(ENERGY, "machines").unwrap();
        assert_eq!(spec.header.bytes, 4);
        let (magic, value) = spec.header.magic.unwrap();
        assert_eq!((magic.shift, magic.width, value), (24, 8, 0xA7));
        assert_eq!(spec.header.kind.max(), 0xF);
        assert_eq!(spec.packet("ask").unwrap().kind, 2);
        assert_eq!(spec.feature_bits(&["names".into()]), 0b10);
        assert_eq!(spec.feature_names(0b11), vec!["delta", "names"]);
        assert!(matches!(
            &spec.packet("update").unwrap().fields[2],
            FieldSpec::Packed { bits, .. } if bits[1].feature == Some(0)
        ));
    }

    fn broken(from: &str, to: &str) -> String {
        assert!(ENERGY.contains(from), "{from}");
        ChannelSpec::parse(&ENERGY.replacen(from, to, 1), "machines").unwrap_err()
    }

    #[test]
    fn bad_specs_are_named() {
        for (from, to, error) in [
            ("bits = 32", "bits = 24", "not 8, 16"),
            ("\"0x00F00000\"", "\"0x00F0F000\"", "gaps"),
            ("\"0x000F0000\"", "\"0x001F0000\"", "overlaps"),
            ("\"0x0000000F\"", "\"0x00000001\"", "1 bits for 2 features"),
            ("bits = 32", "bits = 16", "wider than 16"),
            ("kind = 2", "kind = 1", "also `ask`"),
            ("kind = 2", "kind = 16", "does not fit"),
            ("\"0xF0\" }", "\"0x0F\" }", "overlaps"),
            (
                "feature = \"delta\"",
                "feature = \"fast\"",
                "no feature `fast`",
            ),
            (
                "\"block-pos\" },\n  { name = \"who\"",
                "\"block-pos\" },\n  { name = \"pos\"",
                "`pos` twice",
            ),
            ("type = \"f32\"", "type = \"f16\"", "no type `f16`"),
            ("of = \"string\", max = 4", "of = \"string\"", "needs `max`"),
            ("value = \"0xA7\"", "value = \"0x1A7\"", "does not fit"),
            ("\"machines:energy\"", "\"energy\"", "namespace"),
            ("version = \"1.2.0\"", "version = \"16.0.0\"", "major 16"),
        ] {
            let error_text = broken(from, to);
            assert!(error_text.contains(error), "{from} -> {to}: {error_text}");
        }
    }
}
