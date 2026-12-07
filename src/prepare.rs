use crate::deps;
use crate::error::ModError;
use crate::manifest::{Manifest, ModsState, Side};
use crate::pack::compile_crate;
use crate::target::{host_triple, is_wasm, lib_file_name, min_rustc, rustc_version};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;
use tracing::{info, warn};
use zip::ZipArchive;

const MANIFEST: &str = "melon-mod.toml";

/// One timed step for the loading screen / server log.
#[derive(Debug, Clone)]
pub struct TimedStep {
    pub id: String,
    pub step: String,
    pub millis: u128,
    pub cached: bool,
}

/// A WASM module of a mod's bundle, ready to load.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreparedWasm {
    pub side: Side,
    pub name: String,
    pub path: PathBuf,
}

/// A zip after extract and compile.
#[derive(Debug, Clone)]
pub struct PreparedMod {
    pub manifest: Manifest,
    pub zip_path: PathBuf,
    pub extracted: PathBuf,
    pub native_lib: Option<PathBuf>,
    /// The bundle's modules for the sides being started.
    pub wasm: Vec<PreparedWasm>,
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
    pub plugins_dir: Option<PathBuf>,
    pub compile_source: bool,
    pub side: Side,
}

impl PrepareOpts {
    #[must_use]
    pub fn for_game_dir(game_dir: &Path) -> Self {
        Self {
            mods_dir: game_dir.join("mods"),
            cache_dir: game_dir.join("mods").join(".cache"),
            plugins_dir: Some(game_dir.join("plugins")),
            compile_source: true,
            side: Side::Both,
        }
    }
}

/// Scan `mods/*.zip`, check that the enabled ones fit together, then
/// extract, compile source or pick prebuilt, and hand server WASM modules
/// to `plugins/`. Unmet dependencies are an error: the start stops.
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
fn load_config(opts: &PrepareOpts, prepared: &PreparedMod, on_event: &mut impl FnMut(PrepareEvent)) {
    let game_dir = opts.mods_dir.parent().unwrap_or(&opts.mods_dir);
    let Some((id, problems)) = crate::live::load(game_dir, &prepared.extracted) else {
        return;
    };
    for problem in problems {
        warn!(target: "pumpkin_mod", "config of {id}: {problem}");
        on_event(PrepareEvent { id: id.clone(), message: format!("config: {problem}") });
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
    for dir in std::fs::read_dir(cache_dir).into_iter().flatten().flatten().map(|e| e.path()) {
        let stale = dir.join(MANIFEST).is_file()
            && dir.file_name().is_none_or(|name| !current.iter().any(|c| name == c.as_str()));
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

    let native_lib = match &manifest.provides.native {
        None => None,
        Some(native) => {
            let host = host_triple();
            let prebuilt = native
                .prebuilt_triples()
                .any(|t| t == host)
                .then(|| prebuilt_lib(&extracted, &id, host))
                .flatten();
            match prebuilt {
                Some(lib) => Some(lib),
                None if native.source && opts.compile_source && !is_wasm(host) => {
                    event(on_event, format!("rustc {host}"));
                    let dest = opts.cache_dir.join(&id).join(host);
                    let (lib, step) =
                        compile_or_cache(&manifest, &extracted.join("src"), &id, host, &dest)?;
                    steps.push(step);
                    Some(lib)
                }
                None => {
                    return Err(ModError::MissingPrebuilt {
                        triple: host.to_owned(),
                        path: zip_path.to_path_buf(),
                    });
                }
            }
        }
    };

    let mut wasm = Vec::new();
    for (side, name) in manifest.provides.wasm.iter() {
        if !runs.covers(side) {
            continue;
        }
        let dir = extracted.join("wasm").join(side.name());
        let file = dir.join(format!("{name}.wasm"));
        let path = if file.is_file() {
            file
        } else if opts.compile_source {
            let triple = crate::target::wasm_triple(&dir.join(name));
            event(on_event, format!("rustc {triple} {name}"));
            let dest = opts.cache_dir.join(&id).join(triple).join(side.name());
            let (path, step) = compile_or_cache(&manifest, &dir.join(name), name, triple, &dest)?;
            steps.push(step);
            path
        } else {
            return Err(ModError::message(format!(
                "mod '{id}': wasm/{}/{name} is source and compiling is off",
                side.name()
            )));
        };
        wasm.push(PreparedWasm {
            side,
            name: name.to_owned(),
            path,
        });
    }

    // Until the bundle loader exists, Pumpkin's plugin loader runs the
    // server modules, one plugin each.
    if let Some(plugins) = &opts.plugins_dir {
        for module in wasm.iter().filter(|m| m.side == Side::Server) {
            std::fs::create_dir_all(plugins)?;
            let dest = plugins.join(format!("{id}.{}.wasm", module.name));
            std::fs::copy(&module.path, &dest)?;
            crate::live::register_plugin(&dest, &id);
        }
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
        native_lib,
        wasm,
        steps,
    }))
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
            (true, false) => issues.push(format!("[provides] {key} is set, but {folder}/ is missing")),
            (false, true) => issues.push(format!("{folder}/ is there, but [provides] {key} is not set")),
            _ => {}
        }
    }
    let schema = dir.join(crate::config::CONFIG_SCHEMA);
    match (provides.config, schema.is_file()) {
        (true, false) => issues.push("[provides] config is set, but config.toml is missing".into()),
        (false, true) => issues.push("config.toml is there, but [provides] config is not set".into()),
        (true, true) => {
            let parsed = std::fs::read_to_string(&schema)
                .map_err(|e| e.to_string())
                .and_then(|text| crate::config::ConfigSchema::parse(&text).map_err(|e| e.to_string()));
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
    let src = dir.join("src").join("Cargo.toml").is_file();
    match &provides.native {
        None if src || dir.join("native").exists() => {
            issues.push("src/ or native/ is there, but [provides.native] is not".into());
        }
        None => {}
        Some(native) => {
            if native.source && !src {
                issues.push("[provides.native] source needs src/Cargo.toml".into());
            }
            let listed: Vec<&str> = native.prebuilt_triples().collect();
            for triple in &listed {
                if prebuilt_lib(dir, manifest.id(), triple).is_none() {
                    let lib = lib_file_name(manifest.id(), triple);
                    issues.push(format!("[provides.native] prebuilt needs native/{triple}/{lib}"));
                }
            }
            for name in dir_names(&dir.join("native")) {
                if !listed.contains(&name.as_str()) {
                    issues.push(format!("native/{name} is not in [provides.native] prebuilt"));
                }
            }
        }
    }
    wasm_issues(manifest, &dir.join("wasm"), &mut issues);
    issues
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
            } else if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("json")) {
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
        let shown = path.strip_prefix(dir).unwrap_or(&path).to_string_lossy().replace('\\', "/");
        for key in crate::live::config_refs(&json) {
            let fits = schema
                .and_then(|s| s.option(&key))
                .is_some_and(|o| !matches!(o.kind, crate::config::Kind::Label));
            if !fits {
                issues.push(format!("{shown}: {} '{key}' is no option of config.toml", crate::live::CONFIG_REF));
            }
        }
    }
}

