use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use reqwest::{Client, multipart};
use tauri::AppHandle;

use crate::audio::encode_wav_16k_mono_i16;
use crate::config::{AppConfig, ENGINE_GROQ};
use crate::models;
use crate::tinyasr_adapter::{LangDetector, LocalModels};

const GROQ_TRANSCRIPTIONS_URL: &str = "https://api.groq.com/openai/v1/audio/transcriptions";
const MIN_AUTO_CONFIDENCE: f32 = 0.4;

#[derive(Default)]
struct LocalCache {
    pack_path: Option<PathBuf>,
    threads: usize,
    models: Option<Arc<LocalModels>>,
    lid: Option<Arc<LangDetector>>,
    last_detected_lang: Option<String>,
}

pub struct TranscriptionService {
    http_client: Client,
    local_cache: Mutex<LocalCache>,
}

impl TranscriptionService {
    pub fn new() -> Self {
        Self {
            http_client: Client::new(),
            local_cache: Mutex::new(LocalCache::default()),
        }
    }

    pub fn http_client(&self) -> &Client {
        &self.http_client
    }

    pub fn unload_local(&self) {
        if let Ok(mut cache) = self.local_cache.lock() {
            cache.pack_path = None;
            cache.models = None;
            cache.lid = None;
        }
    }

    pub async fn transcribe(
        &self,
        app: &AppHandle,
        config: &AppConfig,
        samples: Vec<f32>,
    ) -> Result<String, String> {
        if samples.len() < 1600 {
            return Ok(String::new());
        }

        if config.engine == ENGINE_GROQ {
            self.transcribe_groq(config, &samples).await
        } else {
            self.transcribe_local(app, config, samples).await
        }
    }

    async fn transcribe_groq(
        &self,
        config: &AppConfig,
        samples: &[f32],
    ) -> Result<String, String> {
        if config.api_key.trim().is_empty() {
            return Err("Groq API key is missing. Open VoxL Settings to add it.".into());
        }

        let wav_bytes = encode_wav_16k_mono_i16(samples);
        let mut form = multipart::Form::new()
            .text("model", config.groq_model.clone())
            .part(
                "file",
                multipart::Part::bytes(wav_bytes)
                    .file_name("audio.wav")
                    .mime_str("audio/wav")
                    .map_err(|e| format!("Failed to construct audio part: {e}"))?,
            );

        if config.language != "auto" {
            form = form.text("language", config.language.clone());
        }

        let resp = self
            .http_client
            .post(GROQ_TRANSCRIPTIONS_URL)
            .header("Authorization", format!("Bearer {}", config.api_key.trim()))
            .multipart(form)
            .send()
            .await
            .map_err(|e| format!("Groq request failed: {e}"))?;

        let status = resp.status();
        let body = resp
            .text()
            .await
            .map_err(|e| format!("Failed to read Groq response: {e}"))?;

        if !status.is_success() {
            let detail = serde_json::from_str::<serde_json::Value>(&body)
                .ok()
                .and_then(|v| v["error"]["message"].as_str().map(str::to_string))
                .unwrap_or_else(|| body.chars().take(160).collect());
            return Err(format!("Groq API error ({status}): {detail}"));
        }

        let json: serde_json::Value = serde_json::from_str(&body)
            .map_err(|e| format!("Invalid Groq JSON response: {e}"))?;
        Ok(json["text"].as_str().unwrap_or("").trim().to_string())
    }

