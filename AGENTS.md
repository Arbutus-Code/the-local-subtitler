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

## Deployment

- GitHub Pages source is `GitHub Actions`, not a branch.
- The Pages workflow builds once with `BASE_PATH=/<repository-name>/`, caches wasm-pack and Rust packaging artifacts, uploads `dist/`, and deploys it.
