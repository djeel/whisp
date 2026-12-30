//! Hex-parity helpers for whisp: prefs, retention, per-app modes,
//! file transcription, subtitles, annotate.
//!
//! Storage: `~/.config/whisp/hex.json` (`HexPrefs`), meetings and
//! annotations under `~/.local/share/whisp/{meetings,annotations}`.

use serde::{Deserialize, Serialize};

use crate::stt::Stt as _;
/// substring of the Wayland/X11 class), dictation uses `mode`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppModeRule {
    pub app: String,
    pub mode: String,
}

fn default_retention() -> String {
    "week".to_string()
}

/// Rétention historique façon Hex : `off|day|week|month|forever`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HexPrefs {
    #[serde(default = "default_retention")]
    pub history_retention: String,
    #[serde(default)]
    pub app_modes: Vec<AppModeRule>,
}

impl Default for HexPrefs {
    fn default() -> Self {
        Self {
            history_retention: default_retention(),
            app_modes: Vec::new(),
        }
    }
}

fn hex_prefs_path() -> std::path::PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| {
            dirs::home_dir()
                .unwrap_or_else(|| std::path::PathBuf::from("/tmp"))
                .join(".config")
        })
        .join("whisp/hex.json")
}

static HEX_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

pub fn load_prefs() -> HexPrefs {
    let _guard = HEX_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    std::fs::read_to_string(hex_prefs_path())
        .ok()
        .and_then(|s| serde_json::from_str::<HexPrefs>(&s).ok())
        .unwrap_or_default()
}

pub fn save_prefs(prefs: &HexPrefs) -> Result<(), String> {
    let _guard = HEX_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let path = hex_prefs_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("mkdir hex prefs: {e}"))?;
    }
    let json = serde_json::to_string_pretty(prefs).map_err(|e| format!("encode hex prefs: {e}"))?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, json).map_err(|e| format!("write hex prefs: {e}"))?;
    std::fs::rename(&tmp, &path).map_err(|e| format!("commit hex prefs: {e}"))
}

pub fn retention_days(retention: &str) -> Option<i64> {
    match retention {
        "off" => Some(0),
        "day" => Some(1),
        "week" => Some(7),
        "month" => Some(30),
        "forever" => None,
        _ => Some(7),
    }
}

pub fn set_retention(retention: &str) -> Result<HexPrefs, String> {
    if !matches!(retention, "off" | "day" | "week" | "month" | "forever") {
        return Err(format!(
            "unknown retention '{retention}' (off|day|week|month|forever)"
        ));
    }
    let mut prefs = load_prefs();
    prefs.history_retention = retention.to_string();
    save_prefs(&prefs)?;
    Ok(prefs)
}

pub fn set_app_mode(app: &str, mode: &str) -> Result<HexPrefs, String> {
    let app = app.trim();
    let mode = mode.trim();
    if app.is_empty() || mode.is_empty() {
        return Err("app and mode must be non-empty".to_string());
    }
    if crate::modes::get_mode(mode).is_none() {
        return Err(format!("unknown mode '{mode}'"));
    }
    let mut prefs = load_prefs();
    if let Some(rule) = prefs
        .app_modes
        .iter_mut()
        .find(|r| r.app.eq_ignore_ascii_case(app))
    {
        rule.mode = mode.to_string();
    } else {
        prefs.app_modes.push(AppModeRule {
            app: app.to_string(),
            mode: mode.to_string(),
        });
    }
    save_prefs(&prefs)?;
    Ok(prefs)
}

pub fn delete_app_mode(app: &str) -> Result<HexPrefs, String> {
    let mut prefs = load_prefs();
    let before = prefs.app_modes.len();
    prefs.app_modes.retain(|r| !r.app.eq_ignore_ascii_case(app));
    if prefs.app_modes.len() == before {
        return Err(format!("no rule for app '{app}'"));
    }
    save_prefs(&prefs)?;
    Ok(prefs)
}

/// Focused window class (`hyprctl activewindow -j` → `class`).
/// `timeout 2` : hyprctl ne doit JAMAIS figer le pipeline stop (freeze
/// récurrent quand le compositor ne répond pas). `None` = pas de mode
/// par app, jamais d'erreur.
pub fn active_app() -> Option<String> {
    let out = std::process::Command::new("timeout")
        .args(["2", "hyprctl", "activewindow", "-j"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).ok()?;
    v.get("class")
        .and_then(|c| c.as_str())
        .map(|s| s.to_string())
        .filter(|s| !s.is_empty())
}

/// Mode id for the focused app, if a rule matches (substring, case-insensitive).
pub fn resolve_mode_for_app(class: &str) -> Option<String> {
    let prefs = load_prefs();
    let lower = class.to_lowercase();
    prefs
        .app_modes
        .iter()
        .find(|r| !r.app.is_empty() && lower.contains(&r.app.to_lowercase()))
        .map(|r| r.mode.clone())
}

/// Transcrit un fichier audio via le moteur du mode donné.
/// WAV natif (hound) ; autres formats via `ffmpeg` si présent
/// (`ffmpeg -i in -ar 16000 -ac 1 -f wav -`). 64 Mo max comme le daemon STT.
pub fn transcribe_file(path: &str, mode_id: &str, language: &str) -> Result<String, String> {
    let pcm = decode_audio_file(path)?;
    if pcm.len() < 1600 {
        return Err("audio too short (<0.1 s)".to_string());
    }
    let mode = crate::modes::get_mode(mode_id)
        .ok_or_else(|| format!("unknown mode '{mode_id}'"))?;
    let lang = if mode.language == "auto" || language == "auto" {
        if language.is_empty() || language == "auto" {
            crate::config::dictation_language()
        } else {
            language.to_string()
        }
    } else {
        mode.language.clone()
    };
    let stt = crate::stt::select_stt(mode.stt);
    let tx = stt.transcribe(&pcm, &lang)?;
    Ok(crate::modes::apply_vocabulary(&mode, &tx.text))
}

fn decode_audio_file(path: &str) -> Result<Vec<f32>, String> {
    let meta = std::fs::metadata(path).map_err(|e| format!("open audio file: {e}"))?;
    if meta.len() > 64 * 1024 * 1024 {
        return Err("audio file exceeds 64 MiB".to_string());
    }
    if have_ffmpeg() {
        if let Ok(pcm) = decode_via_ffmpeg(path) {
            return Ok(pcm);
        }
    }
    decode_wav_hound(path)
}

fn have_ffmpeg() -> bool {
    std::process::Command::new("ffmpeg")
        .arg("-version")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

fn decode_via_ffmpeg(path: &str) -> Result<Vec<f32>, String> {
    let out = std::process::Command::new("ffmpeg")
        .args([
            "-v", "error", "-i", path, "-ar", "16000", "-ac", "1", "-f", "wav", "-",
        ])
        .output()
        .map_err(|e| format!("ffmpeg: {e}"))?;
    if !out.status.success() {
        return Err("ffmpeg decode failed".to_string());
    }
    wav_bytes_to_pcm(&out.stdout)
}

fn decode_wav_hound(path: &str) -> Result<Vec<f32>, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("read audio file: {e}"))?;
    wav_bytes_to_pcm(&bytes)
}

