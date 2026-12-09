use std::path::PathBuf;
use thiserror::Error;

/// Failures while reading a zip or building its modules.
#[derive(Debug, Error)]
pub enum ModError {
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("zip: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error(transparent)]
    Manifest(#[from] crate::manifest::ManifestError),
    #[error("mods do not fit together:
{}", list(.0))]
    Dependencies(Vec<crate::deps::Problem>),
    #[error("mod '{id}' does not match its melon-mod.toml:
{}", list(.issues))]
    Contents { id: String, issues: Vec<String> },
    #[error(
        "mod '{id}' needs rustc {need} or newer to build, found {}",
        .found.as_ref().map_or_else(|| "none".to_owned(), ToString::to_string)
    )]
    RustcTooOld {
        id: String,
        need: semver::Version,
        found: Option<semver::Version>,
    },
    #[error("{0}")]
    Message(String),
    #[error("mod '{id}' has no melon-mod.toml")]
    MissingManifest { id: String },
    #[error(
        "no native library of module {module} for {triple} in {path:?}, and no source to build"
    )]
    MissingPrebuilt {
        module: String,
        triple: String,
        path: PathBuf,
    },
    #[error("rustc/cargo failed for {id}: {message}")]
    Compile { id: String, message: String },
}

impl ModError {
    pub fn message(text: impl Into<String>) -> Self {
        Self::Message(text.into())
    }
}

/// One item per line, indented.
fn list<T: std::fmt::Display>(items: &[T]) -> String {
    items
        .iter()
        .map(|item| format!("  - {item}"))
        .collect::<Vec<_>>()
        .join(
            "
",
        )
}
