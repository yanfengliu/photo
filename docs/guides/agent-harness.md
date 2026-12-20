# Agent harness guide

`photo --harness` drives `PhotoApp` offscreen over localhost JSON lines via `harnessctl`. Protocol, commands, and CLI flags live in `src/harness/` (`protocol.rs`, `driver.rs`) and `src/bin/harnessctl.rs`; this guide covers only statistics semantics, workflow, and gotchas.

## Setup and fixtures

- Build once (`cargo build --release`), start `./target/release/photo --harness=0 [path]`, drive with `harnessctl <cmd> [json]` or `harnessctl script <file.jsonl>`, and stop with `harnessctl quit`.
- Storage is sandboxed under `tmp/harness-runs/<run-id>/storage/` by default (`--harness-real-storage` is read-only inspection only).
- XMP save tests must copy a disposable RAW into `<run-dir>` and `open` that copy; the driver blocks sidecar writes outside `<run-dir>` even under real storage.
- Reference RAWs + owner XMPs live in gitignored `test_photos/`. Synthesize fixtures with `cargo run -p photo-testkit --example write_fixtures -- 1500` (synthetic DNG opens ~1 stop bright).

## Reading image statistics

Stats use 8-bit sRGB (0..255, alpha ignored, nearest-rank percentiles), Rec. 709 luma `Y' = 0.2126 R' + 0.7152 G' + 0.0722 B'` (64 four-level bins), and mean HSV saturation `(max - min) / max`.

- **`dump_render` vs `image_stats`:** `dump_render` measures full-res 8-bit sRGB output (not 16-bit export and not its scaled PNG), so `image_stats` on the saved PNG differs slightly from downscaling.
- **`dump_render` vs `screenshot`:** Judge photo tones via `dump_render` (`current` vs `original`), not `screenshot` (dark UI chrome dominates window stats). `dump_render current` includes uncommitted open-tool edits.
- **Clipping & crushing:** Single-channel `clip_high_fraction` under positive Exposure/Whites = color clipping (hue shift). Falling `p5` + rising `clip_low_fraction` under positive Shadows = crushing. `p99` near `max` with non-zero `clip_high_fraction` (or mass in bin 63) = highlight wall; regular empty bins = posterization.
- **Band & color coupling:** Highlights/Shadows moves must shift their own end (`p95`/`p99` or `p1`/`p5`) without moving `p50` (midtone leak violates `docs/policies/local-rules.md`). `mean_saturation` stays steady under Exposure/Contrast; channel-mean divergence on neutrals = color cast.
- **Diffs:** `compare_images` treats `max_abs_diff <= 2` as rounding noise (`differing_fraction` counts > 2-level pixel diffs).

## Improvement loop and findings

Anchor on a `test_photos/` fixture (`wait_idle`, `screenshot`, `dump_render`), iterate strictly through UI controls, and verify full-size PNG inspection and numbers agree. Record JSONL claims in `<run-dir>/findings.jsonl` (`schema_version: 1`, `id`, `title`, `severity`, `category`, `observed`, `expected`, `evidence`, `verification_status`, `next_action`), verify via `harnessctl script <run-dir>/session.jsonl`, and promote verified findings to TDD tests (tuning cites real references, never "Lightroom-style"). Stop after two clean passes.

## Gotchas

- Always `wait_idle` after `import_folder`, `open`, or edits; an ok response only confirms the gesture ran.
- `dump_render` blocks the session thread (first RAW render decodes; later ones reuse cache). App time advances only in 1/60 s frames between requests; `observe` ticks one frame and keeps the last 20 toasts in `toasts.recent`.
- No scroll command: off-screen controls return `unavailable`. Collapse upper Develop panels by clicking their `DisclosureTriangle` headers (`"Basic"`, `"Tone Curve"`).
- `open` reuses the running session (panels, view, undo stack persist). `key` fires shortcuts (`cmd` = Command on macOS, Ctrl on Windows); click + `type_text` types text. Control names match `observe` verbatim (`"Import…"` uses a real ellipsis).
- Relative paths: `image_stats`/`compare_images` resolve from `<run-dir>`; `open`/`import_folder` resolve from the repo root. Screenshots omit the pointer (`observe.pointer` reports it) and return `unavailable` without a GPU. Stale `session.json` makes `harnessctl` exit 2 (restart or pass `--run-dir`).
