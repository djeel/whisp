//! Dictation modes (presets + user customs) for whisp.
//!
//! A [`Mode`] selects the STT engine, the LLM refiner, the language and an
//! extra vocabulary. Six builtins mirror Superwhisper behaviour; user modes
//! persist as JSON in `~/.config/whisp/modes.json` (builtins are never
//! written, customs override by id).

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SttKind {
    Local,
    CloudFishAudio,
    CloudCohere,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LlmKind {
    /// No refinement: raw transcript is final (lowest latency).
    None,
    /// Local Ollama (`whisp-nanbeige`, Nanbeige 4.2-3B).
    OllamaLocal,
    /// Anthropic API via keyring key.
    CloudAnthropic,
    /// OpenAI-compatible API via keyring key.
    CloudOpenAi,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Mode {
    pub id: String,
    pub label: String,
    pub preset: String,
    pub prompt: String,
    pub stt: SttKind,
    pub llm: LlmKind,
    pub language: String,
    #[serde(default)]
    pub vocabulary: Vec<String>,
    /// Sosies connus (max 16 par terme à l'import).
    #[serde(default)]
    pub sounds_like: Vec<SoundAlike>,
    /// Renfort du biais vocabulaire.
    #[serde(default)]
    pub vocab_boost: VocabBoost,
}

/// Niveau de renfort du vocabulaire (façon Hex : Off/Light/Normal/Strong).
/// Pilote la force du biais : consigne prompt (Light+) et correction
/// post-pass des sosies (Normal+).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum VocabBoost {
    Off,
    Light,
    #[default]
    Normal,
    Strong,
}

/// Paire sosie → terme exact (Hex `sounds-like`) : quand le STT écrit
/// `wrong`, le post-pass restaure `right`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SoundAlike {
    pub wrong: String,
    pub right: String,
}

impl Mode {
    fn builtin(
        id: &str,
        label: &str,
        preset: &str,
        prompt: &str,
        stt: SttKind,
        llm: LlmKind,
        language: &str,
    ) -> Self {
        Self {
            id: id.to_string(),
            label: label.to_string(),
            preset: preset.to_string(),
            prompt: prompt.to_string(),
            stt,
            llm,
            language: language.to_string(),
            vocabulary: Vec::new(),
            sounds_like: Vec::new(),
            vocab_boost: VocabBoost::Normal,
        }
    }
}

/// The four builtin presets.
pub fn builtin_modes() -> Vec<Mode> {
    vec![
        Mode::builtin(
            "message",
            "Message",
            "message",
            "Rewrite the transcript as a short, clear chat message in the SAME language as the transcript (never translate). Fix grammar and punctuation, keep the tone casual, no greeting, no quotes. Reply with the message only.",
            SttKind::CloudFishAudio,
            LlmKind::OllamaLocal,
            "auto",
        ),
        Mode::builtin(
            "mail",
            "Mail",
            "mail",
            "Rewrite the transcript as a professional email body in the SAME language as the transcript (never translate): clear subject-free paragraphs, polite tone, correct grammar. Reply with the email body only.",
            SttKind::Local,
            LlmKind::OllamaLocal,
            "auto",
        ),
        Mode::builtin(
            "voice",
            "Voice",
            "voice",
            "Minimal cleanup only, SAME language as the transcript (never translate): fix obvious transcription mistakes and add punctuation. Keep the speaker's exact words and style otherwise. Reply with the text only.",
            SttKind::Local,
            LlmKind::None,
            "auto",
        ),
        Mode::builtin(
            "agent",
            "Agent",
            "agent",
            "Speech to agent: keep the raw request verbatim, only add punctuation. The launcher attaches folder/screenshot context itself; keep the request untouched. Reply with the request only.",
            SttKind::Local,
            LlmKind::None,
            "auto",
        ),
    ]
}

// ---------------------------------------------------------------------------
// Store: builtins merged with ~/.config/whisp/modes.json customs
// ---------------------------------------------------------------------------

fn customs_path() -> std::path::PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| std::path::PathBuf::from("."))
        .join("whisp")
        .join("modes.json")
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct CustomsFile {
    #[serde(default)]
    modes: Vec<Mode>,
}

