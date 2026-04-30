<div align="center">

[![GitHub release](https://img.shields.io/github/v/release/iac-iac-iac/ExoTikA?label=release)](https://github.com/iac-iac-iac/ExoTikA/releases)
[![CI](https://github.com/iac-iac-iac/ExoTikA/actions/workflows/ci.yml/badge.svg)](https://github.com/iac-iac-iac/ExoTikA/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Tauri](https://img.shields.io/badge/Tauri-2-FFC131?logo=tauri)](https://v2.tauri.app)
[![React](https://img.shields.io/badge/React-19-61DAFB?logo=react&logoColor=black)](https://react.dev)
[![Rust](https://img.shields.io/badge/Rust-stable-dea584?logo=rust&logoColor=white)](https://www.rust-lang.org)
[![Platform](https://img.shields.io/badge/Platform-Windows-0078D6?logo=windows)](https://github.com/iac-iac-iac/ExoTikA/releases)

**Languages / языки:** [English](README.md) | [Русский](README.ru.md)

---

</div>

![ExoTikA](assets/readme-banner.png)

---

## About

**ExoTikA** is a **local-first AI companion** for **Windows**: chat with structured memory, full onboarding (password, PIN, recovery), and **OpenRouter** for model access. NPM package name in this repo is `exo`. Product display name is **ExoTikA**.

Specifications and phased roadmap live in [`docs/`](docs/) (including [`docs/personal-ai-companion-spec.md`](docs/personal-ai-companion-spec.md) and [`docs/plan/README.md`](docs/plan/README.md)).

---

## Features (current)

- **Desktop stack:** **Tauri 2** (Rust) + **React 19** (TypeScript, Vite).
- **Auth & lock:** password, secret question, PIN, recovery key, idle / hide auto-lock; secrets via **Windows Credential Manager** ([`docs/security/auth-threat-model.md`](docs/security/auth-threat-model.md)).
- **Chat:** **OpenRouter**, API key in OS keyring, model and tone presets, token usage and cost estimates ([`docs/plan/phase-03-chat.md`](docs/plan/phase-03-chat.md)).
- **Memory & notes:** local **SQLite**, fact extraction, save suggestions, memory “palace” hierarchy ([`docs/plan/phase-04-memory.md`](docs/plan/phase-04-memory.md)).
- **i18n:** Russian and English UI ([`docs/adr/adr-0003-i18n-ru-en.md`](docs/adr/adr-0003-i18n-ru-en.md)).

Release process and legal checklist (future): [`docs/plan/phase-07-release.md`](docs/plan/phase-07-release.md).

---

## Repository layout

| Path                 | Role                                                     |
| -------------------- | -------------------------------------------------------- |
| `src/`               | React UI, Tauri `invoke` calls.                          |
| `src-tauri/`         | Commands, SQLite, auth, LLM client, memory, migrations.  |
| `src-tauri/icons/`   | App icons for bundles (PNG, ICO, ICNS, platform extras). |
| `assets/`            | README banner and static promo assets.                   |
| `src-tauri/prompts/` | Prompt templates (e.g. memory extractor).                |
| `docs/`              | Spec, phases, ADRs, ops notes.                           |

---

## Requirements

- **OS:** Windows 10 22H2 or later (MVP target).
- **Node.js:** LTS (22.x recommended), **npm** (`package-lock.json` committed).
- **Rust:** stable; Tauri Windows prerequisites: [official guide](https://v2.tauri.app/start/prerequisites/). Ensure `%USERPROFILE%\.cargo\bin` is on **PATH**.

### `cargo` not found in PowerShell

1. Run `cargo --version` in the same terminal.
2. For the current session:  
   `$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"`
3. Permanently: add `C:\Users\<you>\.cargo\bin` to user **Path** and restart the terminal.

---

## Quick start

Prebuilt **Windows x64** installers (MSI and NSIS) are on **[GitHub Releases](https://github.com/iac-iac-iac/ExoTikA/releases)**.

```bash
npm install
npm run tauri dev
```

Use the **native ExoTikA window** for PIN and keyring flows. Opening `http://localhost:1420` in a standalone browser does **not** expose Tauri APIs.

Production installer build:

```bash
npm run tauri build
```

Frontend quality:

```bash
npm run lint
npm run format:check
npm run typecheck
```

In `src-tauri`: `cargo fmt`, `cargo clippy`, `cargo check`.

---

## Data locations (Windows)

- **SQLite DB:** `%LOCALAPPDATA%\com.exotika.desktop\exo.db` (Tauri identifier `com.exotika.desktop`).
- **Default backups:** `%LOCALAPPDATA%\com.exotika.desktop\backups\` (rotated `exo_backup_*.db`).

Optional backup folder can be set in **Data & backup** in the app. Avoid opening the DB with other tools while the app holds a lock unless you understand the risk.

---

## Contributing

We welcome **pull requests** and focused issues. Roadmap items are tracked by phase in [`docs/plan/`](docs/plan/README.md); picking a small scoped task from an open phase is the fastest way to help. Please read [`CONTRIBUTING.md`](CONTRIBUTING.md) (branching, CI expectations, no secrets in commits). If you plan a larger change, open an issue first so we can align on scope.

<table><tr><td>

**Ways to help:** bug fixes, docs (EN/RU), tests, UX polish, and features that match the spec phases. MIT licensed — contributions are expected to follow the same license.

</td></tr></table>

---

## Security

- **OpenRouter** and other secrets are **not** stored in the repo; configure the app and OS secure storage.
- Do not commit `.env`, `.tauri/*.key`, or database dumps with personal data.

---

## License

Released under the **MIT License** — see [LICENSE](LICENSE).
