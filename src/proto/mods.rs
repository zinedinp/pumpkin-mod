//! `melon:mods`: the mod check at login, so that a client only gets in when
//! it runs what the server's mods need.
//!
//! A server with mods a client must share asks every joining client with its
//! [`Hello`], as a login plugin query on [`CHANNEL`], before the login
//! succeeds. A Melon client answers with its own `Hello` and checks the two
//! as the server does ([`compare`]). A vanilla client does not understand the
//! query, and the server turns it away with the Melon mods it needs
//! ([`check`]).
//!
//! A mod is shared when it runs on both sides (and its manifest does not say
//! `client = "optional"`) or adds blocks or items. Each side's shared mods
//! must be on the other at a compatible version, by Cargo's rule (`^`): the
//! server's 1.2.3 takes a client's 1.2.3 up to below 2.0.0, its 0.3.1 up to
//! below 0.4.0. Beyond the mods, the block and item ids must come out the
//! same ([`Hello::fingerprint`]): equal mods can still differ there, when
//! compatible versions add different blocks.
//!
//! An optional mod may be missing on the client; at a version that does not
//! fit, the client joins with a warning in the chat and the mod's channels
//! are off. The mods' channels are agreed on in the same exchange
//! ([`crate::channel::negotiate`]).
//!
//! A `Hello`: the format ([`HELLO_FORMAT`], one byte); a `VarInt` count,
//! then per mod its id and version (strings), its side (0 client, 1 server,
//! 2 both) and its flags (bit 0: adds blocks or items, bit 1: optional on
//! the client); a `VarInt` count, then per channel its name and version
//! (strings), its flags (bit 0: required), a `VarInt` count of features
//! (strings) and its owner mod (string); then the fingerprint, 8 bytes
//! big-endian.

use std::fmt;

use semver::{Version, VersionReq};

use super::wire::{read_len, read_str, take, write_str, write_var_int};
use crate::channel::negotiate::{Agreed, Offer, caret, negotiate};
use crate::manifest::{ClientNeed, Manifest, Side};

/// The login plugin channel.
pub const CHANNEL: &str = "melon:mods";

/// The [`Hello`] layout this crate writes and reads.
pub const HELLO_FORMAT: u8 = 1;
/// Most mods in one [`Hello`].
pub const MAX_MODS: usize = 1024;
/// Most channels in one [`Hello`].
pub const MAX_CHANNELS: usize = 1024;
/// Most features of one channel.
const MAX_FEATURES: usize = crate::channel::spec::MAX_FEATURES;
/// Longest id or version.
const MAX_TEXT: usize = 256;

/// One mod a side runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModEntry {
    pub id: String,
    pub version: Version,
    pub side: Side,
    /// It adds blocks or items, so its ids are part of the protocol.
    pub adds_ids: bool,
    /// A `both` mod a client may go without (`client = "optional"`).
    pub client_optional: bool,
}

impl ModEntry {
    #[must_use]
    pub fn of(manifest: &Manifest, adds_ids: bool) -> Self {
        Self {
            id: manifest.id().to_owned(),
            version: manifest.info.version.clone(),
            side: manifest.info.side,
            adds_ids,
            client_optional: manifest.info.client == ClientNeed::Optional,
        }
    }

    /// Whether the other side must run it too: a `both` mod that is not
    /// optional on the client, or one that adds ids.
    #[must_use]
    pub fn shared(&self) -> bool {
        (self.side == Side::Both && !self.client_optional) || self.adds_ids
    }

    /// Whether the other side's version is checked when it runs it too.
    #[must_use]
    pub fn checked(&self) -> bool {
        self.side == Side::Both || self.adds_ids
    }

    /// The versions compatible with this one: Cargo's `^version`.
    #[must_use]
    pub fn compatible(&self) -> VersionReq {
        caret(&self.version)
    }
}

/// What one side runs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Hello {
    /// By id.
    pub mods: Vec<ModEntry>,
    /// The mods' channels, by name.
    pub channels: Vec<Offer>,
    /// [`crate::registry::fingerprint`]: 0 without extra blocks and items.
    pub fingerprint: u64,
}