fn load_customs() -> Vec<Mode> {
    std::fs::read_to_string(customs_path())
        .ok()
        .and_then(|s| serde_json::from_str::<CustomsFile>(&s).ok())
        .map(|f| f.modes)
        .unwrap_or_default()
}

fn save_customs(modes: &[Mode]) -> Result<(), String> {
    let path = customs_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("mkdir modes: {e}"))?;
    }
    let file = CustomsFile {
        modes: modes.to_vec(),
    };
    let json = serde_json::to_string_pretty(&file).map_err(|e| format!("encode modes: {e}"))?;
    std::fs::write(&path, json).map_err(|e| format!("write modes: {e}"))
}

/// All modes: builtins overlaid by customs (custom wins on id clash).
pub fn list_modes() -> Vec<Mode> {
    let mut map: HashMap<String, Mode> = builtin_modes()
        .into_iter()
        .map(|m| (m.id.clone(), m))
        .collect();
    for m in load_customs() {
        map.insert(m.id.clone(), m);
    }
    let mut out: Vec<Mode> = map.into_values().collect();
    out.sort_by(|a, b| a.id.cmp(&b.id));
    out
}

pub fn get_mode(id: &str) -> Option<Mode> {
    list_modes().into_iter().find(|m| m.id == id)
}

/// Create or replace a custom mode. Builtin ids may be shadowed (stored in
/// the customs file, builtins themselves are untouched).
pub fn upsert_custom_mode(mode: Mode) -> Result<Mode, String> {
    validate_mode(&mode)?;
    let mut customs = load_customs();
    if let Some(slot) = customs.iter_mut().find(|m| m.id == mode.id) {
        *slot = mode.clone();
    } else {
        customs.push(mode.clone());
    }
    save_customs(&customs)?;
    Ok(mode)
}

/// Delete a custom mode. Deleting a builtin id removes the custom shadow.
pub fn delete_custom_mode(id: &str) -> Result<(), String> {
    let mut customs = load_customs();
    let before = customs.len();
    customs.retain(|m| m.id != id);
    if customs.len() == before {
        return Err(format!("no custom mode '{id}'"));
    }
    save_customs(&customs)
}

fn validate_mode(mode: &Mode) -> Result<(), String> {
    if mode.id.trim().is_empty() {
        return Err("mode id is empty".to_string());
    }
    if mode
        .id
        .chars()
        .any(|c| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))
    {
        return Err("mode id must be [a-zA-Z0-9_-]".to_string());
    }
    if mode.label.trim().is_empty() {
        return Err("mode label is empty".to_string());
    }
    if mode.vocabulary.len() > MAX_VOCAB_TERMS {
        return Err(format!("vocabulary exceeds {MAX_VOCAB_TERMS} terms"));
    }
    if mode.vocabulary.iter().any(|t| t.len() > MAX_VOCAB_TERM_LEN) {
        return Err(format!("vocabulary term exceeds {MAX_VOCAB_TERM_LEN} chars"));
    }
    Ok(())
}

/// Limites façon Hex : 500 termes max, 64 caractères max, 16 sosies max.
pub const MAX_VOCAB_TERMS: usize = 500;
pub const MAX_VOCAB_TERM_LEN: usize = 64;
pub const MAX_SOUNDS_LIKE_PER_TERM: usize = 16;

/// Apply the per-mode extra vocabulary: append missing terms to the prompt
/// so the LLM keeps spellings, plus return them for post-fixes.
/// Le boost module la consigne (Off = rien, Strong = insistance).
pub fn vocabulary_hint(mode: &Mode) -> String {
    if mode.vocab_boost == VocabBoost::Off || mode.vocabulary.is_empty() {
        return String::new();
    }
    let mut out = format!(
        " Domain terms (keep exact spelling): {}.",
        mode.vocabulary.join(", ")
    );
    if !mode.sounds_like.is_empty() {
        let pairs: Vec<String> = mode
            .sounds_like
            .iter()
            .map(|s| format!("\"{}\"→\"{}\"", s.wrong, s.right))
            .collect();
        out.push_str(&format!(" Known mishearings to fix: {}.", pairs.join(", ")));
    }
    if mode.vocab_boost == VocabBoost::Strong {
        out.push_str(" These spellings are mandatory, never alter them.");
    }
    out
}

