# ExoTikA

Локальный ИИ-компаньон для Windows: чат с памятью, онбординг с PIN и восстановлением, интеграция с **OpenRouter**. Пользовательское имя продукта — **ExoTikA**; имя npm-пакета в репозитории — `exo`.

Документация по проекту собрана в каталоге [`docs/`](docs/): спецификация, пофазный план, модель угроз аутентификации, схема данных.

<!-- После скриншота основного окна добавьте assets/readme-banner.png и раскомментируйте строку ниже. -->
<!-- ![ExoTikA — главное окно](assets/readme-banner.png) -->

## Возможности (текущее состояние)

- **Десктопное приложение** на базе **Tauri 2** (Rust) и **React 19** (TypeScript, Vite).
- **Аутентификация и блокировка:** полный пароль, секретный вопрос, PIN, ключ восстановления, автоблокировка по таймауту и при скрытии окна; чувствительные значения через **Windows Credential Manager** (см. [`docs/security/auth-threat-model.md`](docs/security/auth-threat-model.md)).
- **Чат:** запросы к моделям через **OpenRouter**, хранение ключа в keyring, выбор модели и пресета тона, учёт токенов и оценка стоимости ([`docs/plan/phase-03-chat.md`](docs/plan/phase-03-chat.md)).
- **Память и заметки:** локальная **SQLite**-база, извлечение фактов, подсказки к сохранению, иерархия «дворца памяти» (план и детали — [`docs/plan/phase-04-memory.md`](docs/plan/phase-04-memory.md)).
- **Локализация:** русский и английский (i18n), см. ADR [`docs/adr/adr-0003-i18n-ru-en.md`](docs/adr/adr-0003-i18n-ru-en.md).

Полный дорожный план: [`docs/plan/README.md`](docs/plan/README.md). Релизный контур (юридические документы, витрины, подпись сборок): [`docs/plan/phase-07-release.md`](docs/plan/phase-07-release.md).

## Структура репозитория

| Путь | Назначение |
|------|------------|
| `src/` | Интерфейс: React, маршрутизация экранов, вызовы Tauri API. |
| `src-tauri/` | Нативная логика: команды Tauri, SQLite, auth, LLM, память, миграции. |
| `src-tauri/prompts/` | Шаблоны промптов (например, экстрактор фактов). |
| `docs/` | Спецификация, фазы, план, ADR, операционные заметки. |
| `docs/branding/` | Материалы для визуального оформления (промпт для иконки и т.д.). |
| `docs/ops/` | Операции: канал обновлений, публикация на GitHub. |
| `assets/` | Статика для витрины (баннер README, исходник иконки до прогона `tauri icon`). |

## Требования

- **ОС:** Windows 10 22H2 или новее (целевая платформа MVP).
- **Node.js:** LTS (рекомендуется 22.x), **npm** (в репозитории зафиксирован `package-lock.json`).
- **Rust:** stable; инструменты сборки **Tauri** на Windows — [официальные prerequisites](https://v2.tauri.app/start/prerequisites/). Каталог `%USERPROFILE%\.cargo\bin` должен быть в **PATH**.

### Если не находится `cargo` в PowerShell

1. Проверка: `cargo --version` в том же терминале.
2. Временно для сессии:  
   `$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"`
3. Постоянно: добавить `C:\Users\<пользователь>\.cargo\bin` в переменную среды **Path** пользователя и перезапустить терминал.

## Быстрый старт

```bash
npm install
npm run tauri dev
```

Открывается **нативное окно** приложения; PIN и команды keyring нужно вводить именно там. Страница `http://localhost:1420` в обычном браузере **не** подходит для полного функционала: API Tauri в этом режиме недоступны.

Сборка установочного артефакта:

```bash
npm run tauri build
```

Проверки качества (frontend):

```bash
npm run lint
npm run format:check
npm run typecheck
```

В каталоге `src-tauri` при разработке полезны: `cargo fmt`, `cargo clippy`, `cargo check`.

## Где хранятся данные на Windows

- **База SQLite:** `%LOCALAPPDATA%\com.exotika.desktop\exo.db` (идентификатор приложения в Tauri: `com.exotika.desktop`).
- **Резервные копии по умолчанию:** `%LOCALAPPDATA%\com.exotika.desktop\backups\` (файлы вида `exo_backup_*.db`, ротация).

Дополнительную папку бэкапа можно задать в интерфейсе раздела «Данные и бэкап». Не открывайте файл БД сторонними программами одновременно с работающим приложением, если не учитываете риск блокировок.

## Иконка и оформление витрины

Промпт для генерации иконки в **Nano Banana Pro** (размеры, формат PNG 1024×1024, пайплайн `tauri icon`): [`docs/branding/icon-prompt-nano-banana-pro.md`](docs/branding/icon-prompt-nano-banana-pro.md).

Чеклист публикации на GitHub: [`docs/ops/github-repository.md`](docs/ops/github-repository.md).

## Безопасность и секреты

- Ключ **OpenRouter** и прочие секреты не хранятся в репозитории; задаются через приложение и OS keyring.
- Не коммитьте `.env`, `.tauri/*.key`, экспорты базы с личными данными.

## Лицензия

Проект распространяется под лицензией **MIT**; текст в файле [LICENSE](LICENSE).

---

## Для страницы репозитория на GitHub (скопировать)

**Description (краткое описание):**

```text
Локальный ИИ-компаньон для Windows: Tauri 2, React, SQLite, чат через OpenRouter, память и приватность.
```

**Topics (темы):**

```text
tauri
tauri-app
rust
react
typescript
vite
sqlite
openrouter
desktop-app
ai-chat
local-first
privacy
windows
i18n
```

**About — Website:** оставьте пустым или укажите страницу релизов после первой публикации: `https://github.com/<организация-или-пользователь>/ExoTikA/releases`

**Social preview:** после с баннером `assets/readme-banner.png` загрузите то же изображение в настройках репозитория (Settings — General — Social image), чтобы карточка ссылки выглядела аккуратно в мессенджерах и соцсетях.
