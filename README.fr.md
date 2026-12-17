<div align="center">

# whisp

**Une touche. Ta voix. C'est écrit.**

Dictée vocale locale pour Linux, Alt+Espace, tu parles, et ton texte se colle exactement où est ton curseur. Aucun cloud requis, aucun audio qui quitte ta machine.

![Rust](https://img.shields.io/badge/Rust-000000?style=flat-square&logo=rust&logoColor=white)
![Wayland](https://img.shields.io/badge/Wayland%20%2F%20Hyprland-7C3AED?style=flat-square)
![faster-whisper](https://img.shields.io/badge/faster--whisper-100%25%20local-7C3AED?style=flat-square)
![MCP](https://img.shields.io/badge/MCP-12%20outils-7C3AED?style=flat-square)

[Installation](#installation) · [Utilisation](#utilisation) · [Comment ça marche](#comment-ça-marche) · [Configuration](#configuration) · [MCP](#mcp-pilotage-par-agent) · [Limites connues](#limites-connues)

[English](README.md) · **Français**

</div>

---

## Pourquoi whisp

Écrire au clavier, c'est lent. La dictée cloud, c'est rapide, mais ta voix finit sur le serveur de quelqu'un d'autre. whisp prend la troisième voie : tout tourne sur ton GPU. faster-whisper transcrit, un petit LLM local nettoie la formulation, et le résultat se colle au curseur, dans l'application où tu es déjà.

Pensé d'abord pour **Hyprland/Wayland**. macOS et iOS fonctionnent en mode cloud uniquement.

## Ce que ça fait

- **Push-to-talk**: Alt+Espace démarre et arrête la dictée. C'est toute l'interface.
- **100 % local par défaut**: faster-whisper (modèle `medium`) pour transcrire, Ollama (`whisp-nanbeige`, Nanbeige 4.2-3B) pour reformuler proprement.
- **Le cloud si tu le veux**: transcription Fish Audio si tu configures une clé ; repli automatique en local sinon.
- **Collage unicode-safe**: `wl-copy` + Ctrl+V, accents et emojis compris.
- **Prêt pour les agents**: un serveur MCP de 12 outils, pour que ton agent IA pilote aussi la dictée.
- **Toujours actif**: service systemd utilisateur dès le login.

## Installation

Le plus rapide : bundle précompilé de la dernière release (recommandé) :

```bash
curl -fsSL https://raw.githubusercontent.com/djeel/whisp/main/install.sh | bash -s -- --bundle
```

Depuis les sources (build local, plus long) :

```bash
curl -fsSL https://raw.githubusercontent.com/djeel/whisp/main/install.sh | bash
```

> [!NOTE]
> Mise à jour : dans l'app, **Settings > Mises à jour > Vérifier > Installer**, ou relancer `install.sh`, il est idempotent (pull + rebuild + redémarrage du service).

## Utilisation

```bash
systemctl --user status whisp   # état du service (actif au login)
~/.local/bin/whisp toggle       # équivalent Alt+Espace
```

## Comment ça marche

```
voix > STT (Fish cloud si activé + clé, sinon faster-whisper local medium)
     > texte nettoyé (speakers/cues retirés)
     > LLM Ollama local (reformule selon le mode, reste dans ta langue)
     > wl-copy + Ctrl+V (unicode-safe)
```

## Configuration

Fichier : `~/.config/whisp/config.json`

| Clé | Valeurs | Défaut |
|---|---|---|
| `language` | `fr` · `en` · `auto` | `fr` |
| `sttModel` | `medium` · `small` · `base` | `medium` |
| `inputDevice` | nom cpal, vide = défaut système | n/a |
| `theme` | `system` · `dark` · `light` | `system` |
| `popupPos` | `top-center` · `center` · `bottom-center` | `top-center` |

**Clé Fish Audio** : keyring OS > `secret-tool` (Secret Service, chiffré) > `~/.config/whisp/fish_audio.key` (600, dernier recours). Sans clé, pas de cloud : repli silencieux en local. Le crate keyring Rust est contourné via CLI quand il échoue.

**Socket local** : `$XDG_RUNTIME_DIR/whisp-<uid>.sock` (0600) + token `~/.config/whisp/socket.token` (600). Le bridge MCP l'injecte seul ; `toggle` nu depuis Hyprland reste exempt.

## MCP: pilotage par agent

```json
{ "command": "~/.local/bin/whisp-mcp" }
```

Source : `mcp_server.py` à la racine du repo (voir `.mcp.json.example`). L'app doit tourner (socket dans `$XDG_RUNTIME_DIR`, fallback `/tmp`).

12 outils : `status` / `toggle` / `start` / `stop` / `cancel`, `set_mode`, `list_modes`, `set_stt` (local ou cloud par mode), `list_mics`, `get_config` / `set_config`, `history`.

## Limites connues

- **Agent** : une seule requête à la fois (`agent_running`) ; Échap envoie Ctrl-C au tmux et coupe la voix. Prompt tronqué à 4000 caractères, sur une frontière de caractère, jamais au milieu d'un multi-octet.
- **Voix** : Échap lève `voice_cancel`, le thread TTS s'arrête avant de parler. Fichiers `/tmp/whisp-tts-*.mp3` nettoyés.
- **Flatpak** : audio low-latency, raccourcis globaux et `wl-copy` passent par les portals, tester avec `flatpak run --talk-name=org.freedesktop.portal.*`. Sur Hyprland, préférer le .deb/AppImage hors sandbox.