impl Hello {
    /// What this process runs: the mods of the last [`crate::register_data`]
    /// and the ids they and anything else added.
    #[cfg(feature = "host")]
    #[must_use]
    pub fn local() -> Self {
        Self {
            mods: crate::activate::active(),
            channels: crate::channel::local()
                .iter()
                .map(|spec| Offer::of(spec))
                .collect(),
            fingerprint: crate::registry::fingerprint(),
        }
    }

    /// Whether a joining client must be asked: there is a mod or an id it
    /// has to share, an optional mod whose version is checked, or a channel
    /// to agree on. Without, vanilla clients join as before.
    #[must_use]
    pub fn needs_check(&self) -> bool {
        self.fingerprint != 0
            || self.mods.iter().any(ModEntry::checked)
            || !self.channels.is_empty()
    }

    /// Whether a client without Melon may not join: a mod it has to share,
    /// or a required channel.
    #[must_use]
    pub fn needs_melon(&self) -> bool {
        self.fingerprint != 0
            || self.mods.iter().any(ModEntry::shared)
            || self.channels.iter().any(|c| c.required)
    }

    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let count = |n: usize| i32::try_from(n).unwrap_or(i32::MAX);
        let mut out = vec![HELLO_FORMAT];
        write_var_int(&mut out, count(self.mods.len()));
        for entry in &self.mods {
            write_str(&mut out, &entry.id);
            write_str(&mut out, &entry.version.to_string());
            out.push(match entry.side {
                Side::Client => 0,
                Side::Server => 1,
                Side::Both => 2,
            });
            out.push(u8::from(entry.adds_ids) | u8::from(entry.client_optional) << 1);
        }
        write_var_int(&mut out, count(self.channels.len()));
        for channel in &self.channels {
            write_str(&mut out, &channel.name);
            write_str(&mut out, &channel.version.to_string());
            out.push(u8::from(channel.required));
            write_var_int(&mut out, count(channel.features.len()));
            for feature in &channel.features {
                write_str(&mut out, feature);
            }
            write_str(&mut out, &channel.owner);
        }
        out.extend_from_slice(&self.fingerprint.to_be_bytes());
        out
    }

    /// # Errors
    /// When `data` is not a `Hello`.
    pub fn decode(mut data: &[u8]) -> Result<Self, &'static str> {
        let r = &mut data;
        if take(r, 1)?[0] != HELLO_FORMAT {
            return Err("another mod list format: update Melon");
        }
        let count = read_len(r, MAX_MODS)?;
        let mut mods = Vec::with_capacity(count);
        for _ in 0..count {
            let id = read_str(r, MAX_TEXT)?;
            let version = Version::parse(&read_str(r, MAX_TEXT)?).map_err(|_| "bad version")?;
            let side = match take(r, 1)?[0] {
                0 => Side::Client,
                1 => Side::Server,
                2 => Side::Both,
                _ => return Err("bad side"),
            };
            let flags = take(r, 1)?[0];
            if flags > 0b11 {
                return Err("bad flag");
            }
            mods.push(ModEntry {
                id,
                version,
                side,
                adds_ids: flags & 1 == 1,
                client_optional: flags & 2 == 2,
            });
        }
        let count = read_len(r, MAX_CHANNELS)?;
        let mut channels = Vec::with_capacity(count);
        for _ in 0..count {
            let name = read_str(r, MAX_TEXT)?;
            let version = Version::parse(&read_str(r, MAX_TEXT)?).map_err(|_| "bad version")?;
            let required = match take(r, 1)?[0] {
                0 => false,
                1 => true,
                _ => return Err("bad flag"),
            };
            let features = (0..read_len(r, MAX_FEATURES)?)
                .map(|_| read_str(r, MAX_TEXT))
                .collect::<Result<_, _>>()?;
            let owner = read_str(r, MAX_TEXT)?;
            channels.push(Offer {
                name,
                version,
                required,
                features,
                owner,
            });
        }
        let fingerprint = u64::from_be_bytes(take(r, 8)?.try_into().map_err(|_| "truncated")?);
        if !r.is_empty() {
            return Err("trailing bytes");
        }
        Ok(Self {
            mods,
            channels,
            fingerprint,
        })
    }
}

