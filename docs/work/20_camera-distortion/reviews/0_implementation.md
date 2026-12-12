# Review 0: implementation

## Target

Photo `c2fe4f20d4e4f339ca3bc1b491e5914d62cc9495..61ef00755d83901795013b245ee5ac334aef1fd0`. Check the calculation, compatibility with saved adjustments, and both uses of the estimate against [the plan](../plan.md).

## Reviewers and coverage

An independent Codex reviewer in this session checked the committed diff and callers. The primary checkout, index and revision stayed unchanged. Automatic approval review had rejected sending private code to external command-line reviewers. No external review ran.

## Reports

### Independent Codex reviewer

#### Independent review of Sony camera distortion

I found no material defect in `c2fe4f20d4e4f339ca3bc1b491e5914d62cc9495..61ef00755d83901795013b245ee5ac334aef1fd0` against `docs/work/20_camera-distortion/plan.md`. I inspected the committed changes and the existing decoder, geometry, loading and edit paths on a clean `main`. The diff passed `git diff --check`. The coordinator owns the builds, tests and real-file desktop checks.

The bounded SubIFD reader requires a unique typed array. The ARW decoder takes 11 or 16 signed measurements, ignores crop padding and keeps white balance independent. The fit agrees with the renderer’s inverse sampling direction. For a zoom z and slider coefficient a, the gain at radius r is z(1 + a) − az³r². A decreasing gain therefore needs positive Distortion. The fit checks for folds, bounds the gains and slider range, and rejects weak or poorly fitted curves after rounding. The curved-edge tests use independently generated points for both signs and frame orientations.

Only source analysis consumes the measurements. The two buttons copy the proposed amount to the existing Distortion field. Lens Corrections uses the ordinary committed edit and Guide uses the cancellable tool draft. Trimming is a separate action. I found no new saved field or implicit rendering change.

Minor coverage note. The automatic UI check in `crates/ui/tests/develop/raw.rs` exercises an unavailable estimate on DNG. Removing the call to `apply(cx, next, guided)` inside `camera_button` in `crates/ui/src/app/develop/tools/lens.rs` would leave that check and the lower-level fit tests intact. The planned desktop checks with supported ARWs should verify both enabled buttons, including draft cancellation, history, the closed catalog and pixel agreement with a manual edit.

## Findings and disposition

| ID | Finding | Disposition and reason | Evidence |
| --- | --- | --- | --- |
| F0 | [Enabled controls](#independent-review-of-sony-camera-distortion) | Minor. Synthetic DNGs have no Sony measurements. Exercise the enabled buttons using actual ARWs and compare with the last release of the manual slider. | `942f3ce59cc89782080b3c847c1d01e2b684834d` also tests both buttons, the database and Discard and Done using a synthetic DNG with a supplied estimate. |
| F1 | Minimum panel width | Accepted after desktop inspection. The estimate can overlap the section heading. The slider immediately below already identifies the adjustment. | `942f3ce59cc89782080b3c847c1d01e2b684834d` uses the heading space for the suggestion on RAWs. |

## Verification

Four focused checks failed with no estimate. Two UI checks failed without the button or the trim warning. All twelve targeted tests passed after implementation. Formatting, strict Clippy, tests (1,972 passed, 10 ignored) and debug build passed on macOS. Built the release and verified its ad hoc signature.

Compared the full RAW decode and Develop analysis with an independent reading of the SubIFD for thirteen ARWs and four converted DNGs. The seventeen results agreed. All [nine A7R V files](https://raw.pixls.us/) reported the expected sample counts. The five full-frame curves varied too much for the slider. All four cropped files suggested +2. The two rotated [A7 IV bird photos](https://discuss.pixls.us/t/noisy-birds-2-files/62170) gave −10 and −9.

For each accepted curve, projected twelve straight lines through the piecewise linear camera measurements and measured each line’s spread perpendicular to its direction. For the 14 mm Sigma the aggregate RMS spread after correction was 20% of the uncorrected spread. At 500 mm on the Tamron it was 7%. All twelve lines improved in both cases. These are predictions from calibration samples. They do not measure the straightness of objects in those photos or establish a fit at other focal lengths.

In isolated Mac catalogs, tried the [Sigma 14–24 at 14 mm](https://community.adobe.com/bug-reports-562/p-automatic-lens-correction-for-sigma-14-24-dg-dn-leads-to-vignette-overcorrection-666840/index2.html) and the [Tamron 150–500 at 500 mm](https://discuss.pixls.us/t/looking-for-help-about-colour-and-crisp-in-attach-image/29210). Both opened at zero. The two estimates (+20 and −8) matched the 0.3.7 manual results byte for byte in 1920-pixel render dumps. Refined the slider, reapplied the estimate in Guide and pressed Esc. The manual edits (+26 and −14) returned. From zero, applying the estimate in Guide and choosing Done committed one step. The Sigma step included a requested trim to 7677 × 5120, removing the extended border. The Tamron needed no trim. Undo and Redo returned the expected image bytes. Reopened copies of the closed catalogs and checked the saved amounts and history.

The narrow-column regression reproduced a 17.6-point overlap. With the adjustment in place the three targeted checks, formatting, Clippy, tests (1,973 passed, 10 ignored) and build passed. Rebuilt, signed and repeated both ARW sequences. The estimates, renders and saved edits matched and the controls fit the minimum sidebar width. The A7R V cropped small RAW also gave +2 through the desktop control, matching a manual edit including after Undo and Redo.

The full-size A7R V sample with a 50 mm lens and four converted DNGs offered no estimate. At both ends of the [Tamron 35–150](https://froknowsphoto.com/tamron35150/) and [Sigma 14–24](https://froknowsphoto.com/sigma1424/) zooms and on the full-size ARW, the manual control in Guide changed the render and Esc restored the original bytes with empty history. Inspected the Sigma images at 1:1. Auto Denoise chose luminance and color strengths of 18 and 59 at ISO 1600 and 3 and 13 at ISO 100. Both survived returning to Fit and reopening copies of the catalogs. The original files retained their SHA-256 digests. An original 35–150 ARW was unavailable, so the DNGs check manual adjustment and fallback only.

## Round outcome

No material finding. Checked the minor coverage point on real files. No further review round. Windows and macOS CI follow the push.
