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
//! A mod is shared when it runs on both sides or adds blocks or items. Each
//! side's shared mods must be on the other at a compatible version, by
//! Cargo's rule (`^`): the server's 1.2.3 takes a client's 1.2.3 up to below
//! 2.0.0, its 0.3.1 up to below 0.4.0. Beyond the mods, the block and item
//! ids must come out the same ([`Hello::fingerprint`]): equal mods can still
//! differ there, when compatible versions add different blocks.
//!
//! A `Hello`: a `VarInt` count, then per mod its id and version (strings), its
//! side (0 client, 1 server, 2 both) and whether it adds blocks or items (0
//! or 1); then the fingerprint, 8 bytes big-endian.

use std::fmt;

use semver::{Comparator, Op, Version, VersionReq};

use super::wire::{read_len, read_str, take, write_str, write_var_int};
use crate::manifest::{Manifest, Side};

/// The login plugin channel.
pub const CHANNEL: &str = "melon:mods";

/// Most mods in one [`Hello`].
pub const MAX_MODS: usize = 1024;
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
}

impl ModEntry {
    #[must_use]
    pub fn of(manifest: &Manifest, adds_ids: bool) -> Self {
        Self {
            id: manifest.id().to_owned(),
            version: manifest.info.version.clone(),
            side: manifest.info.side,
            adds_ids,
        }
    }

    /// Whether the other side must run it too.
    #[must_use]
    pub fn shared(&self) -> bool {
        self.side == Side::Both || self.adds_ids
    }

    /// The versions compatible with this one: Cargo's `^version`.
    #[must_use]
    pub fn compatible(&self) -> VersionReq {
        VersionReq {
            comparators: vec![Comparator {
                op: Op::Caret,
                major: self.version.major,
                minor: Some(self.version.minor),
                patch: Some(self.version.patch),
                pre: self.version.pre.clone(),
            }],
        }
    }
}

/// What one side runs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Hello {
    /// By id.
    pub mods: Vec<ModEntry>,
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
            fingerprint: crate::registry::fingerprint(),
        }
    }

    /// Whether a joining client must be asked: there is a mod or an id it
    /// has to share. Without, vanilla clients join as before.
    #[must_use]
    pub fn needs_check(&self) -> bool {
        self.fingerprint != 0 || self.mods.iter().any(ModEntry::shared)
    }

    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        write_var_int(&mut out, i32::try_from(self.mods.len()).unwrap_or(i32::MAX));
        for entry in &self.mods {
            write_str(&mut out, &entry.id);
            write_str(&mut out, &entry.version.to_string());
            out.push(match entry.side {
                Side::Client => 0,
                Side::Server => 1,
                Side::Both => 2,
            });
            out.push(u8::from(entry.adds_ids));
        }
        out.extend_from_slice(&self.fingerprint.to_be_bytes());
        out
    }

    /// # Errors
    /// When `data` is not a `Hello`.
    pub fn decode(mut data: &[u8]) -> Result<Self, &'static str> {
        let r = &mut data;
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
            let adds_ids = match take(r, 1)?[0] {
                0 => false,
                1 => true,
                _ => return Err("bad flag"),
            };
            mods.push(ModEntry {
                id,
                version,
                side,
                adds_ids,
            });
        }
        let fingerprint = u64::from_be_bytes(take(r, 8)?.try_into().map_err(|_| "truncated")?);
        if !r.is_empty() {
            return Err("trailing bytes");
        }
        Ok(Self { mods, fingerprint })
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
        }
    }
}

/// Where `client` does not fit `server`; empty when it does. Both sides run
/// this, so both come to the same answer.
#[must_use]
pub fn compare(server: &Hello, client: &Hello) -> Vec<Mismatch> {
    let find = |hello: &Hello, id: &str| hello.mods.iter().find(|m| m.id == id).cloned();
    let mut found = Vec::new();
    for theirs in server.mods.iter().filter(|m| m.shared()) {
        let req = theirs.compatible();
        match find(client, &theirs.id) {
            None => found.push(Mismatch::Missing {
                id: theirs.id.clone(),
                req,
            }),
            Some(ours) if !req.matches(&ours.version) => found.push(Mismatch::WrongVersion {
                id: theirs.id.clone(),
                req,
                found: ours.version,
            }),
            Some(_) => {}
        }
    }
    for ours in client.mods.iter().filter(|m| m.shared()) {
        if find(server, &ours.id).is_none() {
            found.push(Mismatch::NotOnServer {
                id: ours.id.clone(),
                version: ours.version.clone(),
            });
        }
    }
    if found.is_empty() && server.fingerprint != client.fingerprint {
        found.push(Mismatch::Ids);
    }
    found
}

/// The text for a client that does not fit, one line per mismatch.
#[must_use]
pub fn report(mismatches: &[Mismatch]) -> String {
    let mut text = String::from("Your mods do not fit this server:");
    for mismatch in mismatches {
        text.push_str("\n- ");
        text.push_str(&mismatch.to_string());
    }
    text
}

/// The server's side of the check: whether the client that gave `answer`
/// (none when it did not understand the query) may join a server that runs
/// `server`. The error is the text it is turned away with.
///
/// # Errors
/// When the client does not fit.
pub fn check(server: &Hello, answer: Option<&[u8]>) -> Result<(), String> {
    let Some(answer) = answer else {
        return Err(needs_melon(server));
    };
    let client = Hello::decode(answer).map_err(|error| format!("Broken mod list: {error}"))?;
    let mismatches = compare(server, &client);
    if mismatches.is_empty() {
        Ok(())
    } else {
        Err(report(&mismatches))
    }
}

/// The text for a client without Melon.
fn needs_melon(server: &Hello) -> String {
    let mut text =
        String::from("This server runs mods: join with the Melon client and these mods:");
    for entry in server.mods.iter().filter(|m| m.shared()) {
        text.push_str(&format!("\n- {} {}", entry.id, entry.compatible()));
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
        }
    }

    fn hello(mods: Vec<ModEntry>, fingerprint: u64) -> Hello {
        Hello { mods, fingerprint }
    }

    #[test]
    fn a_hello_round_trips() {
        let sent = hello(
            vec![
                entry("machines", "1.2.3", Side::Both, true),
                entry("hud", "0.1.0-beta.2", Side::Client, false),
                entry("logic", "3.0.0", Side::Server, false),
            ],
            0xdead_beef_0123_4567,
        );
        assert_eq!(Hello::decode(&sent.encode()), Ok(sent));
        assert_eq!(
            Hello::decode(&Hello::default().encode()),
            Ok(Hello::default())
        );
    }

    #[test]
    fn broken_hellos_are_errors() {
        assert!(Hello::decode(&[]).is_err());
        let mut long = Hello::default().encode();
        long.push(0);
        assert!(Hello::decode(&long).is_err());
        let mut bad_side = hello(vec![entry("a", "1.0.0", Side::Both, false)], 0).encode();
        bad_side[1 + 2 + 6] = 7;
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
        assert!(compare(&server, &client).is_empty());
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
        let mismatches = compare(&server, &client);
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
        assert_eq!(compare(&server, &client), vec![Mismatch::Ids]);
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
}
