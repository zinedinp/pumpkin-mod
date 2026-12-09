//! Whether the enabled mods fit together: each finds what it depends on,
//! at a version it accepts and on every side it runs, and none meets a mod
//! it is incompatible with. Any problem stops the start.

use crate::manifest::{Manifest, Side};
use semver::{Version, VersionReq};
use std::fmt;

/// Why the enabled mods cannot start together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// Two zips with one id.
    Duplicate { id: String },
    Missing {
        id: String,
        dependency: String,
        req: VersionReq,
    },
    WrongVersion {
        id: String,
        dependency: String,
        req: VersionReq,
        found: Version,
    },
    /// The dependency does not run on every side `id` runs on here.
    WrongSide {
        id: String,
        dependency: String,
        side: Side,
    },
    Incompatible {
        id: String,
        other: String,
        req: VersionReq,
        found: Version,
    },
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Duplicate { id } => write!(f, "{id} is installed twice"),
            Self::Missing {
                id,
                dependency,
                req,
            } => write!(
                f,
                "{id} needs {dependency} {req}, which is not installed or off"
            ),
            Self::WrongVersion {
                id,
                dependency,
                req,
                found,
            } => write!(f, "{id} needs {dependency} {req}, found {found}"),
            Self::WrongSide {
                id,
                dependency,
                side,
            } => write!(
                f,
                "{id} needs {dependency} on the {} side, where it does not run",
                side.name()
            ),
            Self::Incompatible {
                id,
                other,
                req,
                found,
            } => write!(f, "{id} does not work with {other} {req} (found {found})"),
        }
    }
}

/// The problems of `enabled` when starting `side`; empty when they fit.
/// Mods that do not run on `side` are not checked, but count as present.
#[must_use]
pub fn check(enabled: &[&Manifest], side: Side) -> Vec<Problem> {
    let mut problems = Vec::new();
    for (i, m) in enabled.iter().enumerate() {
        if enabled[..i].iter().any(|o| o.id() == m.id()) {
            problems.push(Problem::Duplicate { id: m.id().into() });
        }
    }
    let find = |id: &str| enabled.iter().find(|m| m.id() == id);
    for m in enabled {
        let Some(runs) = m.info.side.overlap(side) else {
            continue;
        };
        let id = m.id().to_owned();
        for (name, dep) in &m.dependencies {
            let Some(found) = find(name) else {
                if !dep.optional() {
                    problems.push(Problem::Missing {
                        id: id.clone(),
                        dependency: name.clone(),
                        req: dep.req().clone(),
                    });
                }
                continue;
            };
            if !dep.req().matches(&found.info.version) {
                problems.push(Problem::WrongVersion {
                    id: id.clone(),
                    dependency: name.clone(),
                    req: dep.req().clone(),
                    found: found.info.version.clone(),
                });
            } else if !found.info.side.covers(runs) {
                problems.push(Problem::WrongSide {
                    id: id.clone(),
                    dependency: name.clone(),
                    side: runs,
                });
            }
        }
        for (name, req) in &m.incompatible {
            if let Some(other) = find(name)
                && other.info.side.overlap(runs).is_some()
                && req.matches(&other.info.version)
            {
                problems.push(Problem::Incompatible {
                    id: id.clone(),
                    other: name.clone(),
                    req: req.clone(),
                    found: other.info.version.clone(),
                });
            }
        }
    }
    problems
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mod_(id: &str, version: &str, side: &str, extra: &str) -> Manifest {
        Manifest::parse(&format!(
            "[mod]\nid = \"{id}\"\nversion = \"{version}\"\nside = \"{side}\"\napi = 1\n\n\
             {extra}\n[origin]\nai = \"none\"\n"
        ))
        .unwrap()
    }

    #[test]
    fn met_dependencies_pass() {
        let lib = mod_("lib", "1.4.0", "both", "");
        let app = mod_("app", "0.1.0", "both", "[dependencies]\nlib = \"^1.2\"\n");
        assert_eq!(check(&[&lib, &app], Side::Both), []);
    }

    #[test]
    fn missing_and_wrong_versions_are_found() {
        let lib = mod_("lib", "2.0.0", "both", "");
        let app = mod_(
            "app",
            "0.1.0",
            "both",
            "[dependencies]\nlib = \"^1.2\"\ngone = \"*\"\nmaybe = { version = \"*\", optional = true }\n",
        );
        let problems = check(&[&lib, &app], Side::Both);
        assert_eq!(problems.len(), 2, "{problems:?}");
        assert!(
            matches!(&problems[0], Problem::Missing { dependency, .. } if dependency == "gone")
        );
        assert!(
            matches!(&problems[1], Problem::WrongVersion { dependency, .. } if dependency == "lib")
        );
    }

    #[test]
    fn a_dependency_must_run_where_the_mod_does() {
        let lib = mod_("lib", "1.0.0", "server", "");
        let app = mod_("app", "0.1.0", "both", "[dependencies]\nlib = \"*\"\n");
        assert_eq!(check(&[&lib, &app], Side::Server), []);
        let problems = check(&[&lib, &app], Side::Client);
        assert!(matches!(
            &problems[..],
            [Problem::WrongSide {
                side: Side::Client,
                ..
            }]
        ));
    }

    #[test]
    fn incompatible_mods_and_duplicates_stop_the_start() {
        let bad = mod_("bad", "1.0.0", "client", "");
        let app = mod_("app", "0.1.0", "both", "[incompatible]\nbad = \"<2\"\n");
        let problems = check(&[&bad, &app, &app], Side::Both);
        assert!(problems.contains(&Problem::Duplicate { id: "app".into() }));
        assert!(
            problems
                .iter()
                .any(|p| matches!(p, Problem::Incompatible { .. }))
        );
        // Only on the client do they meet.
        assert!(check(&[&bad, &app], Side::Server).is_empty());
    }
}
