//! Which channels a client and a server use, agreed at login inside the
//! `melon:mods` check ([`crate::proto::mods`]). Both sides run
//! [`negotiate`] on the same two lists, so both come to the same answer.

use super::spec::ChannelSpec;
use crate::proto::mods::Mismatch;
use semver::{Comparator, Op, Version, VersionReq};

/// A channel one side offers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offer {
    pub name: String,
    pub version: Version,
    pub required: bool,
    pub features: Vec<String>,
    /// The mod that defines it.
    pub owner: String,
}

impl Offer {
    #[must_use]
    pub fn of(spec: &ChannelSpec) -> Self {
        Self {
            name: spec.name.clone(),
            version: spec.version.clone(),
            required: spec.required,
            features: spec.features.clone(),
            owner: spec.owner.clone(),
        }
    }

    /// The protocol versions that work with this one: Cargo's `^version`.
    #[must_use]
    pub fn compatible(&self) -> VersionReq {
        caret(&self.version)
    }
}

/// Cargo's `^version`.
pub(crate) fn caret(version: &Version) -> VersionReq {
    VersionReq {
        comparators: vec![Comparator {
            op: Op::Caret,
            major: version.major,
            minor: Some(version.minor),
            patch: Some(version.patch),
            pre: version.pre.clone(),
        }],
    }
}

/// A channel both sides use.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Agreed {
    pub name: String,
    pub owner: String,
    pub server_version: Version,
    pub client_version: Version,
    /// The features both offer, in the server's order.
    pub features: Vec<String>,
}

/// What came of the channels.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Negotiation {
    pub agreed: Vec<Agreed>,
    /// The client may join; the channel is off.
    pub warn: Vec<Mismatch>,
    /// The client may not join.
    pub kick: Vec<Mismatch>,
}

/// Agrees on the channels of `server` and `client`. Mods in `off` (an
/// optional mod at a version that does not fit) get none of their channels.
///
/// - On both sides, the server's `^version` taking the client's: agreed,
///   with the features both offer.
/// - On both sides, the versions not fitting: a warning, the channel is off.
/// - Only on the server: nothing when it is optional; when it is required,
///   the client may not join.
/// - Only on the client: nothing, the server does not speak it.
#[must_use]
pub fn negotiate(server: &[Offer], client: &[Offer], off: &[String]) -> Negotiation {
    let mut out = Negotiation::default();
    for theirs in server {
        let req = theirs.compatible();
        match client.iter().find(|c| c.name == theirs.name) {
            None if theirs.required => out.kick.push(Mismatch::ChannelMissing {
                name: theirs.name.clone(),
                owner: theirs.owner.clone(),
                req,
            }),
            None => {}
            Some(_) if off.contains(&theirs.owner) => {}
            Some(ours) if !req.matches(&ours.version) => {
                out.warn.push(Mismatch::ChannelVersion {
                    name: theirs.name.clone(),
                    req,
                    found: ours.version.clone(),
                });
            }
            Some(ours) => out.agreed.push(Agreed {
                name: theirs.name.clone(),
                owner: theirs.owner.clone(),
                server_version: theirs.version.clone(),
                client_version: ours.version.clone(),
                features: theirs
                    .features
                    .iter()
                    .filter(|f| ours.features.contains(f))
                    .cloned()
                    .collect(),
            }),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn offer(name: &str, version: &str, required: bool, features: &[&str]) -> Offer {
        Offer {
            name: name.into(),
            version: Version::parse(version).unwrap(),
            required,
            features: features.iter().map(|f| (*f).to_owned()).collect(),
            owner: name.split(':').next().unwrap().into(),
        }
    }

    #[test]
    fn each_case_has_its_outcome() {
        let server = [
            offer("a:fits", "1.2.0", true, &["delta", "names"]),
            offer("b:newer", "1.4.0", false, &[]),
            offer("c:optional", "1.0.0", false, &[]),
            offer("d:required", "1.0.0", true, &[]),
            offer("e:owner_off", "1.0.0", true, &[]),
        ];
        let client = [
            offer("a:fits", "1.3.1", true, &["names", "other"]),
            offer("b:newer", "1.3.0", false, &[]),
            offer("e:owner_off", "1.0.0", true, &[]),
            offer("z:client_only", "1.0.0", true, &[]),
        ];
        let out = negotiate(&server, &client, &["e".into()]);
        assert_eq!(out.agreed.len(), 1);
        assert_eq!(out.agreed[0].name, "a:fits");
        assert_eq!(out.agreed[0].features, vec!["names"]);
        assert_eq!(out.agreed[0].client_version, Version::new(1, 3, 1));
        assert!(
            matches!(&out.warn[..], [Mismatch::ChannelVersion { name, .. }] if name == "b:newer")
        );
        assert!(
            matches!(&out.kick[..], [Mismatch::ChannelMissing { name, .. }] if name == "d:required")
        );
    }
}
