# Канал обновлений Tauri (ExoTikA)

## Текущее состояние (фаза 6)

- Подключён плагин **`tauri-plugin-updater`** с проверкой подписи **minisign** (см. [документацию Tauri](https://v2.tauri.app/plugin/updater/)).
- В `tauri.conf.json` для сборки по умолчанию задано **`bundle.createUpdaterArtifacts: false`**, чтобы `tauri build` завершался без `TAURI_SIGNING_PRIVATE_KEY` (артефакты подписи для updater не генерируются). Для публикуемого канала обновлений верните **`true`** и настройте подпись (см. ниже).
- В `tauri.conf.json` задан **публичный** ключ (pubkey) и список `endpoints`. Для dev по умолчанию используется endpoint, возвращающий **204 No Content** (динамический сервер = «нет обновления»), чтобы кнопка «Проверить обновления» не падала на отсутствии релиза.
- **Приватный** ключ для подписи артефактов хранится локально (например `src-tauri/.tauri/exo-dev.key`), в репозиторий не коммитится. Для CI/релиза: переменные `TAURI_SIGNING_PRIVATE_KEY` / `TAURI_SIGNING_PRIVATE_KEY_PATH`.

## Как включить «настоящие» обновления

1. Сгенерировать ключи: `npm run tauri signer generate -w <path>`.
2. Вставить содержимое **`.pub`** в `tauri.conf.json` → `plugins.updater.pubkey`.
3. Публиковать JSON по [формату Tauri](https://v2.tauri.app/plugin/updater/) (статический `latest.json` или динамический сервер).
4. Поменять `endpoints` на URL вашего канала (`{{target}}`, `{{arch}}`, `{{current_version}}` по необходимости).
5. Собирать с `bundle.createUpdaterArtifacts: true` и подписывать артефакты (`.sig` в JSON).

## Поведение установки на Windows

- В конфиге задано `windows.installMode: "passive"` — тихий прогресс установщика.
- Отложенная установка до следующего запуска задаётся UX в приложении; флаги `obs.update_auto_install` и `obs.update_defer_to_next_launch` сохраняют предпочтения пользователя для будущей привязки к `downloadAndInstall` / перезапуску (`@tauri-apps/plugin-process` уже в зависимостях UI).

## Проверка подписи

Неподписанный или подделанный пакет будет отклонён плагином — это ожидаемое поведение DoD фазы 6.
