# The Local Subtitler

A private, browser-only subtitle conversion console. The first milestone converts **SRT ↔ WebVTT** locally with a small Rust/WebAssembly core, visible conversion warnings, and no upload path.

## Why this exists

Many web subtitle converters either upload files to a server, load advertising/analytics scripts, or hide conversion loss. That is a poor fit for government workstations, locked-down networks, accessibility teams, and anyone handling unpublished media.

The Local Subtitler is designed around a stronger claim:

> After the static application loads, conversion continues to work with the network disabled.

There is no backend, upload endpoint, account system, analytics beacon, cookie banner, external font service, or runtime CDN dependency.

## Current support

| Direction | Status | Notes |
| --- | --- | --- |
| SRT → VTT | Implemented | Converts timestamps, cue identifiers, line breaks, basic `b`/`i`/`u` formatting, malformed-cue recovery |
| VTT → SRT | Implemented | Numbers cues sequentially, converts timestamps, decodes common entities, reports dropped cue settings and WebVTT-only markup |
| Additional formats | Planned | SBV, TTML/DFXP, ASS/SSA are natural next steps behind the shared cue model |

The converter deliberately reports feature loss instead of pretending subtitle formats are perfectly interchangeable.

## Architecture

```text
Static browser application
├── React + TypeScript interface
│   ├── local file selection, drag-and-drop, paste input
│   ├── encoding detection for UTF-8, UTF-16, and Windows-1252
│   ├── conversion preview, warnings, copy, and download
│   └── no network use after application load
├── typed TypeScript WASM adapter
└── Rust conversion core compiled to WebAssembly
    ├── SubRip parser
    ├── WebVTT parser
    ├── normalized cue model
    ├── serializers
    └── malformed-input and feature-loss reporting
```

The production WASM artifact is intentionally small: roughly **72 KB uncompressed / 33 KB gzipped** in the first build.

## Offline PWA behavior

Production builds generate a versioned service worker that precaches the application shell, JavaScript, CSS, WASM, fonts, manifest, and icons. Navigations use the network when available and fall back to the cached shell offline; versioned static assets are served cache-first. This makes subsequent visits and conversion available without network access after the first successful production load.

## Trust and verification controls

- Rust unit tests for normal, malformed, adversarial, and known-good fixture inputs
- `wasm-pack test --node` coverage of the actual WASM export boundary
- TypeScript strict typechecking
- Vitest coverage for browser decoding helpers
- Locked JavaScript and Rust dependencies
- Apache-2.0 license
- Restrictive content security policy in `index.html`
- No third-party runtime resources
- GitHub Actions build and Pages deployment workflow

Known-good fixtures live in `fixtures/` and come from the Apache-2.0 `subtitle-rs/subtitler` examples.

## Local development

Prerequisites:

- Node.js 26+
- pnpm 12+
- Rust stable with the `wasm32-unknown-unknown` target
- `wasm-pack`

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-pack --locked
pnpm install
pnpm dev
```

Vite is pinned to unusual strict localhost ports so this PWA does not collide with other local applications that reuse common development ports: dev `46713`, preview `46714`, and browser E2E `46715`.

Useful commands:

```bash
pnpm dev          # build WASM and start Vite
pnpm test         # frontend unit tests
pnpm test:e2e     # production offline browser test (after pnpm build)
pnpm test:core    # native Rust tests + WASM boundary tests
pnpm typecheck    # strict TypeScript check
pnpm build        # production static build in dist/
pnpm verify       # full local verification suite
pnpm design:scan  # Impeccable static design scan
```

## Deployment

`.github/workflows/pages.yml` builds `dist/` and deploys it to GitHub Pages on pushes to `main`. The workflow is intentionally deployment-only at this stage so iteration stays fast; the verification commands above remain local quality gates. Because this is a project Pages site, the workflow builds with `BASE_PATH=/<repository-name>/`.

## Security and privacy notes

The application is static and locally scoped by design. It does not transmit subtitle content. Users can verify this by opening browser developer tools, disabling network access after load, and converting a file offline.

GitHub Pages is still the initial host, so the first page load necessarily trusts GitHub's static hosting. For stricter environments, the `dist/` directory can be copied to an approved intranet host or local static server.

## License

Apache-2.0. See `LICENSE`.
