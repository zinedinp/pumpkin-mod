use crate::deps;
use crate::error::ModError;
use crate::manifest::{Manifest, ModsState, ModuleKind, ModuleRef, Side};
use crate::pack::compile_crate;
use crate::target::{WASM_TRIPLE, host_triple, is_wasm, lib_file_name, min_rustc, rustc_version};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;
use tracing::{info, warn};
use zip::ZipArchive;

/// A mod's manifest, at the root of its zip and its extracted folder.
pub const MANIFEST: &str = "melon-mod.toml";

/// One timed step for the loading screen / server log.
#[derive(Debug, Clone)]
pub struct TimedStep {
    pub id: String,
    pub step: String,
    pub millis: u128,
    pub cached: bool,
}

/// A module of a mod's bundle, ready to load: a WASM component or a native
/// WIT library for this host.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreparedModule {
    /// The mod it belongs to.
    pub mod_id: String,
    pub side: Side,
    pub name: String,
    pub kind: ModuleKind,
    pub path: PathBuf,
}

/// A zip after extract and compile.
#[derive(Debug, Clone)]
pub struct PreparedMod {
    pub manifest: Manifest,
    pub zip_path: PathBuf,
    pub extracted: PathBuf,
    /// The bundle's modules for the sides being started, in manifest order.
    pub modules: Vec<PreparedModule>,
    pub steps: Vec<TimedStep>,
}

/// Whole `mods/` folder.
#[derive(Debug, Clone, Default)]
pub struct PrepareReport {
    pub mods: Vec<PreparedMod>,
    pub steps: Vec<TimedStep>,
    pub total_millis: u128,
}

/// Live line for the launcher overlay.
#[derive(Debug, Clone)]
pub struct PrepareEvent {
    pub id: String,
    pub message: String,
}

/// Where to look and where to write cache.
#[derive(Debug, Clone)]
pub struct PrepareOpts {
    pub mods_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub compile_source: bool,
    pub side: Side,
}

impl PrepareOpts {
    #[must_use]
    pub fn for_game_dir(game_dir: &Path) -> Self {
        Self {
            mods_dir: game_dir.join("mods"),
            cache_dir: game_dir.join("mods").join(".cache"),
            compile_source: true,
            side: Side::Both,
        }
    }
}

/// Scan `mods/*.zip`, check that the enabled ones fit together, then
/// extract, and build or pick each module of the sides being started.
/// Unmet dependencies are an error: the start stops. The hosts load the
/// modules from the report (Pumpkin's mod host, Melon's client modules).
pub fn prepare(
    opts: &PrepareOpts,
    mut on_event: impl FnMut(PrepareEvent),
) -> Result<PrepareReport, ModError> {
    let started = Instant::now();
    std::fs::create_dir_all(&opts.mods_dir)?;
    std::fs::create_dir_all(&opts.cache_dir)?;
    let state = load_state(opts.mods_dir.parent().unwrap_or(&opts.mods_dir))?;
    let read: Vec<_> = mod_zips(&opts.mods_dir)?
        .into_iter()
        .map(|zip_path| {
            let manifest = read_manifest(&zip_path);
            (zip_path, manifest)
        })
        .collect();
    let current: Vec<String> = read
        .iter()
        .filter_map(|(_, m)| m.as_ref().ok().map(extracted_name))
        .collect();
    prune_extracted(&opts.cache_dir, &current);
    let mut enabled = Vec::new();
    for (zip_path, manifest) in read {
        match manifest {
            Ok(manifest) if !state.is_enabled(manifest.id()) => on_event(PrepareEvent {
                id: manifest.info.id,
                message: "disabled".into(),
            }),
            Ok(manifest) => enabled.push((zip_path, manifest)),
            Err(err) => failed(&zip_path, &err, &mut on_event),
        }
    }
    let manifests: Vec<&Manifest> = enabled.iter().map(|(_, m)| m).collect();
    let problems = deps::check(&manifests, opts.side);
    if !problems.is_empty() {
        return Err(ModError::Dependencies(problems));
    }
    let mut report = PrepareReport::default();
    for (zip_path, manifest) in enabled {
        match prepare_one(opts, manifest, &zip_path, &mut on_event) {
            Ok(Some(prepared)) => {
                load_config(opts, &prepared, &mut on_event);
                report.steps.extend(prepared.steps.iter().cloned());
                report.mods.push(prepared);
            }
            Ok(None) => {}
            Err(err) => failed(&zip_path, &err, &mut on_event),
        }
    }
    // A mod that failed to build is missing to those that need it.
    let prepared: Vec<&Manifest> = report.mods.iter().map(|m| &m.manifest).collect();
    let problems = deps::check(&prepared, opts.side);
    if !problems.is_empty() {
        return Err(ModError::Dependencies(problems));
    }
    report.total_millis = started.elapsed().as_millis();
    info!(
        target: "pumpkin_mod",
        "mods ready in {}ms ({} zip{})",
        report.total_millis,
        report.mods.len(),
        if report.mods.len() == 1 { "" } else { "s" }
    );
    Ok(report)
}

/// Puts the mod's config values where mod code reads them; values that do
/// not fit are named.
fn load_config(
    opts: &PrepareOpts,
    prepared: &PreparedMod,
    on_event: &mut impl FnMut(PrepareEvent),
) {
    let game_dir = opts.mods_dir.parent().unwrap_or(&opts.mods_dir);
    let Some((id, problems)) = crate::live::load(game_dir, &prepared.extracted) else {
        return;
    };
    for problem in problems {
        warn!(target: "pumpkin_mod", "config of {id}: {problem}");
        on_event(PrepareEvent {
            id: id.clone(),
            message: format!("config: {problem}"),
        });
    }
}

