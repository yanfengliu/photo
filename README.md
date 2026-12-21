# Photo

A catalog-based, non-destructive photo organiser and raw developer for macOS and Windows, written in Rust. Its workflow is the one Lightroom Classic users already know: a Library module to import, organise and cull, and a Develop module to edit, with every edit stored as parameters and the original file never touched.

Photo is an independent project. It is not affiliated with Adobe, uses none of Adobe's code, artwork or names, and does not aim for pixel-identical output: slider names, ranges and `crs:` XMP values follow shared conventions, while the rendering math is its own and is documented with its real sources.

> Photo 0.3.13 is under development. You can open a single RAW, adjust a photo or a selection, and export a finished file. The RAW workflow has been exercised with synthetic DNGs and [public Sony A7R V samples](https://raw.pixls.us/). See the [changelog](docs/changelog.md) for compatibility notes.

## Feature overview

| Area | State at 0.3.13 |
| --- | --- |
| Library module: import, grid, 1:1 loupe, Auto Advance, compare, survey, filter bar, catalog, folders, collections and smart collections, keywords, metadata, Quick Develop, undo | Working |
| Develop module: Basic, Tone Curve, Color Mixer, Color Grading, Detail, Lens Corrections, Transform, Effects and Calibration panels; crop and straighten, healing, linear, radial and brush masks; before and after, clipping, history, snapshots, presets, copy and paste | Working |
| Export: JPEG, PNG and TIFF, resizing, colour space, name templates, output sharpening, metadata choices, a text watermark, export presets | Working, reviewed by one model |
| Catalog (SQLite) and XMP sidecars | Working, reviewed by two models |
| Agent harness (`photo --harness`, `harnessctl`): drives the real app headlessly and measures what it shows | Working; see [the guide](docs/guides/agent-harness.md) |

## Editing a RAW photo

1. Drop a file onto Photo, choose **Open…** or press **⌘O** on macOS or **Ctrl+O** on Windows. Photo adds the file in place and switches to Develop. Reopening an existing original returns to its catalog edit, even if a filter hid the photo. If the file has been replaced, Open also refreshes its camera details on the original and virtual copies. Your ratings, captions, keywords and edits stay in the catalog. Use **Import** for a folder.
2. In **Basic**, start with white balance and Exposure. On Sony A7R V Medium and Small RAWs, **As Shot** keeps the recorded colours. Photo reads the camera’s white levels for Temperature, Tint and the picker, using daylight as a fallback. Positive **Brilliance** lifts dark areas, holds back bright ones and adds local contrast near middle grey. Negative values reverse the effect. **Auto Tone** keeps Brilliance and Contrast. Adjust Highlights, Shadows, Whites, Blacks, Vibrance and Saturation separately. Double-click a slider to reset it. One Undo restores its previous value.
3. Open **Lens Corrections**. On supported Sony ARWs, try **Camera estimate** to set Distortion from that shot’s lens data. Check the grid and fine-tune the slider. If the button is dimmed, the slider already matches or the file has no reliable estimate. You can also choose **Guide…**. Mark the ends and middle of a long edge that should be straight, in order, following its curve. Choose an edge away from the centre. Drag the points to refine them and click **Fit line**. Use **Trim edges** if you want to crop away stretched borders. In the guide, **Done** records the whole correction in one step and **Esc** discards it. Use Transform for converging lines. A complex curve can still bend at the corners, especially on an ultra-wide lens. Check the edges before copying the setting to another focal length.
4. In **Detail**, choose **Inspect 1:1** or click the subject to zoom in. Choose **Auto Denoise**. Photo estimates luminance and colour noise on the decoded original and sets the two strengths. Adjust them to taste while checking fine detail. You can keep moving a slider while Photo works. Each new adjustment cancels the older preview. **Fit photo** returns to the full view. In the Library, **Quick Develop** can measure each selected photo separately. You can cancel the batch before it applies. If you move or replace a source while the batch runs, Photo skips its stale measurement.
5. Choose **Export…** for a finished JPEG, PNG or TIFF. Photo automatically tries progressive JPEG at your chosen quality and saves the smaller file. This extra step preserves the same decoded pixels and can add a few seconds. Very large images (over roughly 134 megapixels) skip the optimization to limit memory use. Use 16-bit TIFF or PNG to retain more precision for further editing.

**Compatibility.** Photo reads older catalog edits, history, presets, snapshots and sidecars with Brilliance at zero. Edits saved since 0.3.4 use settings format 2. Older builds cannot edit those settings. Photo keeps Brilliance in its own XMP data. Other editors may only read the shared controls.

## Saving edits with a RAW

Photo saves adjustments in the catalog as you work. To carry the current edit to another catalog, click **XMP…** or press **⌘S** on macOS or **Ctrl+S** on Windows. In Grid this acts on the selection. In Develop and other Library views it acts on the active photo. Virtual copies stay in the catalog.

- Choose **Save from Photo**, check the paths and click **Save XMP**. Keep `DSC0001.ARW` and `DSC0001.xmp` together when copying them. Opening the RAW in a new catalog picks up the sidecar. JPEG and other rendered files use names like `DSC0001.jpg.xmp`. A save updates matching fields in an existing sidecar. Back it up first if you need its previous values. Undo cannot restore files already written.
- For a photo already in the catalog, choose **Read into Photo** and **Read XMP**. A missing sidecar leaves the photo alone. Missing stars, flags, labels, descriptive text and keywords in a sidecar clear those catalog fields. Use **⌘Z** or **Ctrl+Z** in the same session to undo a read.
- Photo reads its own complete settings first, including Brilliance, lens adjustments and noise reduction. Without those settings it can read supported Camera Raw sliders over the starting values for that file type. A Lightroom edit can look different here. The sidecar carries the current edit only. Keep your catalog for history, virtual copies, snapshots and collections.

## Culling a shoot

1. Select a photo and press **E** for Loupe. Click the part you want to check, or press **Z** for a centred 1:1 view. Wait for the dimensions next to **1:1** before judging sharpness. The ordinary preview stays visible while the original loads. If the original is offline, the status line says full resolution is unavailable.
2. Drag the photo to pan. Click or drag in the Navigator to jump to another detail. Move between frames with the arrow keys to check the same relative position. Press **Space** to return to Fit or Fill.
3. Turn on **Auto Advance** in Grid or Loupe. Pick with **P**, reject with **X**, clear a flag with **U**, set stars with **0–5**, or toggle a colour with **6–9**. Photo moves to the next frame in the order you saw before the mark. Hold **Shift** with one of those keys to reverse Auto Advance for that press. It starts off each session. Rating a batch in Grid keeps the batch selected.

## Where your data lives

Run from a checkout of this repository, Photo keeps its catalog and previews in a `catalog/` folder at the repository root and exports in `edited/`, both visible and both ignored by git. Run from anywhere else, it keeps them in `Photo/` under your Pictures folder. Photo never writes to your original files; it writes XMP sidecars beside them only when you ask it to.

## Prerequisites

- Rust 1.95 (pinned in `rust-toolchain.toml`).
- A GPU with Metal, DX12 or Vulkan support (required by wgpu).

## Build, run, test

```sh
cargo run --release                      # launch the app (recommended: fast previews)
cargo run --release -- path/to/photo.dng # launch with that photo imported and open
cargo build                              # debug build; dependencies and the pixel-math crates are optimized even in debug
cargo build --release                    # optimized build with thin LTO
```

On Windows, double-click `target\release\photo.exe` to open Photo without a terminal. The debug build keeps its console for diagnostics.

No photos at hand? `cargo run -p photo-testkit --example write_fixtures` writes a small folder of synthetic ones (JPEG, a RAW DNG, PNG, 16-bit TIFF) under the system temporary directory and prints where.

The four gates every change must pass:

```sh
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
cargo build
```

They cover the whole workspace: the root manifest lists every crate in `default-members`.

## Project structure

```
src/main.rs          Entry point: finds the stores and launches the UI or the harness
src/repo.rs          Where Photo keeps its data (the only code that decides a location)
src/launch.rs        Opening a photo named on the command line
src/harness/         The agent harness: the real app without a window, driven over JSON lines
src/bin/harnessctl.rs  The harness's command-line client
crates/
  core/              photo-core: shared data types and colour-space constants
  color/             photo-color: per-pixel colour science
  imaging/           photo-imaging: buffers, geometry, filters, masks, healing
  develop/           photo-develop: the one pipeline from settings to pixels
  decode/            photo-decode: raster and RAW files to linear images, metadata
  catalog/           photo-catalog: the SQLite catalog
  xmp/               photo-xmp: XMP sidecars
  export/            photo-export: render and write files
  engine/            photo-engine: the application without a UI
  ui/                photo-ui: egui views and the headless harness
  testkit/           photo-testkit: synthetic test fixtures
docs/
  architecture/      ARCHITECTURE.md, decisions.md, drift-log.md
  guides/            agent-harness.md: driving the app from a script and reading what it measures
  work/              one numbered folder per piece of work: plan, design, review rounds
  policies/          local-rules.md: the owner's rules specific to this repository
  learning/          lessons.md, lessons-evidence.md, gate-proofs.md
  debugging/         template.md
  changelog.md       One entry per version
```

Which crate may depend on which is the architecture; the table is in [docs/architecture/ARCHITECTURE.md](docs/architecture/ARCHITECTURE.md).

## Public surface

- `photo` — the application binary. `photo PATH` opens that photo; `photo --harness[=PORT]` runs it without a window for an agent to drive.
- `harnessctl` — the harness's client: one command per call, or a script of them.
- The crates under `crates/` are internal to this workspace. Their Rust types and doc comments are the API reference; `cargo doc --no-deps --open` renders them.

## Third-party licences

RAW decoding uses [rawler](https://github.com/dnglab/dnglab) (LGPL-2.1). Everything else in the dependency tree is under permissive licences.