    async fn transcribe_local(
        &self,
        app: &AppHandle,
        config: &AppConfig,
        samples: Vec<f32>,
    ) -> Result<String, String> {
        let threads = resolve_threads(config.local_threads);
        let helpers = models::helper_paths(app)?;
        let installed_packs = models::installed_speech_packs(app)?;
        if installed_packs.is_empty() {
            return Err(
                "No local speech model downloaded. Open VoxL Settings and download a language pack."
                    .into(),
            );
        }

        let mut installed_langs: Vec<String> = Vec::new();
        let mut seen = HashSet::new();
        for (pack, _) in &installed_packs {
            for code in &pack.languages {
                let norm = models::normalize_code(code);
                if seen.insert(norm) {
                    installed_langs.push(code.clone());
                }
            }
        }

        let wanted_lang = config.language.clone();
        let auto_candidates = config.auto_lang_candidates.clone();

        let candidates: Vec<String> = if wanted_lang == "auto" {
            let filtered: Vec<String> = if auto_candidates.is_empty() {
                installed_langs.clone()
            } else {
                let allowed: HashSet<String> = auto_candidates
                    .iter()
                    .map(|c| models::base_lang(c))
                    .collect();
                installed_langs
                    .iter()
                    .filter(|c| allowed.contains(&models::base_lang(c)))
                    .cloned()
                    .collect()
            };
            if filtered.is_empty() {
                installed_langs.clone()
            } else {
                filtered
            }
        } else {
            vec![wanted_lang.clone()]
        };

        let lid_opt = if wanted_lang == "auto" && candidates.len() > 1 {
            let cached_lid = self
                .local_cache
                .lock()
                .ok()
                .and_then(|c| if c.threads == threads { c.lid.clone() } else { None });
            if let Some(lid) = cached_lid {
                Some(lid)
            } else {
                let lid_path = helpers.lid.clone();
                let vad_path = helpers.vad.clone();
                let loaded = tokio::task::spawn_blocking(move || {
                    LangDetector::load(&lid_path, &vad_path, threads)
                })
                .await
                .map_err(|e| format!("LID loader task panicked: {e}"))??;
                let arc = Arc::new(loaded);
                if let Ok(mut cache) = self.local_cache.lock() {
                    cache.lid = Some(Arc::clone(&arc));
                    cache.threads = threads;
                }
                Some(arc)
            }
        } else {
            None
        };

        let last_lang = self
            .local_cache
            .lock()
            .ok()
            .and_then(|c| c.last_detected_lang.clone());

        let (selected_lang, confident) = if let Some(lid) = lid_opt {
            let samples_ref = Arc::new(samples);
            let samples_for_lid = Arc::clone(&samples_ref);
            let cands_for_lid = candidates.clone();
            let detected = tokio::task::spawn_blocking(move || {
                let refs: Vec<&str> = cands_for_lid.iter().map(String::as_str).collect();
                lid.detect(&samples_for_lid, &refs)
            })
            .await
            .map_err(|e| format!("LID task panicked: {e}"))?;

            let fallback = last_lang
                .filter(|l| candidates.iter().any(|c| models::base_lang(c) == models::base_lang(l)))
                .unwrap_or_else(|| candidates[0].clone());

            let (lang, is_confident) = match detected {
                Some((lang, prob)) if prob >= MIN_AUTO_CONFIDENCE => (lang, prob >= 0.6),
                _ => (fallback, false),
            };

            let samples_owned = Arc::try_unwrap(samples_ref).unwrap_or_else(|a| (*a).clone());
            return self
                .run_local_with_lang(app, helpers, threads, lang, is_confident, samples_owned)
                .await;
        } else {
            (candidates[0].clone(), wanted_lang != "auto")
        };

        self.run_local_with_lang(app, helpers, threads, selected_lang, confident, samples)
            .await
    }

    async fn run_local_with_lang(
        &self,
        app: &AppHandle,
        helpers: models::HelperPaths,
        threads: usize,
        lang: String,
        save_as_last: bool,
        samples: Vec<f32>,
    ) -> Result<String, String> {
        let (_, pack_path) = models::resolve_installed_pack_for_lang(app, &lang)?;

        let cached_models = self.local_cache.lock().ok().and_then(|c| {
            if c.pack_path.as_ref() == Some(&pack_path) && c.threads == threads {
                c.models.clone()
            } else {
                None
            }
        });

        let model_arc = if let Some(m) = cached_models {
            m
        } else {
            let asr_path = pack_path.clone();
            let vad_path = helpers.vad.clone();
            let para_path = helpers.para.clone();
            let loaded = tokio::task::spawn_blocking(move || {
                LocalModels::load(&asr_path, &vad_path, para_path.as_deref(), threads)
            })
            .await
            .map_err(|e| format!("Model loader task panicked: {e}"))??;
            let arc = Arc::new(loaded);
            if let Ok(mut cache) = self.local_cache.lock() {
                cache.pack_path = Some(pack_path);
                cache.threads = threads;
                cache.models = Some(Arc::clone(&arc));
            }
            arc
        };

        let model_langs = model_arc.langs();
        let wanted_norm = models::normalize_code(&lang);
        let wanted_base = models::base_lang(&lang);
        let effective_lang = model_langs
            .iter()
            .find(|c| models::normalize_code(c) == wanted_norm)
            .or_else(|| model_langs.iter().find(|c| models::base_lang(c) == wanted_base))
            .cloned()
            .unwrap_or(lang);

        let lang_for_tx = effective_lang.clone();
        let text = tokio::task::spawn_blocking(move || model_arc.transcribe(&lang_for_tx, &samples))
            .await
            .map_err(|e| format!("Transcription task panicked: {e}"))??;

        if save_as_last {
            if let Ok(mut cache) = self.local_cache.lock() {
                cache.last_detected_lang = Some(effective_lang);
            }
        }

        Ok(text)
    }
}

fn resolve_threads(configured: usize) -> usize {
    if configured > 0 {
        return configured.min(16);
    }
    std::thread::available_parallelism()
        .map(|n| n.get().clamp(1, 4))
        .unwrap_or(2)
}
