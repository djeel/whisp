//! Shortcuts settings backend: live inventory + Hyprland reload.
//!
//! Global shortcuts live in config (`hotkey_toggle`…), parsed by
//! `hotkeys.rs` (`Alt+Space` toggle, `Ctrl+Alt+Space` push-to-talk,
//! `Ctrl+Alt+M` cycle, Esc cancel handled in the recorder window).
//! This module exposes them (pretty labels) to the settings UI and
//! reloads the Hyprland config (`hyprctl reload`) after the user edits
//! their binds externally.

#[derive(Debug, Clone, serde::Serialize)]
pub struct ShortcutInfo {
    pub id: String,
    pub label: String,
    pub keys: String,
    pub description: String,
}

/// All whisp shortcuts, reading live config + recorder Esc handling.
/// `editable=false` = fixe (cancel local) ; les 3 autres sont configurables.
#[derive(Debug, Clone, serde::Serialize)]
pub struct ShortcutRow {
    pub id: String,
    pub label: String,
    pub keys: String,
    pub raw: String,
    pub editable: bool,
    pub description: String,
}

/// Live inventory for the settings UI (pretty French labels).
/// Desktop only: global shortcuts need the desktop-only plugin.
#[cfg(any(target_os = "macos", windows, target_os = "linux"))]
pub fn all_shortcut_rows() -> Vec<ShortcutRow> {
    let (toggle, ptt, cycle, paste) = crate::hotkeys::current();
    vec![
        ShortcutRow {
            id: "toggle".to_string(),
            label: "Dicter / arrêter".to_string(),
            raw: toggle.clone(),
            keys: crate::hotkeys::pretty(&toggle),
            editable: true,
            description: "Bascule l'enregistrement (global)".to_string(),
        },
        ShortcutRow {
            id: "push-to-talk".to_string(),
            label: "Push-to-talk".to_string(),
            raw: ptt.clone(),
            keys: format!("{} (maintenir)", crate::hotkeys::pretty(&ptt)),
            editable: true,
            description: "Enregistre tant que les touches sont maintenues".to_string(),
        },
        ShortcutRow {
            id: "cycle-mode".to_string(),
            label: "Changer de mode".to_string(),
            raw: cycle.clone(),
            keys: crate::hotkeys::pretty(&cycle),
            editable: true,
            description: "Cycle Message → Mail → Voice → Agent".to_string(),
        },
        ShortcutRow {
            id: "paste-last".to_string(),
            label: "Re-coller".to_string(),
            raw: paste.clone(),
            keys: crate::hotkeys::pretty(&paste),
            editable: true,
            description: "Re-colle la dernière dictée au curseur (Hex)".to_string(),
        },
        ShortcutRow {
            id: "cancel".to_string(),
            label: "Annuler".to_string(),
            raw: "Escape".to_string(),
            keys: "Échap".to_string(),
            editable: false,
            description: "Annule la dictée en cours (fenêtre popup)".to_string(),
        },
    ]
}

/// Legacy inventory (raw `ShortcutInfo`) for the socket MCP contract.
/// Desktop only (same plugin dependency as above).
#[cfg(any(target_os = "macos", windows, target_os = "linux"))]
pub fn all_shortcuts() -> Vec<ShortcutInfo> {
    all_shortcut_rows()
        .into_iter()
        .map(|r| ShortcutInfo {
            id: r.id,
            label: r.label,
            keys: r.keys,
            description: r.description,
        })
        .collect()
}

/// Reload the Hyprland config so edited binds apply now.
/// `hyprctl reload` exit code is surfaced; missing hyprctl = clear error.
/// Linux/Hyprland only: other platforms get a clear not-applicable error.
fn reload_hyprland_inner() -> Result<String, String> {
    #[cfg(not(target_os = "linux"))]
    {
        return Err("Hyprland reload is Linux-only (this platform uses the Tauri global shortcut)".to_string());
    }
    // Deadline 15 s : hyprctl coincé (service sans WAYLAND_DISPLAY) = erreur.
    match crate::run_timed_out(&["hyprctl", "reload"], std::time::Duration::from_secs(15)) {
        Ok(_) => Ok("Configuration Hyprland rechargée.".to_string()),
        Err(e) if e.contains("No such file") || e.contains("spawn hyprctl") => {
            Err("hyprctl introuvable (Hyprland requis)".to_string())
        }
        Err(e) => Err(format!("hyprctl reload: {e}")),
    }
}

// ---------------------------------------------------------------------------
// Tauri commands
// ---------------------------------------------------------------------------

/// List all whisp shortcuts for the settings UI.
#[cfg(any(target_os = "macos", windows, target_os = "linux"))]
#[tauri::command]
pub fn list_shortcuts() -> Vec<ShortcutInfo> {
    all_shortcuts()
}

/// Live inventory with raw strings + editable flags (settings UI).
#[cfg(any(target_os = "macos", windows, target_os = "linux"))]
#[tauri::command]
pub fn list_hotkeys() -> Vec<ShortcutRow> {
    all_shortcut_rows()
}