fn wav_bytes_to_pcm(bytes: &[u8]) -> Result<Vec<f32>, String> {
    let mut reader = hound::WavReader::new(std::io::Cursor::new(bytes))
        .map_err(|e| format!("wav parse: {e}"))?;
    let spec = reader.spec();
    if spec.channels == 0 {
        return Err("wav has no channels".to_string());
    }
    let samples: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Int => reader
            .samples::<i32>()
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("wav samples: {e}"))?
            .into_iter()
            .map(|s| s as f32 / i32::MAX as f32)
            .collect(),
        hound::SampleFormat::Float => reader
            .samples::<f32>()
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("wav samples: {e}"))?,
    };
    // Downmix + resample linéaire vers 16 kHz mono.
    let ch = spec.channels as usize;
    let mono: Vec<f32> = if ch == 1 {
        samples
    } else {
        samples
            .chunks_exact(ch)
            .map(|f| f.iter().sum::<f32>() / ch as f32)
            .collect()
    };
    if spec.sample_rate == 16_000 {
        return Ok(mono);
    }
    if mono.is_empty() || spec.sample_rate == 0 {
        return Ok(mono);
    }
    let ratio = spec.sample_rate as f64 / 16_000.0;
    let n = (mono.len() as f64 / ratio).floor() as usize;
    Ok((0..n)
        .map(|i| {
            let pos = i as f64 * ratio;
            let j = pos.floor() as usize;
            let frac = (pos - j as f64) as f32;
            let a = mono.get(j).copied().unwrap_or(0.0);
            let b = mono.get(j + 1).copied().unwrap_or(a);
            a + (b - a) * frac
        })
        .collect())
}

/// Capture d'écran (grim Wayland, sinon gnome-screenshot, sinon scrot).
/// Retourne le chemin PNG. Dossier `dir` créé si besoin.
pub fn capture_screen(dir: &std::path::Path) -> Result<std::path::PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("mkdir captures: {e}"))?;
    let ts = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
    let path = dir.join(format!("screen-{ts}.png"));
    let path_str = path.to_string_lossy().to_string();
    let grim = std::process::Command::new("grim")
        .arg(&path_str)
        .status()
        .is_ok_and(|s| s.success());
    if grim {
        return Ok(path);
    }
    let gnome = std::process::Command::new("gnome-screenshot")
        .args(["-f", &path_str])
        .status()
        .is_ok_and(|s| s.success());
    if gnome {
        return Ok(path);
    }
    let scrot = std::process::Command::new("scrot")
        .arg(&path_str)
        .status()
        .is_ok_and(|s| s.success());
    if scrot {
        return Ok(path);
    }
    Err("no screenshot tool (grim/gnome-screenshot/scrot)".to_string())
}

/// Bundle `.hexannotation`-like : dossier `{annotations/<ts>/}` avec
/// `screen.png` + `note.md`, chemin copiable/collable et routable à l'agent.
pub fn annotate_bundle(notes: &str) -> Result<serde_json::Value, String> {
    let base = dirs::data_dir()
        .unwrap_or_else(|| std::path::PathBuf::from("."))
        .join("whisp/annotations");
    std::fs::create_dir_all(&base).map_err(|e| format!("mkdir annotations: {e}"))?;
    let ts = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
    let dir = base.join(&ts);
    std::fs::create_dir_all(&dir).map_err(|e| format!("mkdir bundle: {e}"))?;
    let shot = capture_screen(&dir)?;
    let shot_name = shot
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "screen.png".to_string());
    let app = active_app().unwrap_or_else(|| "unknown".to_string());
    let note = format!(
        "# Annotation {ts}\n\n- App: {app}\n- Image: {shot_name}\n\n## Notes\n\n{}\n",
        notes.trim()
    );
    std::fs::write(dir.join("note.md"), &note).map_err(|e| format!("write note: {e}"))?;
    Ok(serde_json::json!({
        "dir": dir.to_string_lossy(),
        "image": shot.to_string_lossy(),
        "note": dir.join("note.md").to_string_lossy(),
        "app": app,
    }))
}

