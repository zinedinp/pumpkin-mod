//! `pumpkin-mod`: start, check, link and pack zip mods for Melon and Pumpkin.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use pumpkin_mod::sdk::{self, link, new};

const HELP: &str = "\
pumpkin-mod: zip mods for Melon and Pumpkin

usage:
  pumpkin-mod new <id> [--client] [--server] [--native] [--plugin] [--dir <repo>]
      a new mod in <repo> (default ./<id>): melon-mod.toml and, when asked,
      a client and a server module that build and do nothing yet.
      --native runs the modules as native libraries instead of WASM;
      --plugin lets the server module use the Pumpkin plugin API too
  pumpkin-mod check [<dir>]
      checks the mod as packing would, without building
  pumpkin-mod pack [<dir>] [--targets <list>] [--out <zip>] [--linked]
      builds the WASM modules and the native ones per target, checks, zips (default
      dist/<id>.zip beside the mod folder). --linked packs a linked mod
      anyway, for a local test only: its source then builds only here
  pumpkin-mod link <pumpkin-mod checkout> [--pumpkin <Pumpkin checkout>] [<dir>]
      points the mod's modules at local checkouts, while both change
  pumpkin-mod unlink [<dir>]
      points them back at git

<dir> is the mod folder (has melon-mod.toml) or a folder with exactly one.
Default: the current folder.

targets: host, linux-x64, linux-arm64, windows-x64, macos-arm64, macos-x64,
         wasm, or a rustc triple. Default: those melon-mod.toml lists
         ([provides.native] prebuilt, and wasm when it has WASM modules).
