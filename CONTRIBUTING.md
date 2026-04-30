# Contributing

Short guide for a small/pet project; extend as the team grows.

## Workflow

1. Open an issue or discuss the change before large refactors.
2. Branch from `main`, keep commits focused.
3. Open a pull request; CI must pass (lint, format check, typecheck, Rust checks, Tauri build).
4. Prefer changes that map to an open phase in [`docs/plan/`](docs/plan/README.md).

## Local setup

See the root readme: [`README.md`](README.md) (English) or [`README.ru.md`](README.ru.md) (Russian) for `npm install`, `npm run tauri dev`, and quality commands.

## Style

- TypeScript/React: ESLint + Prettier (root configs).
- Rust (`src-tauri`): `cargo fmt`, `cargo clippy`.

## Security

Do not commit secrets or API keys. Follow the product spec for where credentials belong (OS secure storage in later phases).