/// Post-pass façon Hex (actif en Normal/Strong) : restaure les termes exacts
/// quand le STT a écrit un sosie connu. Remplacement par mot entier,
/// insensible à la casse, ponctuation préservée.
pub fn apply_vocabulary(mode: &Mode, text: &str) -> String {
    if mode.vocab_boost == VocabBoost::Off
        || mode.vocab_boost == VocabBoost::Light
        || mode.sounds_like.is_empty()
    {
        return text.to_string();
    }
    let mut out = text.to_string();
    for s in &mode.sounds_like {
        out = replace_word_ci(&out, &s.wrong, &s.right);
    }
    out
}

fn replace_word_ci(haystack: &str, needle: &str, replacement: &str) -> String {
    if needle.is_empty() {
        return haystack.to_string();
    }
    let lower = haystack.to_lowercase();
    let key = needle.to_lowercase();
    let mut out = String::with_capacity(haystack.len());
    let mut i = 0;
    while let Some(pos) = lower[i..].find(&key) {
        let start = i + pos;
        let end = start + key.len();
        let before_ok = start == 0
            || !lower[..start].chars().last().is_some_and(char::is_alphanumeric);
        let after_ok = end >= lower.len()
            || !lower[end..].chars().next().is_some_and(char::is_alphanumeric);
        if before_ok && after_ok {
            out.push_str(&haystack[i..start]);
            out.push_str(replacement);
        } else {
            out.push_str(&haystack[i..end]);
        }
        i = end;
    }
    out.push_str(&haystack[i..]);
    out
}

/// Exporte le vocabulaire d'un mode en CSV `.hexwords`-compatible :
/// `terme` ou `terme,alias1|alias2` (alias = sosies connus du STT).
pub fn export_vocabulary_csv(mode: &Mode) -> String {
    let mut aliases: std::collections::HashMap<&str, Vec<&str>> = std::collections::HashMap::new();
    for s in &mode.sounds_like {
        aliases.entry(s.right.as_str()).or_default().push(s.wrong.as_str());
    }
    mode.vocabulary
        .iter()
        .map(|t| match aliases.get(t.as_str()) {
            Some(a) if !a.is_empty() => format!("{},{}", t, a.join("|")),
            _ => t.clone(),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Importe un CSV vocabulaire dans un mode (fusion + dédupe, plafonds Hex).
/// Lignes `terme` ou `terme,alias1|alias2`. Retourne le mode sauvegardé.
pub fn import_vocabulary_csv(id: &str, csv: &str) -> Result<Mode, String> {
    let mut mode = get_mode(id).ok_or_else(|| format!("unknown mode '{id}'"))?;
    for raw_line in csv.lines() {
        let line = raw_line.trim().trim_matches('"');
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.splitn(2, ',');
        let term = parts.next().unwrap_or("").trim().trim_matches('"');
        if term.is_empty() || term.len() > MAX_VOCAB_TERM_LEN {
            continue;
        }
        if !mode.vocabulary.iter().any(|t| t.eq_ignore_ascii_case(term)) {
            if mode.vocabulary.len() >= MAX_VOCAB_TERMS {
                break;
            }
            mode.vocabulary.push(term.to_string());
        }
        if let Some(alias_part) = parts.next() {
            for alias in alias_part.split('|').map(str::trim).map(|a| a.trim_matches('"')) {
                if alias.is_empty()
                    || mode
                        .sounds_like
                        .iter()
                        .any(|s| s.right.eq_ignore_ascii_case(term) && s.wrong.eq_ignore_ascii_case(alias))
                {
                    continue;
                }
                if mode
                    .sounds_like
                    .iter()
                    .filter(|s| s.right.eq_ignore_ascii_case(term))
                    .count()
                    >= MAX_SOUNDS_LIKE_PER_TERM
                {
                    break;
                }
                mode.sounds_like.push(SoundAlike {
                    wrong: alias.to_string(),
                    right: term.to_string(),
                });
            }
        }
    }
    upsert_custom_mode(mode)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_builtins_present() {
        let ids: Vec<String> = builtin_modes().into_iter().map(|m| m.id).collect();
        assert_eq!(ids.len(), 4);
        for want in ["message", "mail", "voice", "agent"] {
            assert!(ids.contains(&want.to_string()), "missing {want}");
        }
    }
}
