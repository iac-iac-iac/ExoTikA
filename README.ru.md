<div align="center">

[![GitHub release](https://img.shields.io/github/v/release/iac-iac-iac/ExoTikA?label=release)](https://github.com/iac-iac-iac/ExoTikA/releases)
[![CI](https://github.com/iac-iac-iac/ExoTikA/actions/workflows/ci.yml/badge.svg)](https://github.com/iac-iac-iac/ExoTikA/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Tauri](https://img.shields.io/badge/Tauri-2-FFC131?logo=tauri)](https://v2.tauri.app)
[![React](https://img.shields.io/badge/React-19-61DAFB?logo=react&logoColor=black)](https://react.dev)
[![Rust](https://img.shields.io/badge/Rust-stable-dea584?logo=rust&logoColor=white)](https://www.rust-lang.org)
[![Platform](https://img.shields.io/badge/Platform-Windows-0078D6?logo=windows)](https://github.com/iac-iac-iac/ExoTikA/releases)

**Languages / языки:** [English](README.md) | **Русский**

---

</div>

![ExoTikA](assets/readme-banner.png)

---

## О проекте

**ExoTikA** — **локальный ИИ-компаньон** для **Windows**: чат с памятью, онбординг (пароль, PIN, восстановление), доступ к моделям через **OpenRouter**. Имя npm-пакета в репозитории — `exo`; отображаемое имя продукта — **ExoTikA**.

Спецификация и дорожная карта по фазам — в [`docs/`](docs/), в том числе [`docs/personal-ai-companion-spec.md`](docs/personal-ai-companion-spec.md) и [`docs/plan/README.md`](docs/plan/README.md).

---

## Возможности (текущее состояние)

- **Десктоп:** **Tauri 2** (Rust) и **React 19** (TypeScript, Vite).
- **Аутентификация и блокировка:** пароль, секретный вопрос, PIN, ключ восстановления, автоблокировка; секреты — **Windows Credential Manager** ([`docs/security/auth-threat-model.md`](docs/security/auth-threat-model.md)).
- **Чат:** **OpenRouter**, ключ в keyring, модель и пресет тона, учёт токенов и стоимости ([`docs/plan/phase-03-chat.md`](docs/plan/phase-03-chat.md)).
- **Память и заметки:** локальная **SQLite**, извлечение фактов, подсказки к сохранению, «дворец памяти» ([`docs/plan/phase-04-memory.md`](docs/plan/phase-04-memory.md)).
- **Локализация:** RU и EN ([`docs/adr/adr-0003-i18n-ru-en.md`](docs/adr/adr-0003-i18n-ru-en.md)).

Релизный контур: [`docs/plan/phase-07-release.md`](docs/plan/phase-07-release.md).

---

## Структура репозитория

| Путь                 | Назначение                                    |
| -------------------- | --------------------------------------------- |
| `src/`               | React UI, вызовы Tauri.                       |
| `src-tauri/`         | Команды, SQLite, auth, LLM, память, миграции. |
| `src-tauri/icons/`   | Иконки для сборок.                            |
| `assets/`            | Баннер README и статика.                      |
| `src-tauri/prompts/` | Шаблоны промптов.                             |
| `docs/`              | Спецификация, фазы, ADR.                      |

---

## Требования

- **ОС:** Windows 10 22H2 и новее (MVP).
- **Node.js:** LTS (рекомендуется 22.x), **npm**.
- **Rust:** stable; сборка Tauri на Windows — [prerequisites](https://v2.tauri.app/start/prerequisites/). В **PATH** должен быть `%USERPROFILE%\.cargo\bin`.

### Если не находится `cargo`

1. `cargo --version` в том же терминале.
2. Временно: `$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"`
3. Постоянно: добавить `C:\Users\<пользователь>\.cargo\bin` в **Path**.

---

## Быстрый старт

Готовые установщики **Windows x64** (MSI и NSIS) — в разделе **[GitHub Releases](https://github.com/iac-iac-iac/ExoTikA/releases)**.

```bash
npm install
npm run tauri dev
```

Используйте **нативное окно** приложения для PIN и keyring. Страница `http://localhost:1420` в браузере без Tauri API полноценной работы не даст.

Сборка установщика:

```bash
npm run tauri build
```

Проверки frontend:

```bash
npm run lint
npm run format:check
npm run typecheck
```

В `src-tauri`: `cargo fmt`, `cargo clippy`, `cargo check`.

---

## Данные на Windows

- **База:** `%LOCALAPPDATA%\com.exotika.desktop\exo.db` (`com.exotika.desktop`).
- **Бэкапы по умолчанию:** `%LOCALAPPDATA%\com.exotika.desktop\backups\`.

Дополнительная папка бэкапа — в UI «Данные и бэкап». Не открывайте БД параллельно с приложением без понимания блокировок.

---

## Участие в разработке

Мы рады **pull request’ам** и понятным issue. Задачи по смыслу привязаны к фазам в [`docs/plan/`](docs/plan/README.md); небольшой scoped PR по открытой фазе — самый быстрый способ помочь. Прочитайте [`CONTRIBUTING.md`](CONTRIBUTING.md): ветвление, прохождение CI, запрет секретов в коммитах. Крупные изменения лучше сначала обсудить в issue.

<table><tr><td>

**Чем помочь:** исправления багов, документация (EN/RU), тесты, UX, фичи в рамках спека и фаз. Лицензия MIT — вклад ожидается под той же лицензией.

</td></tr></table>

---

## Безопасность

- Ключ **OpenRouter** и прочие секреты в репозитории не хранятся.
- Не коммитьте `.env`, `.tauri/*.key`, дампы БД с личными данными.

---

## Лицензия

**MIT** — см. [LICENSE](LICENSE).
