# Changelog

One entry per version, newest first. Versions through 0.2.10 belong to the previous app and are in git history before commit `94bd2cf`.

## 0.3.13 — 2026-12-20

JPEG exports now use progressive encoding when it saves space. Your quality setting, resolution, colour profile, metadata choices and existing presets stay the same. The extra step takes time and uses more memory. Very large images keep the original streaming encoder.

## 0.3.12 — 2026-12-20

Opening the Windows release of Photo now brings up just the editor, without an extra terminal window.

## 0.3.11 — 2026-12-20

Large JPEG exports can now encode one strip while rendering the next. Noise reduction uses one fewer working buffer. Your JPEG quality setting, colour profile, metadata and saved edits stay the same.

## 0.3.10 — 2026-12-12

Double-clicking a Develop slider resets it in one step. Undo restores the exact previous adjustment, including custom white balance. Resetting an unchanged slider keeps your history intact. Dragging back to the starting value restores the full-quality preview.

## 0.3.9 — 2026-12-12

In **Lens Corrections** or **Guide…**, click **Camera estimate** to try a Distortion value from the Sony ARW’s own lens measurements. Opening a photo leaves the correction alone. Photo offers a value only when the manual slider is a close fit. You can adjust the result, trim stretched edges and undo. The slider value travels with your existing edits.

## 0.3.8 — 2026-12-12

A custom white balance on a Sony A7R V Medium or Small ARW could turn grass pink. Temperature, Tint and the eyedropper now account for the balance the camera has already applied. As Shot keeps its previous appearance. Check any custom values you chose to compensate for the cast, including those from XMP. If usable capture levels are missing, Photo uses daylight as the starting point for these controls.

The first time you view a RAW with white balance set to anything other than As Shot, Photo rebuilds older Library previews in the background. Offline photos keep their last preview until the original is available.

## 0.3.7 — 2026-12-12

While you adjust an image, Photo can stop an outdated preview partway through a noise reduction pass. This applies to the whole photo and to local masks. Saved edits and denoise strengths stay the same.

## 0.3.6 — 2026-12-12

Use **XMP…** or **⌘S** on macOS and **Ctrl+S** on Windows to save a RAW edit beside the original or read a sidecar into the catalog. Review the paths before confirming. The Grid handles multiple originals together. Virtual copies stay in the catalog. You can undo a read during the session. Saving replaces matching fields and cannot be undone. Photo reports unreadable sidecars and skips writes to symbolic links.

## 0.3.5 — 2026-12-11

When a file changes on disk, open it again to update its camera details on the original and every virtual copy. This keeps Library filters and exports in step with the new file, including when the new image has no GPS data. Ratings, captions, keywords, edit history and sidecars stay intact. The check can be cancelled.

## 0.3.4 — 2026-12-11

Open a RAW file directly in Develop. Drop one file, click **Open…**, or press **⌘O** on macOS or **Ctrl+O** on Windows. The original stays in its folder. Opening the same path again restores the catalog edit.

- **Brilliance** balances dark and bright areas and changes local contrast. Find it under Basic in Develop and Quick Develop in the Library. Quick Develop also has Saturation.
- **Lens Corrections** adds a grid, three-point distortion fitting and **Trim edges**. Mark three points along a curved edge that should be straight, then fit and fine-tune the result.
- **Auto Denoise** estimates separate luminance and colour strengths, keeping your detail settings. Check the result with **Inspect 1:1**. Quick Develop measures each selected photo separately. Automatic batch adjustments show progress and can be cancelled.
- **Saved edits** now use format 2. Existing edits open with Brilliance at zero. Reading an edit leaves it intact. Older builds protect settings written in format 2 from being overwritten. Use this version or newer to continue editing them.

## 0.3.3 — 2026-12-11

Check sharpness and cull a sequence without leaving the Library. Existing catalogs and sidecars open unchanged.

- **Loupe.** Press E and click a detail. At 1:1, one pixel of the edited photo fills one physical screen pixel. The status line shows the output dimensions when the detail is ready and tells you when full resolution is unavailable. Click or drag in the Navigator to move the focus point.
- **Auto Advance.** Turn it on in the Grid or Loupe toolbar to move on after a rating, flag or colour label. Shift with P, X, U or 0–9 reverses that choice for one press. The last frame stays put and batch marks in Grid keep the selection. The setting starts off each time you open Photo.
- **Previews.** When another app replaces a photo, the thumbnail and Fit view now refresh after Photo detects the change, even if its edits stayed the same.
- **Crop.** P and U now change the flag while the crop tool is open. X still swaps the crop orientation.

