//! Isolated adapter around the `tinyasr` crate.
//!
//! This is the ONLY module in `voxl` that imports `tinyasr`.
//! When upgrading `tinyasr` in `src-tauri/Cargo.toml`, any API adjustments
//! are confined strictly to this file.

use std::path::Path;

use tinyasr::{DEFAULT_BEAM, Models, SAMPLE_RATE, Transcription, Word, lid};

pub const TARGET_SAMPLE_RATE: u32 = SAMPLE_RATE;

pub fn supported_version() -> u32 {
    tinyasr::version()
}

pub fn resample(input: &[f32], from_rate: u32, to_rate: u32) -> Vec<f32> {
    if from_rate == to_rate || input.is_empty() {
        return input.to_vec();
    }
    lid::resample(input, from_rate, to_rate)
}

pub struct LocalModels {
    inner: Models,
}

impl LocalModels {
    pub fn load(
        asr_path: &Path,
        vad_path: &Path,
        para_path: Option<&Path>,
        threads: usize,
    ) -> Result<Self, String> {
        let mut models = Models::load_file(asr_path, vad_path)
            .map_err(|e| format!("Failed to load tinyasr model: {e}"))?;
        if let Some(p) = para_path {
            if p.exists() {
                models
                    .set_para_file(Some(p))
                    .map_err(|e| format!("Failed to load tinypar model: {e}"))?;
            }
        }
        models.set_threads(threads.max(1));
        Ok(Self { inner: models })
    }

    pub fn langs(&self) -> Vec<String> {
        self.inner.langs().into_iter().map(str::to_string).collect()
    }

    pub fn transcribe(&self, lang: &str, samples: &[f32]) -> Result<String, String> {
        let mut tx = Transcription::new(&self.inner, lang, DEFAULT_BEAM)?;
        tx.push(samples);
        tx.finish();

        let mut words = Vec::new();
        for chunk in tx {
            words.extend(chunk);
        }
        Ok(format_words(&words))
    }
}

pub struct LangDetector {
    inner: lid::Model,
}

impl LangDetector {
    pub fn load(lid_path: &Path, vad_path: &Path, threads: usize) -> Result<Self, String> {
        let mut model = lid::Model::from_file(lid_path)
            .map_err(|e| format!("Failed to load tinylid model: {e}"))?;
        let vad_bytes =
            std::fs::read(vad_path).map_err(|e| format!("Failed to read silero VAD file: {e}"))?;
        model
            .set_vad(&vad_bytes)
            .map_err(|e| format!("Failed to attach VAD to tinylid: {e}"))?;
        model.set_threads(threads.max(1));
        Ok(Self { inner: model })
    }

    pub fn detect(&self, samples: &[f32], candidates: &[&str]) -> Option<(String, f32)> {
        self.inner.detect(samples, candidates)
    }
}

fn format_words(words: &[Word]) -> String {
    let mut out = String::new();
    for word in words {
        if word.text.is_empty() {
            continue;
        }
        if !out.is_empty() && !word.join {
            out.push(' ');
        }
        out.push_str(&word.text);
    }
    out.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joins_words_respecting_join_flag() {
        let words = vec![
            Word {
                text: "Привіт".into(),
                start: 0.0,
                end: 0.4,
                join: false,
            },
            Word {
                text: ",".into(),
                start: 0.4,
                end: 0.45,
                join: true,
            },
            Word {
                text: "світе!".into(),
                start: 0.5,
                end: 0.9,
                join: false,
            },
        ];
        assert_eq!(format_words(&words), "Привіт, світе!");
    }
}
