# Формат crash / frontend error отчёта (MVP)

Отчёты пишутся в `%LOCALAPPDATA%\...\crash\` (см. `app_local_data_dir` / `data_paths.crashDir`).

## Общие правила

- Нет текста чата, памяти, тегов, API-ключей.  
- Строковые поля из стека/паники проходят через `redact_for_crash`: обрезка по длине (см. `src-tauri/src/obs/redaction.rs`).

## `rust_panic`

Файл: `panic-YYYYMMDDTHHMMSS.json`

``` json
{
  "kind": "rust_panic",
  "ts": "<RFC3339>",
  "appVersion": "<semver из сборки>",
  "redactedSummary": "<краткий текст паники, обрезанный>"
}
```

## `frontend_error`

Файл: `frontend-error-YYYYMMDDTHHMMSS.json`

``` json
{
  "kind": "frontend_error",
  "ts": "<RFC3339>",
  "appVersion": "<semver>",
  "message": "<redacted>",
  "source": "<redacted URL или путь, опционально>",
  "lineno": <number|null>,
  "colno": <number|null>,
  "stack": "<redacted, опционально>"
}
```

## Доставка

- **MVP:** только файлы на диске; пользователь может приложить файл в отчёт об ошибке.  
- **Prod (позже):** HTTPS endpoint + согласие в Privacy Policy; тело по-прежнему без PII по этой схеме.