Needs rustc 1.100.1 and `rustup target add` for each triple.";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some((command, rest)) = args.split_first() else {
        eprintln!("{HELP}");
        return ExitCode::from(2);
    };
    let result = match command.as_str() {
        "-h" | "--help" | "help" => {
            println!("{HELP}");
            Ok(())
        }
        "-V" | "--version" => {
            println!("pumpkin-mod {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        "new" => run_new(rest),
        "check" => run_check(rest),
        "pack" => run_pack(rest),
        "link" => run_link(rest),
        "unlink" => run_unlink(rest),
        other => Err(Failure::Usage(format!("unknown command `{other}`"))),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(Failure::Usage(message)) => {
            eprintln!("{message}\n\n{HELP}");
            ExitCode::from(2)
        }
        Err(Failure::Failed(message)) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

enum Failure {
    /// Wrong arguments.
    Usage(String),
    /// The command ran and failed.
    Failed(String),
}

impl From<String> for Failure {
    fn from(message: String) -> Self {
        Self::Failed(message)
    }
}

/// The arguments of one command: flags, options with a value, and positionals.
struct Args {
    flags: Vec<String>,
    options: Vec<(String, String)>,
    positional: Vec<String>,
}

impl Args {
    fn parse(args: &[String], flags: &[&str], options: &[&str]) -> Result<Self, Failure> {
        let mut parsed = Self {
            flags: Vec::new(),
            options: Vec::new(),
            positional: Vec::new(),
        };
        let mut args = args.iter();
        while let Some(arg) = args.next() {
            if flags.contains(&arg.as_str()) {
                parsed.flags.push(arg.clone());
            } else if options.contains(&arg.as_str()) {
                let value = args
                    .next()
                    .ok_or_else(|| Failure::Usage(format!("{arg} needs a value")))?;
                parsed.options.push((arg.clone(), value.clone()));
            } else if arg.starts_with('-') {
                return Err(Failure::Usage(format!("unknown option `{arg}`")));
            } else {
                parsed.positional.push(arg.clone());
            }
        }
        Ok(parsed)
    }

    fn flag(&self, name: &str) -> bool {
        self.flags.iter().any(|f| f == name)
    }

    fn option(&self, name: &str) -> Option<&str> {
        self.options
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }

    /// The mod folder: the `index`th positional, else the current folder.
    fn mod_dir(&self, index: usize) -> Result<PathBuf, Failure> {
        if self.positional.len() > index + 1 {
            return Err(Failure::Usage(format!(
                "unexpected `{}`",
                self.positional[index + 1]
            )));
        }
        let start = self
            .positional
            .get(index)
            .map_or_else(|| PathBuf::from("."), PathBuf::from);
        Ok(sdk::find_mod_dir(&start)?)
    }
}

fn run_new(args: &[String]) -> Result<(), Failure> {
    let args = Args::parse(
        args,
        &["--client", "--server", "--native", "--plugin"],
        &["--dir"],
    )?;
    let [id] = args.positional.as_slice() else {
        return Err(Failure::Usage("new needs exactly one id".into()));
    };
    let repo = args
        .option("--dir")
        .map_or_else(|| PathBuf::from(id), PathBuf::from);
    let mod_new = new::NewMod {
        id,
        client: args.flag("--client"),
        server: args.flag("--server"),
        native: args.flag("--native"),
        plugin: args.flag("--plugin"),
    };
    new::write(&repo, mod_new)?;
    println!("made {} in {}", id, repo.display());
    println!("next: cd {} && pumpkin-mod pack", repo.display());
    Ok(())
}

fn run_check(args: &[String]) -> Result<(), Failure> {
    let args = Args::parse(args, &[], &[])?;
    let dir = args.mod_dir(0)?;
    let manifest = sdk::read_manifest(&dir)?;
    let mut issues = manifest.issues();
    issues.extend(pumpkin_mod::content_issues(&manifest, &dir));
    for module in sdk::module_crates(&dir, &manifest) {
        let cargo = std::fs::read_to_string(module.dir.join("Cargo.toml")).unwrap_or_default();
        if link::has_local_patch(&cargo) {
            issues.push(format!(
                "{}: patched to a local checkout (`pumpkin-mod unlink` before packing)",
                module.shown()
            ));
        }
    }
    if issues.is_empty() {
        println!("{} {}: ok", manifest.id(), manifest.info.version);
        Ok(())
    } else {
        Err(Failure::Failed(format!(
            "{}:\n  {}",
            dir.display(),
            issues.join("\n  ")
        )))
    }
}

fn run_pack(args: &[String]) -> Result<(), Failure> {
    let args = Args::parse(args, &["--linked"], &["--targets", "--out"])?;
    let dir = args.mod_dir(0)?;
    let manifest = sdk::read_manifest(&dir)?;
    if !args.flag("--linked") {
        let patched: Vec<String> = sdk::module_crates(&dir, &manifest)
            .into_iter()
            .filter(|module| {
                let cargo =
                    std::fs::read_to_string(module.dir.join("Cargo.toml")).unwrap_or_default();
                link::has_local_patch(&cargo)
            })
            .map(|module| module.shown())
            .collect();
        if !patched.is_empty() {
            return Err(Failure::Failed(format!(
                "{} patched to a local checkout: `pumpkin-mod unlink` first, or --linked for a local test zip",
                patched.join(", ")
            )));
        }
    }
    let triples = match args.option("--targets") {
        None => pumpkin_mod::default_targets(&manifest),
        Some(list) => resolve_targets(list)?,
    };
    let out = args
        .option("--out")
        .map_or_else(|| sdk::default_out(&dir, &manifest), PathBuf::from);
    println!("packing {} -> {}", dir.display(), out.display());
    if triples.is_empty() {
        println!("targets: none (content and source only)");
    } else {
        println!("targets: {}", triples.join(", "));
    }
    let steps = pumpkin_mod::pack_dir(&dir, &out, &triples).map_err(|e| e.to_string())?;
    for step in steps {
        match (&step.note, step.output.as_os_str().is_empty()) {
            (Some(note), true) => println!("  {}  skipped ({note})", step.triple),
            (Some(note), false) => println!(
                "  {}  {}ms  {}  ({note})",
                step.triple,
                step.millis,
                step.output.display()
            ),
            (None, _) => println!(
                "  {}  {}ms  {}",
                step.triple,
                step.millis,
                step.output.display()
            ),
        }
    }
    println!("wrote {}", out.display());
    Ok(())
}

fn resolve_targets(list: &str) -> Result<Vec<&'static str>, Failure> {
    let mut triples = Vec::new();
    for name in list.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let Some(triple) = pumpkin_mod::resolve_target(name) else {
            let known: Vec<String> = pumpkin_mod::TARGETS
                .iter()
                .map(|t| format!("  {}  {}", t.alias, t.triple))
                .collect();
            return Err(Failure::Usage(format!(
                "unknown target `{name}`. known:\n{}",
                known.join("\n")
            )));
        };
        triples.push(triple);
    }
    Ok(triples)
}

fn run_link(args: &[String]) -> Result<(), Failure> {
    let args = Args::parse(args, &[], &["--pumpkin"])?;
    let Some(checkout) = args.positional.first() else {
        return Err(Failure::Usage("link needs the pumpkin-mod checkout".into()));
    };
    let checkout = PathBuf::from(checkout);
    if !checkout.join("guest").is_dir() {
        return Err(Failure::Failed(format!(
            "{} is no pumpkin-mod checkout (no guest/)",
            checkout.display()
        )));
    }
    let pumpkin = args.option("--pumpkin").map(Path::new);
    if let Some(pumpkin) = pumpkin
        && !pumpkin.join("crates/pumpkin-plugin-api-v0_2").is_dir()
    {
        return Err(Failure::Failed(format!(
            "{} is no Pumpkin checkout (no crates/pumpkin-plugin-api-v0_2)",
            pumpkin.display()
        )));
    }
    let dir = args.mod_dir(1)?;
    let manifest = sdk::read_manifest(&dir)?;
    let checkouts = link::Checkouts {
        pumpkin_mod: &checkout,
        pumpkin,
    };
    let changed = link::link(&sdk::module_crates(&dir, &manifest), checkouts)?;
    report("linked", &changed);
    Ok(())
}

fn run_unlink(args: &[String]) -> Result<(), Failure> {
    let args = Args::parse(args, &[], &[])?;
    let dir = args.mod_dir(0)?;
    let manifest = sdk::read_manifest(&dir)?;
    let changed = link::unlink(&sdk::module_crates(&dir, &manifest))?;
    report("unlinked", &changed);
    Ok(())
}

fn report(done: &str, changed: &[PathBuf]) {
    if changed.is_empty() {
        println!("nothing to change");
    }
    for path in changed {
        println!("{done} {}", path.display());
    }
}