/// Why a client and a server do not fit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mismatch {
    /// The server runs `id`, the client does not.
    Missing { id: String, req: VersionReq },
    /// The client runs `id` at a version the server's does not take.
    WrongVersion {
        id: String,
        req: VersionReq,
        found: Version,
    },
    /// The client runs `id`, the server does not.
    NotOnServer { id: String, version: Version },
    /// The mods fit, but their block and item ids differ.
    Ids,
    /// The server has the required channel `name` of the mod `owner`, the
    /// client does not.
    ChannelMissing {
        name: String,
        owner: String,
        req: VersionReq,
    },
    /// The client speaks the channel `name` at a protocol version the
    /// server's does not take.
    ChannelVersion {
        name: String,
        req: VersionReq,
        found: Version,
    },
}

impl fmt::Display for Mismatch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing { id, req } => write!(f, "{id} {req}: not installed"),
            Self::WrongVersion { id, req, found } => {
                write!(f, "{id} {req}: found {found}")
            }
            Self::NotOnServer { id, version } => {
                write!(f, "{id} {version}: not on this server, turn it off")
            }
            Self::Ids => f.write_str(
                "the mods' blocks and items differ from the server's: \
                 install the server's exact versions",
            ),
            Self::ChannelMissing { name, owner, req } => {
                write!(f, "channel {name} {req} (mod {owner}): not installed")
            }
            Self::ChannelVersion { name, req, found } => {
                write!(f, "channel {name} {req}: found {found}")
            }
        }
    }
}

/// What came of the check.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    /// Why the client may not join; empty when it may.
    pub kick: Vec<Mismatch>,
    /// What does not fit but lets it join: optional mods and channels at a
    /// version that does not fit, which are off. For the chat.
    pub warn: Vec<Mismatch>,
    /// The channels both use.
    pub channels: Vec<Agreed>,
}

/// Where `client` does not fit `server`. Both sides run this, so both come
/// to the same answer.
#[must_use]
pub fn compare(server: &Hello, client: &Hello) -> Outcome {
    let find = |hello: &Hello, id: &str| hello.mods.iter().find(|m| m.id == id).cloned();
    let mut kick = Vec::new();
    let mut warn = Vec::new();
    let mut off = Vec::new();
    for theirs in server.mods.iter().filter(|m| m.checked()) {
        let req = theirs.compatible();
        let required = theirs.shared();
        match find(client, &theirs.id) {
            None if required => kick.push(Mismatch::Missing {
                id: theirs.id.clone(),
                req,
            }),
            None => {}
            Some(ours) if !req.matches(&ours.version) => {
                let mismatch = Mismatch::WrongVersion {
                    id: theirs.id.clone(),
                    req,
                    found: ours.version,
                };
                if required {
                    kick.push(mismatch);
                } else {
                    off.push(theirs.id.clone());
                    warn.push(mismatch);
                }
            }
            Some(_) => {}
        }
    }
    for ours in client.mods.iter().filter(|m| m.shared()) {
        if find(server, &ours.id).is_none() {
            kick.push(Mismatch::NotOnServer {
                id: ours.id.clone(),
                version: ours.version.clone(),
            });
        }
    }
    let channels = negotiate(&server.channels, &client.channels, &off);
    kick.extend(channels.kick);
    warn.extend(channels.warn);
    if kick.is_empty() && server.fingerprint != client.fingerprint {
        kick.push(Mismatch::Ids);
    }
    Outcome {
        kick,
        warn,
        channels: channels.agreed,
    }
}

/// The text for a client that does not fit, one line per mismatch.
#[must_use]
pub fn report(mismatches: &[Mismatch]) -> String {
    lines("Your mods do not fit this server:", mismatches)
}

/// The chat text for what does not fit but lets a client join.
#[must_use]
pub fn warning(mismatches: &[Mismatch]) -> String {
    lines(
        "Some of your mods do not fit this server and are off:",
        mismatches,
    )
}

fn lines(head: &str, mismatches: &[Mismatch]) -> String {
    let mut text = String::from(head);
    for mismatch in mismatches {
        text.push_str("\n- ");
        text.push_str(&mismatch.to_string());
    }
    text
}

/// The server's side of the check: whether the client that gave `answer`
/// (none when it did not understand the query) may join a server that runs
/// `server`, and with what. The error is the text it is turned away with.
///
/// # Errors
/// When the client does not fit.
pub fn check(server: &Hello, answer: Option<&[u8]>) -> Result<Outcome, String> {
    let Some(answer) = answer else {
        return if server.needs_melon() {
            Err(needs_melon(server))
        } else {
            Ok(Outcome::default())
        };
    };
    let client = Hello::decode(answer).map_err(|error| format!("Broken mod list: {error}"))?;
    let outcome = compare(server, &client);
    if outcome.kick.is_empty() {
        Ok(outcome)
    } else {
        Err(report(&outcome.kick))
    }
}