/// Logs a zip that is skipped and tells the overlay.
fn failed(zip_path: &Path, err: &ModError, on_event: &mut impl FnMut(PrepareEvent)) {
    warn!(target: "pumpkin_mod", "{}: {err}", zip_path.display());
    on_event(PrepareEvent {
        id: zip_path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        message: err.to_string(),
    });
}

/// The folder under `mods/.cache` a mod extracts to.
fn extracted_name(manifest: &Manifest) -> String {
    format!("{}-{}", manifest.id(), manifest.info.version)
}

/// Removes extracted mods no zip in `mods/` makes any more, so an old
/// version's data doesn't load beside the new one.
fn prune_extracted(cache_dir: &Path, current: &[String]) {
    for dir in std::fs::read_dir(cache_dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
    {
        let stale = dir.join(MANIFEST).is_file()
            && dir
                .file_name()
                .is_none_or(|name| !current.iter().any(|c| name == c.as_str()));
        if stale && let Err(err) = std::fs::remove_dir_all(&dir) {
            warn!(target: "pumpkin_mod", "could not remove {}: {err}", dir.display());
        }
    }
}

/// `mods_dir/*.zip`, sorted.
fn mod_zips(mods_dir: &Path) -> Result<Vec<PathBuf>, ModError> {
    let mut zips: Vec<PathBuf> = std::fs::read_dir(mods_dir)?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip")))
        .collect();
    zips.sort();
    Ok(zips)
}

pub(crate) fn load_state(game_dir: &Path) -> Result<ModsState, ModError> {
    let path = game_dir.join("mods.json");
    if !path.is_file() {
        return Ok(ModsState::default());
    }
    let text = std::fs::read_to_string(path)?;
    Ok(serde_json::from_str(&text).unwrap_or_default())
}

/// Write which mod ids are disabled.
pub fn save_state(game_dir: &Path, state: &ModsState) -> Result<(), ModError> {
    let path = game_dir.join("mods.json");
    let json = serde_json::to_string_pretty(state).map_err(|e| ModError::message(e.to_string()))?;
    std::fs::write(path, json)?;
    Ok(())
}

/// The extracted folders under `mods/.cache` of the enabled zips in `mods/`;
/// none while they don't fit together ([`deps::check`]), as the start then stops.
#[must_use]
pub fn extracted_mods(cache_dir: &Path) -> Vec<PathBuf> {
    let mods_dir = cache_dir.parent().unwrap_or(cache_dir);
    let game_dir = mods_dir.parent().unwrap_or(mods_dir);
    let state = load_state(game_dir).unwrap_or_else(|_| ModsState::default());
    let manifests: Vec<Manifest> = mod_zips(mods_dir)
        .unwrap_or_default()
        .iter()
        .filter_map(|zip| read_manifest(zip).ok())
        .filter(|m| state.is_enabled(m.id()))
        .collect();
    let enabled: Vec<&Manifest> = manifests.iter().collect();
    if !deps::check(&enabled, Side::Both).is_empty() {
        return Vec::new();
    }
    let mut dirs: Vec<PathBuf> = manifests
        .iter()
        .map(|m| cache_dir.join(extracted_name(m)))
        .filter(|dir| dir.join(MANIFEST).is_file())
        .collect();
    dirs.sort();
    dirs
}

/// List zips and their manifests without compiling.
pub fn list_mods(mods_dir: &Path) -> Vec<(PathBuf, Result<Manifest, String>)> {
    mod_zips(mods_dir)
        .unwrap_or_default()
        .into_iter()
        .map(|path| {
            let manifest = read_manifest(&path).map_err(|e| e.to_string());
            (path, manifest)
        })
        .collect()
}

fn read_manifest(zip_path: &Path) -> Result<Manifest, ModError> {
    let file = File::open(zip_path)?;
    let mut archive = ZipArchive::new(file)?;
    let mut entry = archive
        .by_name(MANIFEST)
        .map_err(|_| ModError::MissingManifest {
            id: zip_path.display().to_string(),
        })?;
    let mut text = String::new();
    entry.read_to_string(&mut text)?;
    Ok(Manifest::parse(&text)?)
}

fn prepare_one(
    opts: &PrepareOpts,
    manifest: Manifest,
    zip_path: &Path,
    on_event: &mut impl FnMut(PrepareEvent),
) -> Result<Option<PreparedMod>, ModError> {
    let Some(runs) = manifest.info.side.overlap(opts.side) else {
        return Ok(None);
    };
    let id = manifest.id().to_owned();
    let event = |on_event: &mut dyn FnMut(PrepareEvent), message: String| {
        on_event(PrepareEvent {
            id: id.clone(),
            message,
        });
    };
    event(on_event, "extract".into());
    let mut steps = Vec::new();
    let extracted = extract_cached(opts, &manifest, zip_path, &mut steps)?;
    let issues = content_issues(&manifest, &extracted);
    if !issues.is_empty() {
        return Err(ModError::Contents { id, issues });
    }

    let mut modules = Vec::new();
    for module in manifest.provides.modules() {
        if !runs.covers(module.side) {
            continue;
        }
        let path = match locate(&opts.cache_dir, &manifest, &extracted, module) {
            Location::Ready(path) => path,
            Location::Build {
                crate_dir,
                triple,
                dest_dir,
            } if opts.compile_source => {
                event(on_event, format!("rustc {triple} {}", module.name));
                let (path, step) =
                    compile_or_cache(&manifest, &crate_dir, module.name, triple, &dest_dir)?;
                steps.push(step);
                path
            }
            Location::Build { .. } if module.kind == ModuleKind::Wasm => {
                return Err(ModError::message(format!(
                    "mod '{id}': modules/{} is source and compiling is off",
                    module.path()
                )));
            }
            Location::Build { .. } | Location::Missing => {
                return Err(ModError::MissingPrebuilt {
                    module: module.path(),
                    triple: host_triple().to_owned(),
                    path: zip_path.to_path_buf(),
                });
            }
        };
        modules.push(PreparedModule {
            mod_id: id.clone(),
            side: module.side,
            name: module.name.to_owned(),
            kind: module.kind,
            path,
        });
    }

    for step in &steps {
        let cache = if step.cached { " (cache)" } else { "" };
        info!(target: "pumpkin_mod", "{} {}: {}ms{cache}", step.id, step.step, step.millis);
        event(on_event, format!("{} {}ms{cache}", step.step, step.millis));
    }

    Ok(Some(PreparedMod {
        manifest,
        zip_path: zip_path.to_path_buf(),
        extracted,
        modules,
        steps,
    }))
}

/// Where a module's runnable file is, or how to build it.
enum Location {
    /// Shipped in the zip.
    Ready(PathBuf),
    /// Built from `crate_dir` for `triple` into `dest_dir` (maybe cached there).
    Build {
        crate_dir: PathBuf,
        triple: &'static str,
        dest_dir: PathBuf,
    },
    /// Neither shipped for this host nor buildable.
    Missing,
}

/// Where `module` of the mod extracted in `extracted` comes from on this host.
fn locate(
    cache_dir: &Path,
    manifest: &Manifest,
    extracted: &Path,
    module: ModuleRef<'_>,
) -> Location {
    let side_dir = extracted.join("modules").join(module.side.name());
    let crate_dir = side_dir.join(module.name);
    let has_crate = crate_dir.join("Cargo.toml").is_file();
    let cache = |triple: &str| {
        cache_dir
            .join(manifest.id())
            .join(triple)
            .join(module.side.name())
            .join(module.name)
    };
    match module.kind {
        ModuleKind::Wasm => {
            let built = side_dir.join(format!("{}.wasm", module.name));
            if built.is_file() {
                Location::Ready(built)
            } else if has_crate {
                let triple = WASM_TRIPLE;
                Location::Build {
                    dest_dir: cache(triple),
                    crate_dir,
                    triple,
                }
            } else {
                Location::Missing
            }
        }
        ModuleKind::Native => {
            let host = host_triple();
            let native = manifest.provides.native.as_ref();
            let prebuilt = native
                .is_some_and(|n| n.prebuilt_triples().any(|t| t == host))
                .then(|| prebuilt_lib(extracted, module, host))
                .flatten();
            match prebuilt {
                Some(lib) => Location::Ready(lib),
                None if native.is_some_and(|n| n.source) && has_crate && !is_wasm(host) => {
                    Location::Build {
                        dest_dir: cache(host),
                        crate_dir,
                        triple: host,
                    }
                }
                None => Location::Missing,
            }
        }
    }
}

/// The modules of the mod extracted in `extracted` for `side` that are
/// already prepared (shipped, or built by [`prepare`] into `cache_dir`).
/// For hosts that load modules apart from the [`prepare`] call; modules
/// not built yet are left out.
#[must_use]
pub fn modules_of(cache_dir: &Path, extracted: &Path, side: Side) -> Vec<PreparedModule> {
    let Some(manifest) = std::fs::read_to_string(extracted.join(MANIFEST))
        .ok()
        .and_then(|text| Manifest::parse(&text).ok())
    else {
        return Vec::new();
    };
    manifest
        .provides
        .modules()
        .filter(|module| side.covers(module.side))
        .filter_map(|module| {
            let path = match locate(cache_dir, &manifest, extracted, module) {
                Location::Ready(path) => path,
                Location::Build {
                    triple, dest_dir, ..
                } => built_file(&dest_dir, module.name, triple),
                Location::Missing => return None,
            };
            path.is_file().then(|| PreparedModule {
                mod_id: manifest.id().to_owned(),
                side: module.side,
                name: module.name.to_owned(),
                kind: module.kind,
                path,
            })
        })
        .collect()
}

/// The zip extracted to `mods/.cache/<id>-<version>`, again only when its
/// hash changed.
fn extract_cached(
    opts: &PrepareOpts,
    manifest: &Manifest,
    zip_path: &Path,
    steps: &mut Vec<TimedStep>,
) -> Result<PathBuf, ModError> {
    let hash = sha256_file(zip_path)?;
    let extracted = opts.cache_dir.join(extracted_name(manifest));
    let stamp = extracted.join(".zipsha");
    let started = Instant::now();
    let cached = stamp.is_file()
        && std::fs::read_to_string(&stamp).is_ok_and(|s| s.trim() == hash)
        && extracted.join(MANIFEST).is_file();
    if !cached {
        if extracted.exists() {
            std::fs::remove_dir_all(&extracted)?;
        }
        extract_zip(zip_path, &extracted)?;
        std::fs::write(&stamp, &hash)?;
    }
    steps.push(TimedStep {
        id: manifest.id().to_owned(),
        step: "extract".into(),
        millis: started.elapsed().as_millis(),
        cached,
    });
    Ok(extracted)
}

/// Where the extracted zip and its `[provides]` disagree; empty when they
/// match. The mod portal runs this on uploads too.
pub fn content_issues(manifest: &Manifest, dir: &Path) -> Vec<String> {
    let mut issues = Vec::new();
    let provides = &manifest.provides;
    for (declared, folder, key) in [
        (provides.assets, "assets", "assets"),
        (provides.datapack, "data", "datapack"),
    ] {
        match (declared, dir.join(folder).is_dir()) {
            (true, false) => {
                issues.push(format!("[provides] {key} is set, but {folder}/ is missing"))
            }
            (false, true) => issues.push(format!(
                "{folder}/ is there, but [provides] {key} is not set"
            )),
            _ => {}
        }
    }
    let schema = dir.join(crate::config::CONFIG_SCHEMA);
    match (provides.config, schema.is_file()) {
        (true, false) => issues.push("[provides] config is set, but config.toml is missing".into()),
        (false, true) => {
            issues.push("config.toml is there, but [provides] config is not set".into())
        }
        (true, true) => {
            let parsed = std::fs::read_to_string(&schema)
                .map_err(|e| e.to_string())
                .and_then(|text| {
                    crate::config::ConfigSchema::parse(&text).map_err(|e| e.to_string())
                });
            match parsed {
                Ok(schema) => ref_issues(dir, Some(&schema), &mut issues),
                Err(e) => issues.push(e),
            }
        }
        (false, false) => ref_issues(dir, None, &mut issues),
    }
    if let Some(icon) = &manifest.info.icon
        && !dir.join(icon).is_file()
    {
        issues.push(format!("[mod] icon {icon} is missing"));
    }
    if dir.join("src").join("Cargo.toml").is_file() || dir.join("wasm").is_dir() {
        issues.push("src/ and wasm/ are the layout of host API 1: module crates go in modules/<side>/<name>/".into());
    }
    module_issues(manifest, dir, &mut issues);
    native_dir_issues(manifest, dir, &mut issues);
    issues.extend(crate::channel::read_dir(dir, manifest.id()).1);
    issues
}

/// `modules/<side>/` holds the declared modules, built or as a crate, and
/// nothing else; native ones have their crate or libs.
fn module_issues(manifest: &Manifest, dir: &Path, issues: &mut Vec<String>) {
    let modules_dir = dir.join("modules");
    for name in dir_names(&modules_dir) {
        if name != "client" && name != "server" {
            issues.push(format!(
                "modules/{name}: modules go in modules/client/ or modules/server/"
            ));
        }
    }
    let provides = &manifest.provides;
    for module in provides.modules() {
        let (side, name) = (module.side.name(), module.name);
        let side_dir = modules_dir.join(side);
        let has_crate = side_dir.join(name).join("Cargo.toml").is_file();
        let built = side_dir.join(format!("{name}.wasm")).is_file();
        match module.kind {
            ModuleKind::Wasm if !built && !has_crate => {
                issues.push(format!("[provides.modules] {side} module {name} needs modules/{side}/{name}.wasm or its crate"));
            }
            ModuleKind::Wasm => {}
            ModuleKind::Native => {
                if built {
                    issues.push(format!("modules/{side}/{name}.wasm: {side}/{name} runs natively ([provides.native] modules)"));
                }
                let Some(native) = &provides.native else {
                    continue;
                };
                if native.source && !has_crate {
                    issues.push(format!(
                        "[provides.native] source needs modules/{side}/{name}/Cargo.toml"
                    ));
                }
                for triple in native.prebuilt_triples() {
                    if prebuilt_lib(dir, module, triple).is_none() {
                        let lib = lib_file_name(name, triple);
                        issues.push(format!(
                            "[provides.native] prebuilt needs native/{triple}/{side}/{lib}"
                        ));
                    }
                }
            }
        }
    }
    for (side, list) in [
        (Side::Client, &provides.modules.client),
        (Side::Server, &provides.modules.server),
    ] {
        for entry in dir_names(&modules_dir.join(side.name())) {
            let module = entry.strip_suffix(".wasm").unwrap_or(&entry);
            if !list.iter().any(|n| n == module) {
                issues.push(format!(
                    "modules/{}/{entry} is not in [provides.modules] {}",
                    side.name(),
                    side.name()
                ));
            }
        }
    }
}

/// `native/<triple>/<side>/` holds the libs of native modules, for listed triples only.
fn native_dir_issues(manifest: &Manifest, dir: &Path, issues: &mut Vec<String>) {
    let native_dir = dir.join("native");
    let Some(native) = &manifest.provides.native else {
        if native_dir.exists() {
            issues.push("native/ is there, but [provides.native] is not".into());
        }
        return;
    };
    let listed: Vec<&str> = native.prebuilt_triples().collect();
    for triple in dir_names(&native_dir) {
        if !listed.contains(&triple.as_str()) {
            issues.push(format!(
                "native/{triple} is not in [provides.native] prebuilt"
            ));
            continue;
        }
        for side in dir_names(&native_dir.join(&triple)) {
            if side != "client" && side != "server" {
                issues.push(format!(
                    "native/{triple}/{side}: libs go in native/{triple}/client/ or server/"
                ));
                continue;
            }
            for lib in dir_names(&native_dir.join(&triple).join(&side)) {
                let known = manifest.provides.modules().any(|m| {
                    m.kind == ModuleKind::Native
                        && m.side.name() == side
                        && lib_file_name(m.name, &triple) == lib
                });
                if !known {
                    issues.push(format!(
                        "native/{triple}/{side}/{lib} is no native module's library"
                    ));
                }
            }
        }
    }
}

/// Every `{"$config": ...}` in `data/**/*.json` names a value option of `schema`.
fn ref_issues(dir: &Path, schema: Option<&crate::config::ConfigSchema>, issues: &mut Vec<String>) {
    let mut stack = vec![dir.join("data")];
    let mut files = Vec::new();
    while let Some(folder) = stack.pop() {
        for entry in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("json"))
            {
                files.push(path);
            }
        }
    }
    files.sort();
    for path in files {
        let Some(json) = std::fs::read_to_string(&path)
            .ok()
            .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        else {
            continue;
        };
        let shown = path
            .strip_prefix(dir)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        for key in crate::live::config_refs(&json) {
            let fits = schema
                .and_then(|s| s.option(&key))
                .is_some_and(|o| !matches!(o.kind, crate::config::Kind::Label));
            if !fits {
                issues.push(format!(
                    "{shown}: {} '{key}' is no option of config.toml",
                    crate::live::CONFIG_REF
                ));
            }
        }
    }
}

