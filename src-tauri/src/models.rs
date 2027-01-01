use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use flate2::read::GzDecoder;
use futures_util::StreamExt;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};

use crate::tinyasr_adapter;

const MODELS_INDEX_URL: &str =
    "https://huggingface.co/TelegramMessenger/TinyASR/resolve/main/models.json";

const HELPER_VAD: &str = "silero-vad";
const HELPER_LID: &str = "tinylid";
const HELPER_PARA: &str = "tinypar";
const HELPERS: [&str; 3] = [HELPER_VAD, HELPER_LID, HELPER_PARA];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemoteModelEntry {
    pub languages: Vec<String>,
    pub model: String,
    pub version: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledModel {
    pub id: String,
    pub filename: String,
    pub url: String,
    pub version: u32,
    pub languages: Vec<String>,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct LocalManifest {
    models: HashMap<String, InstalledModel>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ModelPackInfo {
    pub id: String,
    pub filename: String,
    pub url: String,
    pub version: u32,
    pub languages: Vec<String>,
    pub installed: bool,
    pub update_available: bool,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct DownloadProgressEvent {
    pub pack_id: String,
    pub file: String,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub phase: String,
    pub error: Option<String>,
}

#[derive(Debug, Clone)]
pub struct HelperPaths {
    pub vad: PathBuf,
    pub lid: PathBuf,
    pub para: Option<PathBuf>,
}

pub fn models_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let mut path = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Failed to resolve app data dir: {e}"))?;
    path.push("models");
    fs::create_dir_all(&path).map_err(|e| format!("Failed to create models dir: {e}"))?;
    Ok(path)
}

fn manifest_path(dir: &Path) -> PathBuf {
    dir.join("manifest.json")
}

fn index_cache_path(dir: &Path) -> PathBuf {
    dir.join("models.json")
}

fn load_manifest(dir: &Path) -> LocalManifest {
    fs::read_to_string(manifest_path(dir))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_manifest(dir: &Path, manifest: &LocalManifest) -> Result<(), String> {
    let json = serde_json::to_string_pretty(manifest)
        .map_err(|e| format!("Failed to serialize model manifest: {e}"))?;
    fs::write(manifest_path(dir), json)
        .map_err(|e| format!("Failed to write model manifest: {e}"))?;
    Ok(())
}

pub fn normalize_code(code: &str) -> String {
    code.trim().to_ascii_lowercase().replace('_', "-")
}

pub fn base_lang(code: &str) -> String {
    let n = normalize_code(code);
    n.split('-').next().unwrap_or(&n).to_string()
}

fn unpacked_filename(url: &str) -> String {
    let last = url.rsplit('/').next().unwrap_or("model.bin");
    last.strip_suffix(".gz").unwrap_or(last).to_string()
}

fn pack_id_from_url(url: &str) -> String {
    let name = unpacked_filename(url);
    name.split('.').next().unwrap_or(&name).to_string()
}

fn is_helper_entry(entry: &RemoteModelEntry) -> bool {
    entry.languages.len() == 1 && HELPERS.contains(&entry.languages[0].as_str())
}

/// Applies the `tinyasr` version compatibility rule per language code:
/// keep only entries with `version <= lib_version`, preferring the highest `version`
/// (and first entry on ties).
pub fn resolve_compatible_entries(
    entries: &[RemoteModelEntry],
    lib_version: u32,
) -> HashMap<String, RemoteModelEntry> {
    let mut best: HashMap<String, RemoteModelEntry> = HashMap::new();
    for entry in entries {
        if entry.version > lib_version {
            continue;
        }
        for code in &entry.languages {
            let key = normalize_code(code);
            let replace = match best.get(&key) {
                None => true,
                Some(existing) => entry.version > existing.version,
            };
            if replace {
                best.insert(key, entry.clone());
            }
        }
    }
    best
}

pub async fn fetch_index(
    dir: &Path,
    client: &Client,
    force_refresh: bool,
) -> Result<Vec<RemoteModelEntry>, String> {
    let cache = index_cache_path(dir);
    if !force_refresh && cache.exists() {
        if let Ok(raw) = fs::read_to_string(&cache) {
            if let Ok(entries) = serde_json::from_str::<Vec<RemoteModelEntry>>(&raw) {
                return Ok(entries);
            }
        }
    }

    match client.get(MODELS_INDEX_URL).send().await {
        Ok(resp) if resp.status().is_success() => {
            let text = resp
                .text()
                .await
                .map_err(|e| format!("Failed to read models index: {e}"))?;
            let entries: Vec<RemoteModelEntry> = serde_json::from_str(&text)
                .map_err(|e| format!("Failed to parse models.json: {e}"))?;
            let _ = fs::write(&cache, text);
            Ok(entries)
        }
        Ok(resp) => {
            if let Ok(raw) = fs::read_to_string(&cache) {
                if let Ok(entries) = serde_json::from_str::<Vec<RemoteModelEntry>>(&raw) {
                    return Ok(entries);
                }
            }
            Err(format!("Failed to fetch models.json: HTTP {}", resp.status()))
        }
        Err(err) => {
            if let Ok(raw) = fs::read_to_string(&cache) {
                if let Ok(entries) = serde_json::from_str::<Vec<RemoteModelEntry>>(&raw) {
                    return Ok(entries);
                }
            }
            Err(format!("Failed to fetch models.json: {err}"))
        }
    }
}

pub async fn list_packs(
    app: &AppHandle,
    client: &Client,
    force_refresh: bool,
) -> Result<Vec<ModelPackInfo>, String> {
    let dir = models_dir(app)?;
    let lib_version = tinyasr_adapter::supported_version();
    let entries = fetch_index(&dir, client, force_refresh).await?;
    let resolved = resolve_compatible_entries(&entries, lib_version);
    let manifest = load_manifest(&dir);

    let mut seen = HashSet::new();
    let mut packs = Vec::new();

    for entry in &entries {
        if entry.version > lib_version || is_helper_entry(entry) {
            continue;
        }
        let id = pack_id_from_url(&entry.model);
        if !seen.insert(id.clone()) {
            continue;
        }
        let winning_langs: Vec<String> = entry
            .languages
            .iter()
            .filter(|code| {
                resolved
                    .get(&normalize_code(code))
                    .is_some_and(|e| e.model == entry.model)
            })
            .cloned()
            .collect();
        if winning_langs.is_empty() {
            continue;
        }

        let filename = unpacked_filename(&entry.model);
        let installed_entry = manifest.models.get(&id);
        let installed = installed_entry
            .is_some_and(|m| dir.join(&m.filename).exists() && m.version <= lib_version);
        let update_available =
            installed_entry.is_some_and(|m| installed && m.url != entry.model);
        let size_bytes = installed_entry.map(|m| m.size_bytes).unwrap_or(0);

        packs.push(ModelPackInfo {
            id,
            filename,
            url: entry.model.clone(),
            version: entry.version,
            languages: winning_langs,
            installed,
            update_available,
            size_bytes,
        });
    }

    Ok(packs)
}

async fn download_and_extract(
    app: &AppHandle,
    client: &Client,
    dir: &Path,
    pack_id: &str,
    entry: &RemoteModelEntry,
) -> Result<InstalledModel, String> {
    let filename = unpacked_filename(&entry.model);
    let gz_tmp = dir.join(format!("{filename}.gz.tmp"));
    let out_tmp = dir.join(format!("{filename}.tmp"));
    let out_final = dir.join(&filename);

    let emit = |downloaded: u64, total: u64, phase: &str, error: Option<String>| {
        let _ = app.emit(
            "model-download-progress",
            DownloadProgressEvent {
                pack_id: pack_id.to_string(),
                file: filename.clone(),
                downloaded_bytes: downloaded,
                total_bytes: total,
                phase: phase.to_string(),
                error,
            },
        );
    };

    emit(0, 0, "downloading", None);

    let resp = client.get(&entry.model).send().await.map_err(|e| {
        let msg = format!("Download failed for {filename}: {e}");
        emit(0, 0, "error", Some(msg.clone()));
        msg
    })?;
    if !resp.status().is_success() {
        let msg = format!("Download failed for {filename}: HTTP {}", resp.status());
        emit(0, 0, "error", Some(msg.clone()));
        return Err(msg);
    }

    let total = resp.content_length().unwrap_or(0);
    let mut downloaded = 0u64;
    let mut file = File::create(&gz_tmp).map_err(|e| {
        let msg = format!("Failed to create temp file: {e}");
        emit(0, total, "error", Some(msg.clone()));
        msg
    })?;

    let mut stream = resp.bytes_stream();
    let mut last_emit = 0u64;
    while let Some(chunk) = stream.next().await {
        let bytes = chunk.map_err(|e| {
            let _ = fs::remove_file(&gz_tmp);
            let msg = format!("Network stream error: {e}");
            emit(downloaded, total, "error", Some(msg.clone()));
            msg
        })?;
        file.write_all(&bytes).map_err(|e| {
            let _ = fs::remove_file(&gz_tmp);
            let msg = format!("Disk write error: {e}");
            emit(downloaded, total, "error", Some(msg.clone()));
            msg
        })?;
        downloaded += bytes.len() as u64;
        if downloaded - last_emit >= 128 * 1024 || (total > 0 && downloaded >= total) {
            last_emit = downloaded;
            emit(downloaded, total, "downloading", None);
        }
    }
    file.flush()
        .map_err(|e| format!("Failed to flush temp download: {e}"))?;
    drop(file);

    emit(downloaded, total, "extracting", None);

    let gz_tmp_clone = gz_tmp.clone();
    let out_tmp_clone = out_tmp.clone();
    let size_bytes = tokio::task::spawn_blocking(move || -> Result<u64, String> {
        let gz_file = File::open(&gz_tmp_clone)
            .map_err(|e| format!("Failed to open downloaded archive: {e}"))?;
        let mut decoder = GzDecoder::new(gz_file);
        let mut out_file = File::create(&out_tmp_clone)
            .map_err(|e| format!("Failed to create unpacked model file: {e}"))?;
        let written = io::copy(&mut decoder, &mut out_file)
            .map_err(|e| format!("Failed to decompress model archive: {e}"))?;
        out_file
            .flush()
            .map_err(|e| format!("Failed to flush unpacked model file: {e}"))?;
        Ok(written)
    })
    .await
    .map_err(|e| format!("Decompression task panicked: {e}"))??;

    let _ = fs::remove_file(&gz_tmp);
    fs::rename(&out_tmp, &out_final).map_err(|e| {
        let _ = fs::remove_file(&out_tmp);
        format!("Failed to finalize model file: {e}")
    })?;

    Ok(InstalledModel {
        id: pack_id.to_string(),
        filename,
        url: entry.model.clone(),
        version: entry.version,
        languages: entry.languages.clone(),
        size_bytes,
    })
}

async fn ensure_helper(
    app: &AppHandle,
    client: &Client,
    dir: &Path,
    resolved: &HashMap<String, RemoteModelEntry>,
    manifest: &mut LocalManifest,
    helper_code: &str,
    required: bool,
) -> Result<Option<PathBuf>, String> {
    let Some(entry) = resolved.get(helper_code) else {
        return if required {
            Err(format!("Helper model '{helper_code}' not found in models.json"))
        } else {
            Ok(None)
        };
    };
    let id = pack_id_from_url(&entry.model);
    let lib_version = tinyasr_adapter::supported_version();
    let up_to_date = manifest.models.get(&id).is_some_and(|m| {
        m.url == entry.model && m.version <= lib_version && dir.join(&m.filename).exists()
    });
    if up_to_date {
        let path = dir.join(&manifest.models[&id].filename);
        return Ok(Some(path));
    }

    match download_and_extract(app, client, dir, &id, entry).await {
        Ok(installed) => {
            let path = dir.join(&installed.filename);
            manifest.models.insert(id, installed);
            save_manifest(dir, manifest)?;
            Ok(Some(path))
        }
        Err(err) => {
            if required {
                Err(err)
            } else {
                eprintln!("[VoxL] Optional helper '{helper_code}' failed to download: {err}");
                Ok(None)
            }
        }
    }
}

pub async fn download_pack(
    app: &AppHandle,
    client: &Client,
    pack_id: &str,
) -> Result<ModelPackInfo, String> {
    let dir = models_dir(app)?;
    let lib_version = tinyasr_adapter::supported_version();
    let entries = fetch_index(&dir, client, false).await?;
    let resolved = resolve_compatible_entries(&entries, lib_version);

    let entry = entries
        .iter()
        .find(|e| {
            e.version <= lib_version && !is_helper_entry(e) && pack_id_from_url(&e.model) == pack_id
        })
        .ok_or_else(|| format!("Model pack '{pack_id}' not found or incompatible"))?
        .clone();

    let mut manifest = load_manifest(&dir);

    ensure_helper(app, client, &dir, &resolved, &mut manifest, HELPER_VAD, true).await?;
    ensure_helper(app, client, &dir, &resolved, &mut manifest, HELPER_LID, true).await?;
    ensure_helper(app, client, &dir, &resolved, &mut manifest, HELPER_PARA, false).await?;

    let installed = download_and_extract(app, client, &dir, pack_id, &entry).await?;
    let info = ModelPackInfo {
        id: installed.id.clone(),
        filename: installed.filename.clone(),
        url: installed.url.clone(),
        version: installed.version,
        languages: installed.languages.clone(),
        installed: true,
        update_available: false,
        size_bytes: installed.size_bytes,
    };

    manifest.models.insert(installed.id.clone(), installed);
    save_manifest(&dir, &manifest)?;

    let _ = app.emit(
        "model-download-progress",
        DownloadProgressEvent {
            pack_id: info.id.clone(),
            file: info.filename.clone(),
            downloaded_bytes: info.size_bytes,
            total_bytes: info.size_bytes,
            phase: "done".into(),
            error: None,
        },
    );

    Ok(info)
}

pub fn delete_pack(app: &AppHandle, pack_id: &str) -> Result<(), String> {
    let dir = models_dir(app)?;
    let mut manifest = load_manifest(&dir);
    if let Some(entry) = manifest.models.remove(pack_id) {
        let path = dir.join(entry.filename);
        if path.exists() {
            fs::remove_file(&path)
                .map_err(|e| format!("Failed to delete model file: {e}"))?;
        }
        save_manifest(&dir, &manifest)?;
    }
    Ok(())
}

pub fn helper_paths(app: &AppHandle) -> Result<HelperPaths, String> {
    let dir = models_dir(app)?;
    let manifest = load_manifest(&dir);
    let lib_version = tinyasr_adapter::supported_version();

    let find_file = |needle: &str| -> Option<PathBuf> {
        manifest.models.values().find_map(|m| {
            let matches = m.languages.iter().any(|l| l == needle) || m.filename.contains(needle);
            let path = dir.join(&m.filename);
            if matches && m.version <= lib_version && path.exists() {
                Some(path)
            } else {
                None
            }
        })
    };

    let vad = find_file("silero-vad")
        .or_else(|| find_file("silero_vad"))
        .ok_or_else(|| "Silero VAD model is not downloaded yet".to_string())?;
    let lid = find_file("tinylid")
        .ok_or_else(|| "tinylid model is not downloaded yet".to_string())?;
    let para = find_file("tinypar");

    Ok(HelperPaths { vad, lid, para })
}

pub fn installed_speech_packs(app: &AppHandle) -> Result<Vec<(InstalledModel, PathBuf)>, String> {
    let dir = models_dir(app)?;
    let manifest = load_manifest(&dir);
    let lib_version = tinyasr_adapter::supported_version();

    let mut out = Vec::new();
    for model in manifest.models.into_values() {
        let is_helper =
            model.languages.len() == 1 && HELPERS.contains(&model.languages[0].as_str());
        if is_helper || model.version > lib_version {
            continue;
        }
        let path = dir.join(&model.filename);
        if path.exists() {
            out.push((model, path));
        }
    }
    Ok(out)
}

pub fn resolve_installed_pack_for_lang(
    app: &AppHandle,
    lang: &str,
) -> Result<(InstalledModel, PathBuf), String> {
    let packs = installed_speech_packs(app)?;
    if packs.is_empty() {
        return Err(
            "No local speech model downloaded. Open VoxL Settings and download a language pack."
                .to_string(),
        );
    }

    let wanted = normalize_code(lang);
    let wanted_base = base_lang(lang);

    packs
        .iter()
        .find(|(m, _)| m.languages.iter().any(|c| normalize_code(c) == wanted))
        .or_else(|| {
            packs
                .iter()
                .find(|(m, _)| m.languages.iter().any(|c| base_lang(c) == wanted_base))
        })
        .cloned()
        .ok_or_else(|| {
            format!(
                "No downloaded local model covers language '{lang}'. Open VoxL Settings to download it."
            )
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_highest_compatible_version_per_code() {
        let entries = vec![
            RemoteModelEntry {
                languages: vec!["en".into(), "ru".into(), "uk".into()],
                model: "https://example.com/en-ru-uk.tzf.gz".into(),
                version: 10,
            },
            RemoteModelEntry {
                languages: vec!["uk".into()],
                model: "https://example.com/uk-v11.tzf.gz".into(),
                version: 11,
            },
            RemoteModelEntry {
                languages: vec!["uk".into()],
                model: "https://example.com/uk-v99.tzf.gz".into(),
                version: 99,
            },
        ];

        let r10 = resolve_compatible_entries(&entries, 10);
        assert_eq!(r10["uk"].model, "https://example.com/en-ru-uk.tzf.gz");

        let r11 = resolve_compatible_entries(&entries, 11);
        assert_eq!(r11["en"].model, "https://example.com/en-ru-uk.tzf.gz");
        assert_eq!(r11["uk"].model, "https://example.com/uk-v11.tzf.gz");
    }
}