## 0.3.2 — 2026-11-25

The Develop module and export: Photo now edits photos and writes finished files. A catalog made by 0.3.1 opens as it is; nothing is migrated. Run `cargo run --release` from a checkout, or `cargo run --release -- path/to/photo` to start with one photo imported and open.

- **Develop.** Press D on a photo. Nine panels: Basic (colour or black and white, profile, white balance with a picker and Auto, exposure, contrast, highlights, shadows, whites, blacks, texture, clarity, dehaze, vibrance, saturation, and Auto tone), Tone Curve (parametric, and point curves for RGB and each channel), Color Mixer, Color Grading, Detail (sharpening and noise reduction), Lens Corrections, Transform, Effects (vignette and grain) and Calibration. Double-click a slider to put it back.
- **Tools.** Crop and straighten (R), with fixed shapes, a lock, quarter turns and mirrors, and a line you draw along what should be level. Healing and cloning spots (Q). Linear (M) and radial (Shift+M) gradients and a brush (K), each mask with its own adjustments, a red overlay (O), and shapes that add to it or cut out of it. Enter records what a tool did as one step; Escape drops it.
- **Seeing the edit.** Fit, fill, 1:1, 2:1 and 4:1; before and after as a toggle, side by side or split; clipping warnings; a histogram of what is shown.
- **History, snapshots, presets.** Every change is a step in the History panel and can be undone and redone. A snapshot keeps the settings by name. Six looks come with the app and you can save your own; pointing at one previews it. Copy and Paste carry the groups of settings you tick from one photo to another.
- **Quick Develop** in the Library changes white balance and tone for the selected photos without leaving the grid.
- **Export** (Shift+Cmd+E, from either module). JPEG, PNG or TIFF, 8 or 16 bits where the format has them; sRGB, Display P3, Adobe RGB (1998), ProPhoto RGB or Rec. 2020, with the profile embedded; full size, or fitted by long edge, short edge, a box, megapixels or percent; names from a template with `{name}`, `{seq}`, `{date}` and `{text}`; a subfolder; sharpening for the screen; all metadata, copyright and contact only, or none, with location removed if you ask; a text watermark. Settings can be saved as export presets. When a file of that name exists you choose: give the new file another name, skip it, or replace it.
- **Originals are never written over.** An export refuses to replace the photo it is made from or any other photo in the catalog, whatever name, link, letter case or accent encoding reaches that file, and the other two choices never replace any file at all. When such a file exists but cannot be read (locked by another program, say), replacing is refused rather than guessed. This holds on drives without hard links (FAT, exFAT, many network shares), where a file can be seen growing under its final name while it is written.
- **A file in the way is never hidden.** To check a file before replacing it, the export moves it aside for a moment. If it cannot go back under its own name (another program took the name meanwhile, or the drive is full), it is renamed beside it as `name-kept.ext`, and the export's error message says where it went.
- **Nothing needs saving.** A change still in progress (a tool left open, a slider mid-drag) is kept when you quit, export, make a virtual copy, undo, or remove the photo.
- **For scripts and agents.** `photo --harness` runs the app without a window and `harnessctl` drives it like a user and measures what it shows; see `docs/guides/agent-harness.md`.

