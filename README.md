# The Local Subtitler

A private, browser-only subtitle conversion console. It converts **SRT, WebVTT, SBV, TTML/DFXP, ASS, and SSA** locally with a small Rust/WebAssembly core, visible conversion warnings, format detection, time shifting, and no upload path.

## Why this exists

Many web subtitle converters either upload files to a server, load advertising/analytics scripts, or hide conversion loss. Local conversion is useful for offline work, locked-down networks, privacy-conscious workflows, and unpublished media projects.

The Local Subtitler is designed around a stronger claim:

> After the static application loads, conversion continues to work with the network disabled.

There is no backend, upload endpoint, account system, analytics beacon, cookie banner, external font service, or runtime CDN dependency.

## Current support

| Format | Input | Output | Important compatibility notes |
| --- | --- | --- | --- |
| SRT | Implemented | Implemented | Numbered cues, comma timestamps, basic `b`/`i`/`u` markup, malformed-cue recovery |
| WebVTT | Implemented | Implemented | `WEBVTT` parsing, cue identifiers, entity handling, basic `b`/`i`/`u` markup, voice/speaker annotations, cue settings, alignment, and same-format preservation of header metadata plus `NOTE`/`STYLE`/`REGION` blocks |
| SBV | Implemented | Implemented | YouTube-style comma-separated timing lines; output is plain text, so markup is reported and removed |
| TTML/DFXP | Implemented | Implemented | Timed `<p>` elements, clock/offset times, `<br/>`, entities, simple bold/italic/underline spans, agent/speaker identity, text alignment, and same-format preservation of root/head style and region metadata |
| ASS | Implemented | Implemented | `Dialogue` events, `Format` field mapping, `\N` breaks, speaker and alignment translation, simple bold/italic/underline override tags, and same-format preservation of script info, style tables, layer/style/margin/effect fields |
| SSA | Implemented | Implemented | Legacy v4 event shape is accepted and can be generated explicitly |

The converter deliberately reports feature loss instead of pretending subtitle formats are perfectly interchangeable. Cue identifiers are currently preserved only when the target is WebVTT. Speaker identity and horizontal alignment translate among WebVTT, TTML, and ASS/SSA where those formats can represent them. ASS/SSA output uses centisecond precision, so millisecond timings may be rounded and reported. Same-format normalization now carries important document metadata forward, but this is not yet full opaque round-trip fidelity: unknown ASS sections, custom event ordering, complex inline override tags, span-level TTML styling, WebVTT classes/ruby/inline voice spans, and detailed positioning semantics can still be simplified or dropped with a report.

The interface also includes:

- structural input format detection with manual override
- explicit target selection, including same-format normalization
- cue time shifting with values such as `+1.5s`, `-250ms`, or `+00:01.5`
- editable source and output text
- copy/download of the edited source without converting it
- conservative source cleanup for line endings, trailing whitespace, null bytes, and repeated blank lines
- malformed-block recovery and warnings for overlaps, ordering, missing cue text, and unbalanced simple markup
- explicit Convert and Studio workflows for fast conversion versus deeper inspection/editing
- inspection-only validation mode with a cue timing table in either Convert or Studio
- Studio cue editing for start/end timestamps, cue text, speaker identity, horizontal alignment, split/merge/insert/duplicate/delete operations, and undo/redo for structural operations
- a Studio cue timeline with overlapping-lane visualization, drag-to-move, drag-edge resizing, zoom, and keyboard nudging
- millisecond-precision serialization that preserves supported conversion metadata while editing
- conservative timing repair for overlapping cues, cue order normalization, and output renumbering
- reset of source, output, and Studio edits back to the most recently opened or pasted clean source while preserving conversion settings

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
    ├── format detection
    ├── SRT, WebVTT, SBV, TTML/DFXP, ASS, and SSA parsers
    ├── normalized cue and document metadata model
    ├── format-specific serializers
    ├── cue time shifting
    └── malformed-input and feature-loss reporting
```

The production WASM artifact is intentionally small for a local parser core: roughly **279 KB uncompressed / 121 KB gzipped** in the current multi-format build.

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

Known-good SRT and WebVTT fixtures live in `fixtures/` and come from the Apache-2.0 `subtitle-rs/subtitler` examples; the SBV, TTML, and ASS fixtures are small project-authored fixtures covering the shared cue features.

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
