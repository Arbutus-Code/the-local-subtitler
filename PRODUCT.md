# Product context — inferred from the explicit brief

## Product
The Local Subtitler is a private, browser-only subtitle converter for people who cannot or should not upload media-adjacent text to a cloud service. Initial surface: a single-page conversion tool hosted as a static GitHub Pages site.

## Audience
Government employees, contractors, researchers, accessibility workers, media teams, and privacy-conscious users working on locked-down machines. They may have strict browsing policies, intermittent network access, or a need to explain exactly what the software does.

## Primary job to be done
Convert a subtitle file or pasted subtitle text locally, inspect the result, understand anything malformed or lost, then copy or download a usable output file. Supported input and output formats are SRT, WebVTT, SBV, TTML/DFXP, ASS, and SSA behind a tested shared cue model. The interface also supports format detection, manual override, cue time shifting, conservative source cleanup, edited source/output download, and a Studio workflow for structured cue inspection, table editing, and timeline timing adjustment. Inspection remains available in either workflow, and source/output/Studio edits can be reset to the most recently opened or pasted clean source. The core preserves speaker, alignment, and important same-format document metadata where the target format can represent it, while continuing to report remaining feature loss explicitly.

## Product principles
- Local by architecture, not by slogan: no upload path, analytics, cookies, accounts, external fonts, or CDN calls.
- Trust is visible: conversion warnings and feature-loss reporting are part of the interface, not hidden in logs.
- Precision over novelty: the workspace is an Operate surface; distinctive craft must never slow scanning or conversion.
- Plain-language confidence: the user should know what happened, what to do next, and what remains unsupported.
- Auditable by design: small dependency surface, reproducible locked builds, tests, fixtures, and open licensing.

## Design direction
Use Impeccable to avoid generic AI-dashboard styling. The intended feel juxtaposes an industrial recording studio, accessibility-first clarity, and the transformation of fluid speech rhythms into structured text: warm control-room paper and ink outside the workspace, matte metal and phosphor-like accents inside it, measured spacing, strong typographic hierarchy, crisp tactile controls, waveform-to-grid motifs, and visible state. It should feel like a carefully engineered captioning console—not a consumer file converter, SaaS dashboard, or decorative music product.

## Explicit constraints and assumptions
- Static hosting on GitHub Pages.
- React, TypeScript, Vite, and a Rust/WebAssembly conversion core.
- Apache-2.0.
- No backend. Conversion must continue after network access is disabled once the page has loaded.
- The implementation should remain small enough to audit completely while supporting additional formats through explicit feature-loss reporting.
