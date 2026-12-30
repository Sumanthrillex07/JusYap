//! TinyASR local speech-to-text module (direct pure-Rust integration).
//!
//! - Zero external runtime / zero Python ML dependencies.
//! - Zero temp audio files on disk.
//! - Real-time streaming partials + full-context second-pass refinement.
//! - Apache-2.0 (`dkaraush/tinyasr`), Silero VAD MIT, YODAS v3 CC BY 3.0.

pub mod catalog;
pub mod engine;
pub mod manager;

use crate::storage::DictionaryEntry;

fn is_word_char(c: char) -> bool {
    // Include Indic combining marks (Devanagari, Bengali, Gurmukhi, Gujarati, Oriya,
    // Tamil, Telugu, Kannada, Malayalam) because `char::is_alphanumeric()` returns false
    // for vowel signs/virama (`ा`, `ि`, `ी`, `्`, etc.), which would otherwise create
    // false word boundaries inside Hindi/Telugu words.
    c.is_alphanumeric()
        || c == '_'
        || matches!(c, '\u{0900}'..='\u{0D7F}')
}

fn is_single_word_case_only(variation: &str, preferred: &str) -> bool {
    let v = variation.trim();
    let p = preferred.trim();
    if v.contains(' ') || v.contains('-') || p.contains(' ') || p.contains('-') {
        return false;
    }
    v.to_lowercase() == p.to_lowercase()
}

/// Boundary-safe, longest-phrase-first Personal Dictionary pass in pure Rust so
/// TinyASR respects dictionary replacements even when AI enhancement is disabled.
pub fn apply_dictionary_rust(
    text: &str,
    entries: &[DictionaryEntry],
    writing_mode: &str,
) -> String {
    if text.is_empty() || entries.is_empty() {
        return text.to_string();
    }
    let is_dev = writing_mode == "developer";
    // Build (normalized_tokens, preferred_term) rules sorted longest-first.
    let mut rules: Vec<(Vec<String>, String)> = Vec::new();
    for entry in entries {
        if !entry.enabled {
            continue;
        }
        let preferred = entry.preferred_term.trim();
        if preferred.is_empty() {
            continue;
        }
        let mut candidates: Vec<&str> = entry.spoken_variations.iter().map(String::as_str).collect();
        candidates.push(preferred);
        for raw_var in candidates {
            let var = raw_var.trim();
            if var.is_empty() {
                continue;
            }
            if is_dev && is_single_word_case_only(var, preferred) {
                continue;
            }
            let tokens: Vec<String> = var
                .split(|c: char| c.is_whitespace() || c == '-')
                .filter(|s| !s.is_empty())
                .map(|s| s.to_lowercase())
                .collect();
            if !tokens.is_empty() && !rules.iter().any(|(t, _)| t == &tokens) {
                rules.push((tokens, preferred.to_string()));
            }
        }
    }
    if rules.is_empty() {
        return text.to_string();
    }
    rules.sort_by(|a, b| {
        b.0.len()
            .cmp(&a.0.len())
            .then_with(|| {
                let la: usize = a.0.iter().map(String::len).sum();
                let lb: usize = b.0.iter().map(String::len).sum();
                lb.cmp(&la)
            })
    });

    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0usize;

    while i < chars.len() {
        let prev_is_word = i > 0 && is_word_char(chars[i - 1]);
        let mut matched: Option<(usize, &str)> = None;
        if !prev_is_word {
            for (tokens, preferred) in &rules {
                let mut pos = i;
                let mut ok = true;
                for (ti, tok) in tokens.iter().enumerate() {
                    if ti > 0 {
                        let sep_start = pos;
                        while pos < chars.len() && (chars[pos].is_whitespace() || chars[pos] == '-') {
                            pos += 1;
                        }
                        if pos == sep_start {
                            ok = false;
                            break;
                        }
                    }
                    let tok_chars: Vec<char> = tok.chars().collect();
                    if pos + tok_chars.len() > chars.len() {
                        ok = false;
                        break;
                    }
                    let slice_lc: String = chars[pos..pos + tok_chars.len()]
                        .iter()
                        .flat_map(|c| c.to_lowercase())
                        .collect();
                    if slice_lc != *tok {
                        ok = false;
                        break;
                    }
                    pos += tok_chars.len();
                }
                if ok {
                    let next_is_word = pos < chars.len() && is_word_char(chars[pos]);
                    if !next_is_word {
                        matched = Some((pos, preferred.as_str()));
                        break;
                    }
                }
            }
        }
        if let Some((end, replacement)) = matched {
            out.push_str(replacement);
            i = end;
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(term: &str, vars: &[&str], enabled: bool) -> DictionaryEntry {
        DictionaryEntry {
            id: 1,
            preferred_term: term.to_string(),
            spoken_variations: vars.iter().map(|s| (*s).to_string()).collect(),
            category: None,
            notes: None,
            enabled,
            created_at_ms: 0,
            updated_at_ms: 0,
        }
    }

    #[test]
    fn dictionary_rust_matches_longest_phrase_and_respects_boundaries() {
        let entries = vec![
            entry("LangGraph", &["lang graph", "lang graph framework"], true),
            entry("PostgreSQL", &["post grass"], true),
            entry("Java", &["java"], true),
            entry("DisabledTerm", &["disabled term"], false),
        ];
        assert_eq!(
            apply_dictionary_rust("We use post grass and lang graph framework.", &entries, "smart"),
            "We use PostgreSQL and LangGraph."
        );
        // Must never corrupt substrings inside unrelated words.
        assert_eq!(
            apply_dictionary_rust("The grass near the post is green.", &entries, "smart"),
            "The grass near the post is green."
        );
        // Developer mode skips single-word case-only replacement.
        assert_eq!(
            apply_dictionary_rust("run java here", &entries, "developer"),
            "run java here"
        );
        // Disabled entries never run.
        assert_eq!(
            apply_dictionary_rust("say disabled term", &entries, "smart"),
            "say disabled term"
        );
        // Indic combining marks (matras/virama) must stay part of the word, never trigger
        // false mid-word boundary matches inside Hindi/Telugu words.
        let indic_entries = vec![entry("का", &["क"], true)];
        assert_eq!(
            apply_dictionary_rust("काम करना", &indic_entries, "smart"),
            "काम करना"
        );
    }
}
