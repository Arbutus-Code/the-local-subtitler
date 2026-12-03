# AGENTS.md

## Verification

- `pnpm verify` is the full local quality gate: Rust tests, WASM boundary tests, TypeScript, Vitest, production build, and offline browser E2E.
- `.github/workflows/pages.yml` is intentionally deployment-only for rapid iteration. Do not assume CI ran the local test suites.
- Before pushing behavior changes, run `pnpm verify` locally.

## Toolchain and dependency freshness

- Current toolchain target: Node.js 26, pnpm 12, Rust stable, wasm-pack 0.15.1.
- Keep GitHub Actions on current stable major versions.
- Keep npm and Cargo dependencies current. Check `pnpm outdated` and the crates index when doing maintenance.
- Prefer dependency versions that have been published for at least seven days unless the user explicitly accepts a fresher release.

## Local ports

- Use the project's intentionally unusual strict ports: dev `46713`, preview `46714`, and browser E2E `46715`.
- Do not change these to common development ports. Service workers are origin-scoped, so a PWA registered on a reused localhost port can interfere with unrelated apps tested later on that port.

## Deployment

- GitHub Pages source is `GitHub Actions`, not a branch.
- The Pages workflow builds once with `BASE_PATH=/<repository-name>/`, caches wasm-pack and Rust packaging artifacts, uploads `dist/`, and deploys it.