/// The names in `dir`, none when it is missing.
fn dir_names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// The crate at `crate_dir` built as `name` for `triple` into `dest_dir`,
/// or the copy there when the source is unchanged.
fn compile_or_cache(
    manifest: &Manifest,
    crate_dir: &Path,
    name: &str,
    triple: &str,
    dest_dir: &Path,
) -> Result<(PathBuf, TimedStep), ModError> {
    std::fs::create_dir_all(dest_dir)?;
    let dest = built_file(dest_dir, name, triple);
    let step = |millis, cached| TimedStep {
        id: manifest.id().to_owned(),
        step: format!("rustc {triple} {name}"),
        millis,
        cached,
    };
    let src_hash = hash_tree(crate_dir)?;
    let stamp = dest_dir.join(".srchash");
    if dest.is_file()
        && stamp.is_file()
        && std::fs::read_to_string(&stamp).is_ok_and(|s| s == src_hash)
    {
        return Ok((dest, step(0, true)));
    }
    if let Some(need) = min_rustc(manifest.info.api) {
        let found = rustc_version(crate_dir);
        if found.as_ref().is_none_or(|found| *found < need) {
            return Err(ModError::RustcTooOld {
                id: manifest.id().to_owned(),
                need,
                found,
            });
        }
    }
    let started = Instant::now();
    let artifact = compile_crate(crate_dir, name, triple)?;
    std::fs::copy(&artifact, &dest)?;
    // Hashed again: cargo writes a Cargo.lock into a crate that had none.
    std::fs::write(stamp, hash_tree(crate_dir)?)?;
    Ok((dest, step(started.elapsed().as_millis(), false)))
}

