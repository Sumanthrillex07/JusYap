//! Curated catalog, storage paths, and word-joining helpers for TinyASR.
//!
//! All model weights are Apache-2.0 (trained primarily on ESPnet YODAS v3, CC BY 3.0).
//! Silero VAD (`silero_vad.onnx.gz`) is MIT-licensed.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Pinned commit of `https://github.com/dkaraush/tinyasr` (Apache-2.0).
pub const TINYASR_COMMIT: &str = "c2e03f26442ab2e4b9e14c3919a85eede2f86d84";

pub fn raw_model_url(filename_gz: &str) -> String {
    format!(
        "https://raw.githubusercontent.com/dkaraush/tinyasr/{TINYASR_COMMIT}/models/{filename_gz}"
    )
}

#[derive(Debug, Clone, Copy)]
pub struct SharedAssetSpec {
    pub id: &'static str,
    pub gz_filename: &'static str,
    pub local_filename: &'static str,
    pub size_bytes: u64,
    pub license: &'static str,
}

pub const SHARED_VAD: SharedAssetSpec = SharedAssetSpec {
    id: "silero_vad",
    gz_filename: "silero_vad.onnx.gz",
    local_filename: "silero_vad.onnx",
    size_bytes: 1_936_861,
    license: "MIT",
};

pub const SHARED_LID: SharedAssetSpec = SharedAssetSpec {
    id: "tinylid",
    gz_filename: "tinylid.bin.gz",
    local_filename: "tinylid.bin",
    size_bytes: 3_878_012,
    license: "Apache-2.0",
};

#[derive(Debug, Clone, Copy)]
pub struct PackSpec {
    pub pack_id: &'static str,
    pub display_name: &'static str,
    pub description: &'static str,
    pub gz_filename: &'static str,
    pub local_filename: &'static str,
    pub size_bytes: u64,
    pub languages: &'static [&'static str],
    pub recommended: bool,
    pub license: &'static str,
}

/// Curated starter packs matching JusYap's primary audience (English, Hindi, Telugu + siblings).
pub const STARTER_PACKS: &[PackSpec] = &[
    PackSpec {
        pack_id: "en-es-it-pt",
        display_name: "English Pack",
        description: "English, Spanish, Italian & Portuguese (~31 MB + ~6 MB shared VAD/LID). Best starter pack.",
        gz_filename: "en-es-it-pt.tzf.gz",
        local_filename: "en-es-it-pt.tzf",
        size_bytes: 32_201_841,
        languages: &["en", "es", "it", "pt"],
        recommended: true,
        license: "Apache-2.0",
    },
    PackSpec {
        pack_id: "hi-mr-ur",
        display_name: "Hindi Pack",
        description: "Hindi, Marathi & Urdu (~30 MB). High accuracy for native Indic speech.",
        gz_filename: "hi-mr-ur.tzf.gz",
        local_filename: "hi-mr-ur.tzf",
        size_bytes: 31_845_599,
        languages: &["hi", "mr", "ur"],
        recommended: false,
        license: "Apache-2.0",
    },
    PackSpec {
        pack_id: "ta-te-kn-ml",
        display_name: "South Indian Pack",
        description: "Telugu, Tamil, Kannada & Malayalam (~37 MB). On-device Dravidian speech recognition.",
        gz_filename: "ta-te-kn-ml.tzf.gz",
        local_filename: "ta-te-kn-ml.tzf",
        size_bytes: 38_749_394,
        languages: &["ta", "te", "kn", "ml"],
        recommended: false,
        license: "Apache-2.0",
    },
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TinyAsrPackStatus {
    pub pack_id: String,
    pub display_name: String,
    pub description: String,
    pub size_bytes: u64,
    pub disk_bytes: Option<u64>,
    pub languages: Vec<String>,
    pub recommended: bool,
    pub license: String,
    pub installed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TinyAsrStatus {
    pub models_dir: String,
    pub vad_installed: bool,
    pub lid_installed: bool,
    pub active_pack_id: Option<String>,
    pub packs: Vec<TinyAsrPackStatus>,
}

/// Base directory for TinyASR model files (`<models_dir>/tinyasr`).
/// Respects `JUSYAP_MODELS_DIR` identically to Python's `default_models_dir()`.
pub fn tinyasr_models_dir() -> PathBuf {
    if let Ok(override_dir) = std::env::var("JUSYAP_MODELS_DIR") {
        if !override_dir.trim().is_empty() {
            return PathBuf::from(override_dir).join("tinyasr");
        }
    }
    #[cfg(target_os = "windows")]
    {
        if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
            return PathBuf::from(local_app_data)
                .join("JusYap")
                .join("models")
                .join("tinyasr");
        }
    }
    let home = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .unwrap_or_else(|_| ".".to_string());
    PathBuf::from(home)
        .join(".cache")
        .join("jusyap")
        .join("models")
        .join("tinyasr")
}

pub fn find_pack(pack_id: &str) -> Option<&'static PackSpec> {
    STARTER_PACKS.iter().find(|p| p.pack_id == pack_id)
}