/// `wasm/<side>/` holds the declared modules, built or as a crate, and
/// nothing else.
fn wasm_issues(manifest: &Manifest, wasm: &Path, issues: &mut Vec<String>) {
    let modules = &manifest.provides.wasm;
    for name in dir_names(wasm) {
        if name != "client" && name != "server" {
            issues.push(format!("wasm/{name}: modules go in wasm/client/ or wasm/server/"));
        }
    }
    for (side, list) in [(Side::Client, &modules.client), (Side::Server, &modules.server)] {
        let dir = wasm.join(side.name());
        for name in list {
            let built = dir.join(format!("{name}.wasm")).is_file();
            if !built && !dir.join(name).join("Cargo.toml").is_file() {
                issues.push(format!(
                    "[provides.wasm] {} module {name} needs wasm/{}/{name}.wasm or its crate",
                    side.name(),
                    side.name()
                ));
            }
        }
        for entry in dir_names(&dir) {
            let module = entry.strip_suffix(".wasm").unwrap_or(&entry);
            if !list.iter().any(|n| n == module) {
                issues.push(format!(
                    "wasm/{}/{entry} is not in [provides.wasm] {}",
                    side.name(),
                    side.name()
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
    let dest = if is_wasm(triple) {
        dest_dir.join(format!("{name}.wasm"))
    } else {
        dest_dir.join(lib_file_name(name, triple))
    };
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
    std::fs::write(stamp, src_hash)?;
    Ok((dest, step(started.elapsed().as_millis(), false)))
}

fn prebuilt_lib(extracted: &Path, id: &str, triple: &str) -> Option<PathBuf> {
    let path = extracted
        .join("native")
        .join(triple)
        .join(lib_file_name(id, triple));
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
            "[mod]\nid = \"{id}\"\nversion = \"0.1.0\"\napi = 1\n{extra}\n{tables}\n[origin]\nai = \"none\"\n"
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
        assert!(report.mods[0].extracted.join("data/hello/note.txt").is_file());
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
        assert_eq!(crate::live::value("cfgref", "hardness"), Some(crate::config::Value::Float(2.5)));

        let extracted = &report.mods[0].extracted;
        std::fs::write(extracted.join("data/cfgref/blocks/c.json"), r#"{"a": {"$config": "nope"}}"#).unwrap();
        let issues = content_issues(&report.mods[0].manifest, extracted);
        assert_eq!(issues, ["data/cfgref/blocks/c.json: $config 'nope' is no option of config.toml"]);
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
        assert!(extracted.join("assets/hello/blockstates/stealframe.json").is_file());
        assert!(extracted.join("data/hello/blocks/stealframe.json").is_file());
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
        save_state(dir.path(), &ModsState { disabled: vec!["hello".into()] }).unwrap();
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
        assert!(err.to_string().contains("hello is installed twice"), "{err}");
        assert!(extracted_mods(&cache).is_empty());

        std::fs::remove_file(dir.path().join("mods/hello-new.zip")).unwrap();
        prepare(&opts(dir.path()), |_| {}).unwrap();
        assert_eq!(extracted_mods(&cache).len(), 1);
        // An outdated dependency stops the start as a missing one does.
        let app = manifest("app", "", "[dependencies]\nhello = \"^0.2\"\n");
        write_zip(dir.path(), "app", &[(MANIFEST, app.as_bytes())]);
        let err = prepare(&opts(dir.path()), |_| {}).unwrap_err();
        assert!(err.to_string().contains("app needs hello ^0.2, found 0.1.0"), "{err}");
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
            "[provides]\nassets = true\n[provides.native]\n[provides.wasm]\nserver = [\"logic\"]\n",
        );
        write_zip(
            dir.path(),
            "hello",
            &[
                (MANIFEST, toml.as_bytes()),
                ("data/hello/x.json", b"{}"),
                ("wasm/server.wasm", b""),
            ],
        );
        let mut messages = Vec::new();
        let report = prepare(&opts(dir.path()), |e| messages.push(e.message)).unwrap();
        assert!(report.mods.is_empty());
        let message = messages.last().unwrap();
        for expected in [
            "assets/ is missing",
            "data/ is there",
            "needs src/Cargo.toml",
            "module logic needs",
            "wasm/server.wasm",
        ] {
            assert!(message.contains(expected), "{expected}: {message}");
        }
    }

    #[test]
    fn a_listed_prebuilt_lib_is_taken_before_source() {
        let dir = tempfile::tempdir().unwrap();
        let host = host_triple();
        let toml = manifest("hello", "", &format!("[provides.native]\nprebuilt = [\"{host}\"]\n"));
        let lib = format!("native/{host}/{}", lib_file_name("hello", host));
        write_zip(
            dir.path(),
            "hello",
            &[
                (MANIFEST, toml.as_bytes()),
                ("src/Cargo.toml", b"[package]\nname = \"broken\"\n"),
                (lib.as_str(), b"lib"),
            ],
        );
        // Compiling on: the broken crate would fail if it were built.
        let report = prepare(&PrepareOpts::for_game_dir(dir.path()), |_| {}).unwrap();
        let native = report.mods[0].native_lib.as_ref().unwrap();
        assert!(native.ends_with(lib_file_name("hello", host)));
        assert!(native.starts_with(&report.mods[0].extracted));
    }

    #[test]
    fn source_without_rustc_or_prebuilt_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let toml = manifest("hello", "", "[provides.native]\n");
        write_zip(
            dir.path(),
            "hello",
            &[(MANIFEST, toml.as_bytes()), ("src/Cargo.toml", b"")],
        );
        let mut messages = Vec::new();
        let report = prepare(&opts(dir.path()), |e| messages.push(e.message)).unwrap();
        assert!(report.mods.is_empty());
        assert!(messages.last().unwrap().contains("no native library"), "{messages:?}");
    }

    #[test]
    fn server_modules_go_to_plugins_one_each() {
        let dir = tempfile::tempdir().unwrap();
        let toml = manifest(
            "hello",
            "",
            "[provides.wasm]\nclient = [\"hud\"]\nserver = [\"logic\", \"gen\"]\n",
        );
        write_zip(
            dir.path(),
            "hello",
            &[
                (MANIFEST, toml.as_bytes()),
                ("wasm/client/hud.wasm", b"c"),
                ("wasm/server/logic.wasm", b"l"),
                ("wasm/server/gen.wasm", b"g"),
            ],
        );
        let opts = PrepareOpts {
            side: Side::Server,
            ..opts(dir.path())
        };
        let report = prepare(&opts, |_| {}).unwrap();
        let names: Vec<&str> = report.mods[0].wasm.iter().map(|m| m.name.as_str()).collect();
        assert_eq!(names, ["logic", "gen"]);
        let plugins = dir.path().join("plugins");
        assert!(plugins.join("hello.logic.wasm").is_file());
        assert!(plugins.join("hello.gen.wasm").is_file());
        assert!(!plugins.join("hello.hud.wasm").exists());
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