/// The file [`compile_or_cache`] writes for module `name` built for `triple`.
fn built_file(dest_dir: &Path, name: &str, triple: &str) -> PathBuf {
    if is_wasm(triple) {
        dest_dir.join(format!("{name}.wasm"))
    } else {
        dest_dir.join(lib_file_name(name, triple))
    }
}

/// `native/<triple>/<side>/<lib>` of a native module, when the zip has it.
fn prebuilt_lib(extracted: &Path, module: ModuleRef<'_>, triple: &str) -> Option<PathBuf> {
    let path = extracted
        .join("native")
        .join(triple)
        .join(module.side.name())
        .join(lib_file_name(module.name, triple));
    path.is_file().then_some(path)
}

fn sha256_file(path: &Path) -> Result<String, ModError> {
    let mut hasher = Sha256::new();
    let mut file = File::open(path)?;
    let mut buf = [0u8; 8192];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

fn hash_tree(dir: &Path) -> Result<String, ModError> {
    let mut hasher = Sha256::new();
    hash_walk(&mut hasher, dir)?;
    Ok(hex::encode(hasher.finalize()))
}

fn hash_walk(hasher: &mut Sha256, dir: &Path) -> Result<(), ModError> {
    let mut entries: Vec<_> = std::fs::read_dir(dir)?.filter_map(Result::ok).collect();
    entries.sort_by_key(std::fs::DirEntry::file_name);
    for entry in entries {
        let name = entry.file_name();
        if name == "target" || name == ".git" {
            continue;
        }
        let path = entry.path();
        hasher.update(name.to_string_lossy().as_bytes());
        if path.is_dir() {
            hash_walk(hasher, &path)?;
        } else {
            hasher.update(std::fs::read(path)?);
        }
    }
    Ok(())
}

fn extract_zip(zip_path: &Path, dest: &Path) -> Result<(), ModError> {
    std::fs::create_dir_all(dest)?;
    let file = File::open(zip_path)?;
    let mut archive = ZipArchive::new(file)?;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        let Some(rel) = entry.enclosed_name() else {
            continue;
        };
        if rel
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
        {
            continue;
        }
        let out = dest.join(rel);
        if entry.is_dir() {
            std::fs::create_dir_all(&out)?;
            continue;
        }
        if let Some(parent) = out.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut dest_file = File::create(&out)?;
        std::io::copy(&mut entry, &mut dest_file)?;
        dest_file.flush()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pack::pack_dir;
    use std::io::Write;
    use zip::ZipWriter;
    use zip::write::SimpleFileOptions;

    /// A manifest for `id` with `extra` lines in `[mod]` and `tables` after it.
    fn manifest(id: &str, extra: &str, tables: &str) -> String {
        format!(
            "[mod]\nid = \"{id}\"\nversion = \"0.1.0\"\napi = 2\n{extra}\n{tables}\n[origin]\nai = \"none\"\n"
        )
    }

    /// `mods/<id>.zip` in `game` holding `files`.
    fn write_zip(game: &Path, id: &str, files: &[(&str, &[u8])]) -> PathBuf {
        let mods = game.join("mods");
        std::fs::create_dir_all(&mods).unwrap();
        let zip_path = mods.join(format!("{id}.zip"));
        let mut zip = ZipWriter::new(File::create(&zip_path).unwrap());
        for (name, bytes) in files {
            zip.start_file(*name, SimpleFileOptions::default()).unwrap();
            zip.write_all(bytes).unwrap();
        }
        zip.finish().unwrap();
        zip_path
    }

    fn opts(game: &Path) -> PrepareOpts {
        PrepareOpts {
            compile_source: false,
            ..PrepareOpts::for_game_dir(game)
        }
    }

    #[test]
    fn content_zip_extracts_without_rustc() {
        let dir = tempfile::tempdir().unwrap();
        let toml = manifest("hello", "", "[provides]\ndatapack = true\n");
        write_zip(
            dir.path(),
            "hello",
            &[(MANIFEST, toml.as_bytes()), ("data/hello/note.txt", b"hi")],
        );
        let report = prepare(&opts(dir.path()), |_| {}).unwrap();
        assert_eq!(report.mods.len(), 1);
        assert_eq!(report.mods[0].manifest.id(), "hello");
        assert!(
            report.mods[0]
                .extracted
                .join("data/hello/note.txt")
                .is_file()
        );
    }

    #[test]
    fn config_values_load_with_the_mod_and_refs_are_checked() {
        let dir = tempfile::tempdir().unwrap();
        let toml = manifest("cfgref", "", "[provides]\ndatapack = true\nconfig = true\n");
        let schema = "[[category]]\nid = \"c\"\nname = \"C\"\n[[category.option]]\nid = \"hardness\"\ntype = \"float\"\nmin = 1\nmax = 9\n";
        let block = r#"{"id": "cfgref:b", "hardness": {"$config": "hardness"}}"#;
        write_zip(
            dir.path(),
            "cfgref",
            &[
                (MANIFEST, toml.as_bytes()),
                ("config.toml", schema.as_bytes()),
                ("data/cfgref/blocks/b.json", block.as_bytes()),
            ],
        );
        std::fs::create_dir_all(dir.path().join("config")).unwrap();
        std::fs::write(dir.path().join("config/cfgref.toml"), "hardness = 2.5\n").unwrap();
        let report = prepare(&opts(dir.path()), |_| {}).unwrap();
        assert_eq!(report.mods.len(), 1);
        assert_eq!(
            crate::live::value("cfgref", "hardness"),
            Some(crate::config::Value::Float(2.5))
        );

        let extracted = &report.mods[0].extracted;
        std::fs::write(
            extracted.join("data/cfgref/blocks/c.json"),
            r#"{"a": {"$config": "nope"}}"#,
        )
        .unwrap();
        let issues = content_issues(&report.mods[0].manifest, extracted);
        assert_eq!(
            issues,
            ["data/cfgref/blocks/c.json: $config 'nope' is no option of config.toml"]
        );
    }

    #[test]
    fn pack_dir_writes_a_zip_with_manifest() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("hello");
        std::fs::create_dir_all(root.join("assets/hello")).unwrap();
        std::fs::write(
            root.join(MANIFEST),
            manifest("hello", "", "[provides]\nassets = true\n"),
        )
        .unwrap();
        std::fs::write(root.join("assets/hello/a.txt"), "x").unwrap();
        let out = dir.path().join("hello.zip");
        pack_dir(&root, &out, &[]).unwrap();
        assert_eq!(read_manifest(&out).unwrap().id(), "hello");
    }

    #[test]
    fn stealframe_assets_extract() {
        let dir = tempfile::tempdir().unwrap();
        let toml = manifest("hello", "", "[provides]\nassets = true\ndatapack = true\n");
        write_zip(
            dir.path(),
            "hello",
            &[
                (MANIFEST, toml.as_bytes()),
                (
                    "assets/hello/blockstates/stealframe.json",
                    br#"{"variants":{"":{"model":"hello:block/stealframe"}}}"#,
                ),
                (
                    "assets/hello/lang/en_us.json",
                    br#"{"block.hello.stealframe":"Stealframe"}"#,
                ),
                (
                    "data/hello/blocks/stealframe.json",
                    br#"{"id":"hello:stealframe","name":"Stealframe"}"#,
                ),
            ],
        );
        let report = prepare(&opts(dir.path()), |_| {}).unwrap();
        let extracted = &report.mods[0].extracted;
        assert!(
            extracted
                .join("assets/hello/blockstates/stealframe.json")
                .is_file()
        );
        assert!(
            extracted
                .join("data/hello/blocks/stealframe.json")
                .is_file()
        );
    }

    #[test]
    fn extracted_mods_lists_enabled_cache() {
        let dir = tempfile::tempdir().unwrap();
        let cache = dir.path().join("mods").join(".cache");
        let hello = cache.join("hello-0.1.0");
        std::fs::create_dir_all(&hello).unwrap();
        let toml = manifest("hello", "", "");
        std::fs::write(hello.join(MANIFEST), &toml).unwrap();
        assert!(extracted_mods(&cache).is_empty(), "no zip, nothing loads");
        write_zip(dir.path(), "hello", &[(MANIFEST, toml.as_bytes())]);
        assert_eq!(extracted_mods(&cache), vec![hello]);
        save_state(
            dir.path(),
            &ModsState {
                disabled: vec!["hello".into()],
            },
        )
        .unwrap();
        assert!(extracted_mods(&cache).is_empty(), "off, nothing loads");
    }

    #[test]
    fn mods_that_do_not_fit_stop_and_load_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let cache = dir.path().join("mods").join(".cache");
        let old = manifest("hello", "", "");
        let new = old.replace("0.1.0", "0.2.0");
        write_zip(dir.path(), "hello", &[(MANIFEST, old.as_bytes())]);
        write_zip(dir.path(), "hello-new", &[(MANIFEST, new.as_bytes())]);
        let err = prepare(&opts(dir.path()), |_| {}).unwrap_err();
        assert!(
            err.to_string().contains("hello is installed twice"),
            "{err}"
        );
        assert!(extracted_mods(&cache).is_empty());

        std::fs::remove_file(dir.path().join("mods/hello-new.zip")).unwrap();
        prepare(&opts(dir.path()), |_| {}).unwrap();
        assert_eq!(extracted_mods(&cache).len(), 1);
        // An outdated dependency stops the start as a missing one does.
        let app = manifest("app", "", "[dependencies]\nhello = \"^0.2\"\n");
        write_zip(dir.path(), "app", &[(MANIFEST, app.as_bytes())]);
        let err = prepare(&opts(dir.path()), |_| {}).unwrap_err();
        assert!(
            err.to_string()
                .contains("app needs hello ^0.2, found 0.1.0"),
            "{err}"
        );
        assert!(extracted_mods(&cache).is_empty());
    }

    #[test]
    fn an_updated_mod_leaves_no_old_version_behind() {
        let dir = tempfile::tempdir().unwrap();
        let cache = dir.path().join("mods").join(".cache");
        let old = cache.join("hello-0.0.9");
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join(MANIFEST), manifest("hello", "", "")).unwrap();
        let compiled = cache.join("hello").join("x");
        std::fs::create_dir_all(&compiled).unwrap();
        let toml = manifest("hello", "", "");
        write_zip(dir.path(), "hello", &[(MANIFEST, toml.as_bytes())]);
        prepare(&opts(dir.path()), |_| {}).unwrap();
        assert_eq!(extracted_mods(&cache), vec![cache.join("hello-0.1.0")]);
        assert!(compiled.is_dir(), "compile caches stay");
    }

    #[test]
    fn contents_must_match_the_manifest() {
        let dir = tempfile::tempdir().unwrap();
        let toml = manifest(
            "hello",
            "",
            "[provides]\nassets = true\n[provides.modules]\nserver = [\"logic\", \"fast\"]\n\
             [provides.native]\nmodules = [\"server/fast\"]\n",
        );
        write_zip(
            dir.path(),
            "hello",
            &[
                (MANIFEST, toml.as_bytes()),
                ("data/hello/x.json", b"{}"),
                ("modules/server.wasm", b""),
                ("modules/server/fast.wasm", b""),
                ("src/Cargo.toml", b""),
            ],
        );
        let mut messages = Vec::new();
        let report = prepare(&opts(dir.path()), |e| messages.push(e.message)).unwrap();
        assert!(report.mods.is_empty());
        let message = messages.last().unwrap();
        for expected in [
            "assets/ is missing",
            "data/ is there",
            "layout of host API 1",
            "module logic needs",
            "modules/server.wasm",
            "fast runs natively",
            "source needs modules/server/fast/Cargo.toml",
        ] {
            assert!(message.contains(expected), "{expected}: {message}");
        }
    }

    #[test]
    fn a_listed_prebuilt_lib_is_taken_before_source() {
        let dir = tempfile::tempdir().unwrap();
        let host = host_triple();
        let toml = manifest(
            "hello",
            "",
            &format!(
                "[provides.modules]\nserver = [\"fast\"]\n[provides.native]\nmodules = [\"server/fast\"]\nprebuilt = [\"{host}\"]\n"
            ),
        );
        let lib = format!("native/{host}/server/{}", lib_file_name("fast", host));
        write_zip(
            dir.path(),
            "hello",
            &[
                (MANIFEST, toml.as_bytes()),
                (
                    "modules/server/fast/Cargo.toml",
                    b"[package]\nname = \"broken\"\n",
                ),
                (lib.as_str(), b"lib"),
            ],
        );
        // Compiling on: the broken crate would fail if it were built.
        let report = prepare(&PrepareOpts::for_game_dir(dir.path()), |_| {}).unwrap();
        let module = &report.mods[0].modules[0];
        assert_eq!(
            (module.kind, module.name.as_str(), module.mod_id.as_str()),
            (ModuleKind::Native, "fast", "hello")
        );
        assert!(module.path.ends_with(lib_file_name("fast", host)));
        assert!(module.path.starts_with(&report.mods[0].extracted));
    }

    #[test]
    fn source_without_rustc_or_prebuilt_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let toml = manifest(
            "hello",
            "",
            "[provides.modules]\nserver = [\"fast\"]\n[provides.native]\nmodules = [\"server/fast\"]\n",
        );
        write_zip(
            dir.path(),
            "hello",
            &[
                (MANIFEST, toml.as_bytes()),
                ("modules/server/fast/Cargo.toml", b""),
            ],
        );
        let mut messages = Vec::new();
        let report = prepare(&opts(dir.path()), |e| messages.push(e.message)).unwrap();
        assert!(report.mods.is_empty());
        let message = messages.last().unwrap();
        assert!(
            message.contains("no native library of module server/fast"),
            "{messages:?}"
        );
    }

    #[test]
    fn modules_are_prepared_for_their_side_only() {
        let dir = tempfile::tempdir().unwrap();
        let toml = manifest(
            "hello",
            "",
            "[provides.modules]\nclient = [\"hud\"]\nserver = [\"logic\", \"gen\"]\n",
        );
        write_zip(
            dir.path(),
            "hello",
            &[
                (MANIFEST, toml.as_bytes()),
                ("modules/client/hud.wasm", b"c"),
                ("modules/server/logic.wasm", b"l"),
                ("modules/server/gen.wasm", b"g"),
            ],
        );
        let opts = PrepareOpts {
            side: Side::Server,
            ..opts(dir.path())
        };
        let report = prepare(&opts, |_| {}).unwrap();
        let names: Vec<&str> = report.mods[0]
            .modules
            .iter()
            .map(|m| m.name.as_str())
            .collect();
        assert_eq!(names, ["logic", "gen"]);
        assert!(
            report.mods[0]
                .modules
                .iter()
                .all(|m| m.kind == ModuleKind::Wasm && m.side == Side::Server)
        );
        assert!(
            !dir.path().join("plugins").exists(),
            "modules are no plugins"
        );

        let found = modules_of(&opts.cache_dir, &report.mods[0].extracted, Side::Client);
        assert_eq!(found.len(), 1);
        assert_eq!(
            (found[0].name.as_str(), found[0].side),
            ("hud", Side::Client)
        );
        assert_eq!(
            modules_of(&opts.cache_dir, &report.mods[0].extracted, Side::Both).len(),
            3
        );
    }

    /// Builds a native module crate with rustc: no dependencies, so it
    /// builds offline. The second start takes it from the cache.
    #[test]
    fn a_native_module_builds_from_source_once() {
        let dir = tempfile::tempdir().unwrap();
        let toml = manifest(
            "hello",
            "",
            "[provides.modules]\nserver = [\"fast\", \"other\"]\n\
             [provides.native]\nmodules = [\"server/fast\", \"server/other\"]\n",
        );
        let cargo = |name: &str| {
            format!(
                "[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\
                 [lib]\ncrate-type = [\"cdylib\"]\n[workspace]\n"
            )
        };
        let (fast, other) = (cargo("fast"), cargo("other"));
        let lib = b"#[unsafe(no_mangle)]\npub extern \"C\" fn answer() -> u32 { 42 }\n";
        write_zip(
            dir.path(),
            "hello",
            &[
                (MANIFEST, toml.as_bytes()),
                ("modules/server/fast/Cargo.toml", fast.as_bytes()),
                ("modules/server/fast/src/lib.rs", lib),
                ("modules/server/other/Cargo.toml", other.as_bytes()),
                ("modules/server/other/src/lib.rs", lib),
            ],
        );
        let opts = PrepareOpts::for_game_dir(dir.path());
        let report = prepare(&opts, |_| {}).unwrap();
        let modules = &report.mods[0].modules;
        assert_eq!(modules.len(), 2);
        for module in modules {
            assert!(module.path.is_file(), "{}", module.path.display());
            assert!(module.path.starts_with(opts.cache_dir.join("hello")));
        }
        assert!(
            report
                .steps
                .iter()
                .filter(|s| s.step.starts_with("rustc"))
                .all(|s| !s.cached)
        );
        // Each module has its own stamp: both stay cached.
        let again = prepare(&opts, |_| {}).unwrap();
        let rustc: Vec<&TimedStep> = again
            .steps
            .iter()
            .filter(|s| s.step.starts_with("rustc"))
            .collect();
        assert_eq!(rustc.len(), 2);
        assert!(rustc.iter().all(|s| s.cached), "{rustc:?}");
        assert_eq!(
            modules_of(&opts.cache_dir, &again.mods[0].extracted, Side::Server),
            again.mods[0].modules
        );
    }

    #[test]
    fn an_unmet_dependency_stops_the_start() {
        let dir = tempfile::tempdir().unwrap();
        let app = manifest("app", "", "[dependencies]\nlib = \"^1\"\n");
        write_zip(dir.path(), "app", &[(MANIFEST, app.as_bytes())]);
        let err = prepare(&opts(dir.path()), |_| {}).unwrap_err();
        assert!(matches!(err, ModError::Dependencies(_)), "{err}");
        assert!(err.to_string().contains("app needs lib ^1"), "{err}");
    }

    #[test]
    fn a_dependency_that_fails_to_prepare_stops_the_start() {
        let dir = tempfile::tempdir().unwrap();
        // `lib` says it has assets but ships none.
        let lib = manifest("lib", "", "[provides]\nassets = true\n");
        let app = manifest("app", "", "[dependencies]\nlib = \"*\"\n");
        write_zip(dir.path(), "lib", &[(MANIFEST, lib.as_bytes())]);
        write_zip(dir.path(), "app", &[(MANIFEST, app.as_bytes())]);
        let err = prepare(&opts(dir.path()), |_| {}).unwrap_err();
        assert!(matches!(err, ModError::Dependencies(_)), "{err}");
    }
}