/// Find the installed pack that supports `lang` (exact or base-language prefix match).
pub fn find_pack_for_lang<'a>(
    installed_pack_ids: &[String],
    lang: &str,
) -> Option<(&'static PackSpec, String)> {
    let norm = lang.trim().to_ascii_lowercase().replace('_', "-");
    if norm.is_empty() || norm == "auto" {
        return None;
    }
    let base = norm.split('-').next().unwrap_or(&norm);
    for id in installed_pack_ids {
        if let Some(spec) = find_pack(id) {
            for &code in spec.languages {
                if code.eq_ignore_ascii_case(&norm) || code.eq_ignore_ascii_case(base) {
                    return Some((spec, code.to_string()));
                }
            }
        }
    }
    None
}

/// All language codes covered across the currently installed packs (preserving order, deduped).
pub fn installed_languages(installed_pack_ids: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for id in installed_pack_ids {
        if let Some(spec) = find_pack(id) {
            for &lang in spec.languages {
                if !out.iter().any(|existing: &String| existing.eq_ignore_ascii_case(lang)) {
                    out.push(lang.to_string());
                }
            }
        }
    }
    out
}

/// Join TinyASR `Word` slices into natural text respecting `Word::join`.
pub fn join_words(words: &[tinyasr::Word]) -> String {
    let mut out = String::new();
    for w in words {
        let piece = w.text.as_str();
        if piece.is_empty() {
            continue;
        }
        if !out.is_empty() && !w.join && !out.ends_with('\n') {
            out.push(' ');
        }
        out.push_str(piece);
    }
    out.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_language_to_matching_installed_pack() {
        let installed = vec!["en-es-it-pt".to_string(), "hi-mr-ur".to_string()];
        let (p_en, code_en) = find_pack_for_lang(&installed, "en").expect("en pack");
        assert_eq!(p_en.pack_id, "en-es-it-pt");
        assert_eq!(code_en, "en");

        let (p_hi, code_hi) = find_pack_for_lang(&installed, "hi").expect("hi pack");
        assert_eq!(p_hi.pack_id, "hi-mr-ur");
        assert_eq!(code_hi, "hi");

        assert!(find_pack_for_lang(&installed, "te").is_none());
        assert!(find_pack_for_lang(&installed, "auto").is_none());
    }

    #[test]
    fn joins_tinyasr_words_respecting_join_flag() {
        let words = vec![
            tinyasr::Word { text: "Hello".to_string(), start: 0.0, end: 0.3, join: false },
            tinyasr::Word { text: ",".to_string(), start: 0.3, end: 0.35, join: true },
            tinyasr::Word { text: "world".to_string(), start: 0.4, end: 0.7, join: false },
            tinyasr::Word { text: "!".to_string(), start: 0.7, end: 0.75, join: true },
        ];
        assert_eq!(join_words(&words), "Hello, world!");
    }
}