/// The text for a client without Melon.
fn needs_melon(server: &Hello) -> String {
    let mut text =
        String::from("This server runs mods: join with the Melon client and these mods:");
    for entry in server.mods.iter().filter(|m| m.shared()) {
        text.push_str(&format!("\n- {} {}", entry.id, entry.compatible()));
    }
    for channel in server.channels.iter().filter(|c| c.required) {
        if !server
            .mods
            .iter()
            .any(|m| m.id == channel.owner && m.shared())
        {
            text.push_str(&format!(
                "\n- {} (for channel {})",
                channel.owner, channel.name
            ));
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str, version: &str, side: Side, adds_ids: bool) -> ModEntry {
        ModEntry {
            id: id.into(),
            version: Version::parse(version).unwrap(),
            side,
            adds_ids,
            client_optional: false,
        }
    }

    fn optional(id: &str, version: &str) -> ModEntry {
        ModEntry {
            client_optional: true,
            ..entry(id, version, Side::Both, false)
        }
    }

    fn hello(mods: Vec<ModEntry>, fingerprint: u64) -> Hello {
        Hello {
            mods,
            channels: Vec::new(),
            fingerprint,
        }
    }

    fn channel(name: &str, version: &str, required: bool) -> Offer {
        Offer {
            name: name.into(),
            version: Version::parse(version).unwrap(),
            required,
            features: vec!["delta".into()],
            owner: name.split(':').next().unwrap().into(),
        }
    }

    #[test]
    fn a_hello_round_trips() {
        let mut sent = hello(
            vec![
                entry("machines", "1.2.3", Side::Both, true),
                entry("hud", "0.1.0-beta.2", Side::Client, false),
                entry("logic", "3.0.0", Side::Server, false),
                optional("look", "0.2.0"),
            ],
            0xdead_beef_0123_4567,
        );
        sent.channels = vec![
            channel("machines:energy", "1.0.0", true),
            channel("look:panel", "2.1.0", false),
        ];
        assert_eq!(Hello::decode(&sent.encode()), Ok(sent));
        assert_eq!(
            Hello::decode(&Hello::default().encode()),
            Ok(Hello::default())
        );
    }

    #[test]
    fn broken_hellos_are_errors() {
        assert!(Hello::decode(&[]).is_err());
        let mut format = Hello::default().encode();
        format[0] = 0;
        assert!(Hello::decode(&format).unwrap_err().contains("format"));
        let mut long = Hello::default().encode();
        long.push(0);
        assert!(Hello::decode(&long).is_err());
        let mut bad_side = hello(vec![entry("a", "1.0.0", Side::Both, false)], 0).encode();
        bad_side[1 + 1 + 2 + 6] = 7;
        assert!(Hello::decode(&bad_side).is_err());
        let mut huge = Vec::new();
        write_var_int(&mut huge, 100_000);
        assert!(Hello::decode(&huge).is_err());
    }

    #[test]
    fn versions_match_like_cargo() {
        let server = entry("m", "1.2.3", Side::Both, false);
        let req = server.compatible();
        for (version, fits) in [
            ("1.2.3", true),
            ("1.9.0", true),
            ("1.2.2", false),
            ("2.0.0", false),
        ] {
            assert_eq!(
                req.matches(&Version::parse(version).unwrap()),
                fits,
                "{version}"
            );
        }
        let req = entry("m", "0.3.1", Side::Both, false).compatible();
        assert!(req.matches(&Version::parse("0.3.9").unwrap()));
        assert!(!req.matches(&Version::parse("0.4.0").unwrap()));
    }

    #[test]
    fn only_shared_mods_must_be_on_both_sides() {
        let server = hello(
            vec![
                entry("both", "1.0.0", Side::Both, false),
                entry("server_blocks", "1.0.0", Side::Server, true),
                entry("server_logic", "1.0.0", Side::Server, false),
            ],
            9,
        );
        let client = hello(
            vec![
                entry("both", "1.4.0", Side::Both, false),
                entry("server_blocks", "1.0.0", Side::Server, true),
                entry("hud", "2.0.0", Side::Client, false),
            ],
            9,
        );
        assert_eq!(compare(&server, &client), Outcome::default());
        assert!(check(&server, Some(&client.encode())).is_ok());
    }

    #[test]
    fn every_mismatch_is_named() {
        let server = hello(
            vec![
                entry("gone", "1.0.0", Side::Both, false),
                entry("old", "2.1.0", Side::Both, false),
            ],
            1,
        );
        let client = hello(
            vec![
                entry("old", "2.0.5", Side::Both, false),
                entry("extra", "0.1.0", Side::Server, true),
            ],
            2,
        );
        let mismatches = compare(&server, &client).kick;
        assert_eq!(mismatches.len(), 3, "{mismatches:?}");
        let text = check(&server, Some(&client.encode())).unwrap_err();
        assert!(text.contains("gone ^1.0.0: not installed"), "{text}");
        assert!(text.contains("old ^2.1.0: found 2.0.5"), "{text}");
        assert!(text.contains("extra 0.1.0: not on this server"), "{text}");
    }

    #[test]
    fn equal_mods_with_other_ids_do_not_fit() {
        let mods = vec![entry("blocks", "1.0.0", Side::Both, true)];
        let server = hello(mods.clone(), 1);
        let client = hello(mods, 2);
        assert_eq!(compare(&server, &client).kick, vec![Mismatch::Ids]);
    }

    #[test]
    fn a_vanilla_client_is_told_what_to_install() {
        let server = hello(
            vec![
                entry("machines", "1.2.3", Side::Both, true),
                entry("logic", "1.0.0", Side::Server, false),
            ],
            1,
        );
        assert!(server.needs_check());
        let text = check(&server, None).unwrap_err();
        assert!(text.contains("Melon"), "{text}");
        assert!(text.contains("machines ^1.2.3"), "{text}");
        assert!(!text.contains("logic"), "{text}");
    }

    #[test]
    fn server_only_logic_needs_no_check() {
        let server = hello(vec![entry("logic", "1.0.0", Side::Server, false)], 0);
        assert!(!server.needs_check());
    }

    #[test]
    fn an_optional_mod_warns_instead_of_kicking() {
        let server = hello(vec![optional("look", "1.2.0")], 0);
        assert!(server.needs_check() && !server.needs_melon());
        assert_eq!(check(&server, None), Ok(Outcome::default()));
        let without = hello(Vec::new(), 0);
        assert_eq!(compare(&server, &without), Outcome::default());
        let old = hello(vec![optional("look", "1.1.0")], 0);
        let outcome = check(&server, Some(&old.encode())).unwrap();
        assert!(outcome.kick.is_empty());
        assert!(warning(&outcome.warn).contains("look ^1.2.0: found 1.1.0"));
        // A client's optional mod the server lacks is no problem either.
        assert!(compare(&without, &server).kick.is_empty());
    }

    #[test]
    fn channels_are_agreed_on_in_the_check() {
        let mut server = hello(vec![optional("look", "1.0.0")], 0);
        server.channels = vec![
            channel("look:panel", "1.0.0", false),
            channel("machines:energy", "2.0.0", true),
        ];
        assert!(server.needs_melon());
        let vanilla = check(&server, None).unwrap_err();
        assert!(
            vanilla.contains("machines (for channel machines:energy)"),
            "{vanilla}"
        );

        let mut client = hello(vec![optional("look", "0.9.0")], 0);
        client.channels = vec![
            channel("look:panel", "1.0.0", false),
            channel("machines:energy", "2.3.0", true),
        ];
        let outcome = check(&server, Some(&client.encode())).unwrap();
        // The optional mod is too old: its channel is off, with one warning.
        assert_eq!(outcome.warn.len(), 1);
        assert_eq!(outcome.channels.len(), 1);
        assert_eq!(outcome.channels[0].name, "machines:energy");
        assert_eq!(outcome.channels[0].features, vec!["delta"]);

        client.channels.pop();
        let kicked = check(&server, Some(&client.encode())).unwrap_err();
        assert!(
            kicked.contains("channel machines:energy ^2.0.0 (mod machines): not installed"),
            "{kicked}"
        );
    }
}
