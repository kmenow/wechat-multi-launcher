
# Repository Guidelines

## Project Structure & Module Organization
- Frontend (React + TypeScript): `src/` (entry: `src/App.tsx`).
- Backend (Tauri + Rust): `src-tauri/src/` (entry: `src-tauri/src/lib.rs`).
  - Windows-specific logic: `src-tauri/src/windows/` (e.g., `multi.rs`, `paths.rs`).
- Native bridge sources: `src-tauri/mmkv-bridge/`.
- App assets/icons: `src-tauri/icons/`.
- Runtime cache and snapshots: `cache/<wxid>/`.

## Build, Test, and Development Commands
- Install deps: `npm install`
- Run full app (Tauri dev): `npm run tauri`
- Frontend only (Vite): `npm run dev`
- Build frontend: `npm run build`; Preview: `npm run preview`
- Rust quick check (optional): `cd src-tauri && cargo check`

## Coding Style & Naming Conventions
- TypeScript/React
  - 2-space indentation, trailing commas where appropriate.
  - Components: PascalCase; variables/functions: camelCase; constants: UPPER_SNAKE_CASE.
  - Keep React components small and typed; prefer `useCallback/useMemo` when needed.
- Rust
  - Follow `rustfmt` defaults; modules/fields use snake_case.
  - Prefer explicit error types; avoid `unwrap()` in user paths.
- Paths & files
  - Keep frontend in `src/` and backend in `src-tauri/src/`; avoid cross‑layer imports.

## Testing Guidelines
- No formal test suite is present.
- Add focused unit tests when introducing non-trivial logic (Rust: `cargo test` in `src-tauri`; TS: colocate tests under `src/` if added).
- Manual QA flows:
  - Start app via `npm run tauri`.
  - Verify account list from `cache/`; validate “离线多开/清理配置” flows on Windows.

## Commit & Pull Request Guidelines
- Commits: concise, imperative subject; group related changes; reference issues (e.g., `fix: prevent 1224 copy error`).
- PRs: include purpose, scope, screenshots/logs for UI/Windows flows, and steps to validate.
- Keep patches minimal and scoped; avoid unrelated refactors.

## Security & Configuration Tips
- Windows-specific features interact with processes, registry, and MMKV files; run with appropriate privileges during development.
- Be cautious when modifying handle/registry code (`src-tauri/src/windows/`); add logs under debug builds only.

## Agent-Specific Instructions
- Use minimal, surgical patches (`apply_patch`); do not rewrite files unless necessary.
- Preserve existing styles; do not introduce new toolchains without discussion.
- Always leverage Context7 tools for code generation, setup/configuration steps, or library/API documentation lookups.
- Respond to user prompts in Chinese unless explicitly instructed otherwise.