Known limits. This version has been run on synthetic photos and on one real camera file, a Sony A7R V RAW: camera RAW files get a fixed +0.85 EV before the base curve (carried over from the previous app's calibration against Sony files), and that file at default settings came out within about a quarter stop of the camera's own JPEG and of Apple's converter. Other cameras are untested. Turning a photo that has a Transform correction changes what the correction acts on. Starting an export looks at every folder in the catalog first, and waits if one is on a drive that hangs. There are no lens profiles, and no soft proofing.

Validation: the four gates pass on the merged tree (1,864 tests, run on macOS; CI runs them on macOS and Windows). The app was driven end to end through the harness on six synthetic photos: import, rating and filtering, every Develop panel, the three tools, undo, a snapshot, a preset, copy and paste, and export; a PNG export matched the on-screen render to within 1 level of 255, and the originals' hashes were unchanged. Export and the engine had three rounds of independent review by one model, recorded in `docs/work/12_lightroom-workflow-restart/reviews/`; a second model's review of them did not run for lack of quota. Nothing was run on Windows beyond CI.

## 0.3.1 — 2026-11-20

The Library module: the first version you can use. Run `cargo run --release` from a checkout.

- **Your catalog.** Run from a checkout, the catalog and its previews live in a visible `catalog/` folder at the repository root and exports go to `edited/`; run from anywhere else, both live in `Photo/` under your Pictures folder. Original photo files are never written to.
- **Import.** Choose a folder (or type its path), include subfolders or not, add photos where they are or copy them into folders by date, skip suspected duplicates, give every photo keywords, and read ratings, labels, keywords and develop settings from existing XMP sidecars. Candidates appear with thumbnails as the folder is scanned; untick the ones you do not want.
- **Browse.** Grid, loupe (fit, fill and 1:1), compare and survey; a filmstrip; sources from the Catalog (All Photographs, Quick Collection, Previous Import), Folders and Collections panels; a filter bar that searches text, filters by flag, rating and colour label, and narrows by metadata columns.
- **Organise.** Ratings, pick and reject flags, colour labels, keywords (by typing, or by ticking them in the keyword list), titles, captions, creator and copyright; collections, collection sets and smart collections with a rule editor; virtual copies; rotation; removing photos from the catalog without touching the files. Every change can be undone and redone.
- **Keyboard.** The shortcuts a Lightroom Classic user already has in their hands: G, E, C and N for the views, 0 to 5 and the brackets for ratings, P, X and U for flags, 6 to 9 for labels, B for the Quick Collection, Cmd+Z to undo, and the rest listed in the design. Cmd is Ctrl on Windows.
- **Sidecars.** Ratings, flags, labels, text, keywords and develop settings are written to and read from XMP sidecars on request. A sidecar this version cannot read in full is never overwritten with less.

Not yet in this version: the Develop module, export, and an agent harness for driving the running app from scripts. Thumbnails are the camera's embedded previews and the files' own pixels until the Develop module renders edits.

Validation: the four gates pass on the merged tree (counts in the devlog); the catalog and sidecar code had two rounds of independent review by two models, recorded in `docs/work/12_lightroom-workflow-restart/reviews/`.

## 0.3.0 — 2026-11-19

A from-scratch restart. Photo is being rebuilt as a catalog-based, non-destructive photo organiser and raw developer with Library and Develop modules.

**Breaking:** everything. The previous iced-based viewer, its `library.txt` and `collections.json` files, its baked `local-edits/` and `decoded-cache/` directories and its agent harness protocol are gone. Nothing from a 0.2.x installation is read or migrated. The old app remains available at commit `94bd2cf`.

What this version contains:

- A Cargo workspace of twelve packages whose dependency graph is the architecture (see `docs/architecture/ARCHITECTURE.md`).
- `photo-core`, the shared data model: `DevelopSettings` (white balance, tone, presence, tone curve, colour mixer, colour grading, detail, lens corrections, transform, effects, calibration, orientation, crop, healing spots, masks), the `Adj` table that is the single source of every slider's key, label, range and step, settings groups for copy/paste and presets, history-step naming, photo metadata, ratings, flags and labels, a dependency-free `DateTime`, the `SourceImage` container (linear 16-bit, camera-native for RAW), and RGB colour spaces with matrices derived from their chromaticities.
- Proof that the UI can be driven and rendered without a window, which is how the app will be verified from here on.
- The design and plan for the rest of the build.

Not yet usable as an application: running it opens a placeholder window.

Validation: `cargo test` (67 tests), `cargo clippy --all-targets -- -D warnings` and `cargo build` pass. `cargo fmt --check` was reported as passing when 0.3.0 was committed but had only checked the root package; `photo-core` was formatted in a follow-up commit and the UI spike is replaced in the next version. `cargo audit`: 0 vulnerabilities, 5 unmaintained-crate warnings in transitive dependencies (tracked in the devlog).