/// Change one global shortcut (`toggle` | `push-to-talk` | `cycle-mode` | `paste-last`).
/// Valide le format, persiste, désenregistre l'ancien + enregistre le
/// nouveau sans redémarrage. Erreur = rien n'a changé (ancien toujours actif).
#[cfg(any(target_os = "macos", windows, target_os = "linux"))]
#[tauri::command]
pub fn set_hotkey(app: tauri::AppHandle, id: String, keys: String) -> Result<String, String> {
    use tauri_plugin_global_shortcut::GlobalShortcutExt;
    let raw = keys.trim().to_string();
    if raw.is_empty() {
        return Err("raccourci vide — ex. alt+Space".to_string());
    }
    // 1. Parse d'abord : un format invalide ne touche à rien.
    let new_sc = crate::hotkeys::parse_shortcut(&raw)?;
    // 2. Ancien shortcut (pour le désenregistrer).
    let old_sc = match id.as_str() {
        "toggle" => crate::hotkeys::toggle_shortcut(),
        "push-to-talk" => crate::hotkeys::push_to_talk_shortcut(),
        "cycle-mode" => crate::hotkeys::cycle_mode_shortcut(),
        "paste-last" => crate::hotkeys::paste_last_shortcut(),
        _ => {
            return Err(format!(
                "unknown hotkey id '{id}' (toggle|push-to-talk|cycle-mode|paste-last)"
            ))
        }
    };
    // 3. Désenregistre l'ancien, enregistre le nouveau, persiste si OK.
    // En cas d'échec (conflit), restaure l'ancien pour ne jamais perdre
    // tous les raccourcis.
    app.global_shortcut()
        .unregister(old_sc)
        .map_err(|e| format!("désenregistrement {old_sc} : {e}"))?;
    if let Err(e) = app.global_shortcut().register(new_sc) {
        let _ = app.global_shortcut().register(old_sc);
        return Err(format!("{new_sc} refusé ({e}) — ancien conservé"));
    }
    // 4. Persiste via config::set (merge atomique, jamais de perte).
    let (nt, np, nc, nl) = match id.as_str() {
        "toggle" => (Some(raw.clone()), None, None, None),
        "push-to-talk" => (None, Some(raw.clone()), None, None),
        "cycle-mode" => (None, None, Some(raw.clone()), None),
        _ => (None, None, None, Some(raw.clone())),
    };
    crate::config::set(
        None, None, None, None, None, None, None, None, None, None, None, None, None, None, None,
        None, None, None, None, None, None, None, None, None, None, None, nt, np, nc, nl, None,
        None, // auto_stop + silence : inchangés par un rebind de raccourci
    )?;
    Ok(format!("{} → {}", crate::hotkeys::pretty(&raw), raw))
}

/// Suspend tous les raccourcis (pendant la capture clavier : évite que
/// l'ancien binding se déclenche quand on appuie Alt+Espace pour le réassigner).
/// Ne touche pas la config : `resume_hotkeys` restaure depuis la config.
#[cfg(any(target_os = "macos", windows, target_os = "linux"))]
#[tauri::command]
pub fn pause_hotkeys(app: tauri::AppHandle) -> Result<String, String> {
    crate::hotkeys::unregister_all(&app)?;
    Ok("raccourcis suspendus".to_string())
}

/// Réenregistre les raccourcis depuis la config (après capture/annulation).
#[cfg(any(target_os = "macos", windows, target_os = "linux"))]
#[tauri::command]
pub fn resume_hotkeys(app: tauri::AppHandle) -> Result<String, String> {
    crate::hotkeys::register_all(&app)?;
    Ok("raccourcis restaurés".to_string())
}

/// Reset aux défauts : désenregistre tout, efface la config, réenregistre
/// les défauts. Débloque l'utilisateur coincé sur un binding qui ne marche pas.
#[cfg(any(target_os = "macos", windows, target_os = "linux"))]
#[tauri::command]
pub fn reset_hotkeys(app: tauri::AppHandle) -> Result<String, String> {
    use tauri_plugin_global_shortcut::GlobalShortcutExt;
    let _ = app.global_shortcut().unregister_all();
    crate::config::set(
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        Some(crate::hotkeys::DEFAULT_TOGGLE.to_string()),
        Some(crate::hotkeys::DEFAULT_PUSH_TO_TALK.to_string()),
        Some(crate::hotkeys::DEFAULT_CYCLE_MODE.to_string()),
        Some(crate::hotkeys::DEFAULT_PASTE_LAST.to_string()),
        Some(true), // stop auto : défaut ON à la réinitialisation
        Some(1200), // silence : défaut 1200 ms
    )?;
    crate::hotkeys::register_all(&app)?;
    Ok(format!(
        "défauts restaurés : {} / {} / {} / {}",
        crate::hotkeys::pretty(crate::hotkeys::DEFAULT_TOGGLE),
        crate::hotkeys::pretty(crate::hotkeys::DEFAULT_PUSH_TO_TALK),
        crate::hotkeys::pretty(crate::hotkeys::DEFAULT_CYCLE_MODE),
        crate::hotkeys::pretty(crate::hotkeys::DEFAULT_PASTE_LAST),
    ))
}

/// Run `hyprctl reload` so edited binds apply immediately.
#[tauri::command]
pub fn reload_hyprland() -> Result<String, String> {
    reload_hyprland_inner()
}
