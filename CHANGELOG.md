 # Changelog

## Unreleased — Portage Apple (macOS + iOS cloud-only)

### Nouveau
- Cohere Transcribe cloud (`cohere-transcribe-03-2026`, FR inclus) : 3e moteur par mode (`local`/`cloud_fish_audio`/`cloud_cohere`, `auto`→`fr`), clé keyring/`secret-tool`/`cohere.key` 600, UI Agents & Voix + Modes + MCP/socket `set_stt`.
- Intégré en natif (pas d'onglet gadget) : vocabulaire par mode dans Modes, rétention dans Historique, série/streak dans Statistiques, section Studio (fichier + annotations) dans Dictation, modes par app dans Modes.
- 11 outils MCP en plus (27 au total : vocab, historique, transcribe, app-modes, annotate) ; commandes socket + Tauri correspondantes.
- Freeze : plus aucun spawn synchrone sur le chemin stop (`hyprctl` avec timeout + contourné sans règles par app).
- HUD Hex : capsule toujours sombre, pastille + transcription live + chrono ; paste-last global `Ctrl+Alt+V` (configurable) ; recherche historique (grep déchiffré, UI + socket + MCP).
- macOS Apple Silicon : presse-papiers/collage natifs (`pbcopy`/`pbpaste` + `Cmd+V` osascript), autostart LaunchAgent, TTS `afplay` en fallback, venv faster-whisper sous `~/Library/Application Support`, CI `macos-14` (check + tests + dmg unsigned) et release `dmg` aarch64.
- iOS cloud-only (sandbox : aucun sous-processus) : `select_stt`/`select_llm` forcent Fish + LLM cloud, pas de tray/raccourcis/sockets/daemon, mode agent désactivé avec message clair ; build via `tauri ios` sur Mac signé (voir INSTALL.md).
- Abstraction `os_paste` : pipeline Linux `wl-copy`/`wtype` inchangé, `secret-tool` Linux-only (Keychain natif via crate keyring sur macOS), boutons Hyprland masqués hors Linux.

## v0.1.5 — VAD, re-paste+undo, Santé, historique chiffré

### Nouveau
- Stop auto sur silence (VAD, ~1,2 s après la parole, réglable 500–5000 ms) + fix `clippy::unused_mut`.
- Re-paste depuis l'historique + annulation du collage (Backspace + restauration du presse-papiers d'avant) ; dispo UI, socket et MCP (`whisp_repaste`, `whisp_undo_paste`).
- Rapport Santé exportable (daemon STT sans spawn, Ollama, Claude, dernière dictée, subset config — zéro secret) : commande `health_report`, socket `health`, MCP `whisp_health`, panneau Santé avec export JSON.
- Historique chiffré au repos (XChaCha20-Poly1305, clé machine SHA256(machine-id), migration douce du legacy en clair) ; recherche et stats déchiffrent côté Rust.

## v0.1.4 — Design Herdr + autostart réel

### Nouveau
- Design tokens centralisés (`tokens.ts` façon `themes/*.json`) : une seule définition dark/light, fini la triplication CSS.
- Composants unifiés `Button` (primary/ghost/danger-ghost, busy) et `Dot` (pastille/badge, tons working/blocked/done/idle).
- Shell Herdr : sidebar 268px, onglets pills bordurés, breakpoint mobile <720px.
- Toggle "Lancer au démarrage" branché sur `whisp.service` (`get_autostart`/`set_autostart`) : l'état réel, plus de localStorage cosmétique.

### Correctifs
- Thème light : l'accent (custom/Caelestia) ne réécrit plus le fond, fallback CSS complet, light vérifié en capture.
- StatusBar "moteur prêt" supprimée de toutes les pages (restait affichée partout).

## v0.1.2 — QoL + Flatpak

### Nouveau
- Raccourcis configurables : Agents & Voix → Raccourcis (cliquer, appuyer, sauvegardé + réenregistré à chaud, sans redémarrage).
- Bandeau onboarding Dictation quand ni Ollama ni clé Fish (guide vers Agents & Voix).
- Packaging Flatpak : manifest, métadonnées AppStream, job CI (bundle uploadé sur les releases).
- Page Chat entièrement refaite (header identité modèle, bulles, état vide hero).

### Correctifs
- Recorder déplaçable partout (drag natif vérifié + fallback manuel vérifié, XY persisté).
- Waveform : contraste garanti (parse robuste + garde luminance, fini le noir-sur-noir).
- Toggles : knob blanc qui glisse (animation `translateX` restaurée), plus de double outline sur les inputs.
- Chat input/bouton même hauteur ; carte Session agent polie ; Dictation restructurée (hero + hints).
- install.sh --bundle : vérif taille anti-tronçon, extraction AppImage sans FUSE, repli .deb.
- Updater : `latest.json` signé publié (clé minisign dédiée, `createUpdaterArtifacts`).

## v0.1.1 — Refonte Svelte + stabilisation

### Frontend : React → Svelte 5
- Port complet vers Svelte 5 (runes `$state`/`$derived`/`$effect`), zéro React restant.
- Bundle JS **328 → ~167 Ko** (÷2), `svelte-check` 0 erreur.
- Dropdowns customs partout : fini les `<select>` natifs qui figeaient WebKitGTK.
- 1 seul `get_config` au mount (single-flight partagé), debounce partagé avec flush.
- Page Chat supprimée (inutile au projet) ; Dictation regroupe Modes + Vocabulaire.
- Settings réorganisés : Dictation / Statistics / Application / Apparence / Agents & Voix.
- Historique des dictées + sidebar Mochi retirés (non utilisés).

### Backend : fini les freezes
- Toutes les commandes Tauri bloquantes passées en `async` + `spawn_blocking` :
  `agent_status`, `list_input_devices`, `agent_last_output`, `chat_command`.
- Tous les spawns process avec deadline (`run_timed`/`run_timed_out`) :
  tmux, hyprctl, grim, pgrep, pkill, install-hook, reload Hyprland.
- Cache `have_bin` sans spawn (`LazyLock`, scan PATH direct).
- Pipeline dictée : requête daemon réellement envoyée (`write_frame` + timeouts),
  erreur centrale émise (plus de `processing` infini), fallback texte brut si le LLM échoue.
- `MAX_MSG` défini dans le daemon STT (64 Mo).
- Watchdog thread principal (log lag >200 ms, BLOCKED >2 s).
- Config : verrou global + écriture atomique tmp+rename.

### Fenêtres & système
- Drag recorder natif compositor (`startDragging`), fini le `setPosition` ignoré par Wayland.
- Fenêtres épinglées bureau 1 (règles Hyprland), Alt+Espace libéré du menu fenêtre GNOME.
- Logo Mochi unifié : toutes les icônes Tauri régénérées depuis `logo.svg`.
- Sidebar fixe (fini le `sticky` qui tuait les hit-tests WebKit au scroll).
