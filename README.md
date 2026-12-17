<div align="center">

# whisp

**Hold a key. Say it. It's typed.**

Local voice dictation for Linux, press Alt+Space, talk, and your words land right where your cursor is. No cloud required, no audio leaving your machine.

![Rust](https://img.shields.io/badge/Rust-000000?style=flat-square&logo=rust&logoColor=white)
![Wayland](https://img.shields.io/badge/Wayland%20%2F%20Hyprland-7C3AED?style=flat-square)
![faster-whisper](https://img.shields.io/badge/faster--whisper-100%25%20local-7C3AED?style=flat-square)
![MCP](https://img.shields.io/badge/MCP-12%20tools-7C3AED?style=flat-square)

[Install](#install) · [Use it](#use-it) · [How it works](#how-it-works) · [Configuration](#configuration) · [MCP](#mcp-drive-it-with-an-agent) · [Known limits](#known-limits)

**English** · [Français](README.fr.md)

</div>

---

## Why whisp

Typing is slow. Cloud dictation is fast, but your voice ends up on someone else's server. whisp takes the third path: everything runs on your own GPU. faster-whisper transcribes, a small local LLM cleans up the phrasing, and the result pastes itself at your cursor, in whatever app you're already in.

Built for **Hyprland/Wayland** first. macOS and iOS work in cloud mode only.

## What it does

- **Push-to-talk**: Alt+Space starts and stops dictation. That's the whole interface.
- **Fully local by default**: faster-whisper (`medium` model) for transcription, Ollama (`whisp-nanbeige`, Nanbeige 4.2-3B) to rewrite it cleanly.
- **Cloud when you want it**: Fish Audio speech-to-text if you configure a key; automatic fallback to local if you don't.
- **Unicode-safe paste**: `wl-copy` + Ctrl+V, accents and emoji included.
- **Agent-ready**: an MCP server with 12 tools, so your AI agent can drive dictation too.
- **Always on**: runs as a systemd user service from login.

## Install

Fastest: prebuilt bundle from the latest release (recommended):

```bash
curl -fsSL https://raw.githubusercontent.com/djeel/whisp/main/install.sh | bash -s -- --bundle
```

From source (slower, builds locally):

```bash
curl -fsSL https://raw.githubusercontent.com/djeel/whisp/main/install.sh | bash
```

> [!NOTE]
> Updating: in the app, **Settings > Updates > Check > Install**, or just re-run `install.sh`, it's idempotent (pull + rebuild + restart the service).

## Use it

```bash
systemctl --user status whisp   # service state (starts at login)
~/.local/bin/whisp toggle       # same as Alt+Space
```

## How it works

```
voice > STT (Fish cloud if enabled + key set, otherwise local faster-whisper medium)
      > cleaned text (speaker labels and cues stripped)
      > local Ollama LLM (rewrites per mode, stays in your language)
      > wl-copy + Ctrl+V (unicode-safe)
```

## Configuration

File: `~/.config/whisp/config.json`

| Key | Values | Default |
|---|---|---|
| `language` | `fr` · `en` · `auto` | `fr` |
| `sttModel` | `medium` · `small` · `base` | `medium` |
| `inputDevice` | cpal device name, empty = system default | n/a |
| `theme` | `system` · `dark` · `light` | `system` |
| `popupPos` | `top-center` · `center` · `bottom-center` | `top-center` |

**Fish Audio key**: OS keyring > `secret-tool` (Secret Service, encrypted) > `~/.config/whisp/fish_audio.key` (mode 600, last resort). No key, no cloud, it silently falls back to local. The Rust keyring crate is bypassed via CLI when it fails.

**Local socket**: `$XDG_RUNTIME_DIR/whisp-<uid>.sock` (0600) plus a token at `~/.config/whisp/socket.token` (600). The MCP bridge injects it for you; a bare `toggle` from Hyprland stays exempt.

## MCP: drive it with an agent

```json
{ "command": "~/.local/bin/whisp-mcp" }
```

Source: `mcp_server.py` at the repo root (see `.mcp.json.example`). The app must be running (socket in `$XDG_RUNTIME_DIR`, `/tmp` fallback).

12 tools: `status` / `toggle` / `start` / `stop` / `cancel`, `set_mode`, `list_modes`, `set_stt` (local or cloud per mode), `list_mics`, `get_config` / `set_config`, `history`.

## Known limits

- **Agent**: one request at a time (`agent_running`); Esc sends Ctrl-C to tmux and cuts the voice. Prompts are truncated at 4000 characters, on a char boundary, never mid-codepoint.
- **Voice**: Esc raises `voice_cancel`; the TTS thread stops before speaking. `/tmp/whisp-tts-*.mp3` files are cleaned up.
- **Flatpak**: low-latency audio, global shortcuts and `wl-copy` go through portals, test with `flatpak run --talk-name=org.freedesktop.portal.*`. On Hyprland, prefer the .deb/AppImage outside the sandbox.
