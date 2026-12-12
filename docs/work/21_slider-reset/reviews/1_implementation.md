# Review 1: implementation

## Target

Photo `9b88b0cf70e33d07def05ed1a8cd5d29f24da5c2..cf04b011ab9d072fe3d570dd304c3a2eda7ce128`. Recheck [F1 and F2](0_implementation.md#findings-and-disposition) and their regression tests.

## Reviewers and coverage

The independent Codex reviewer checked the movement and compact-slider repairs on the committed revision. The checkout, index and revision stayed unchanged.

## Reports

### Independent Codex reviewer

#### Recheck of the two slider reset findings

Both high-severity findings are resolved in `9b88b0cf70e33d07def05ed1a8cd5d29f24da5c2..cf04b011ab9d072fe3d570dd304c3a2eda7ce128`. I found no remaining defect in the four requested gestures.

In `crates/ui/src/app/develop/drafts.rs:177–211`, the original track's egui response now decides whether the release completes a reset. A separate release commits the first click before the next edit proceeds. In `crates/ui/tests/develop/sliders/gestures.rs:12–56`, both the two-point slip outside the row and the second press seven points away followed by a release four points away exercise the 10000 K preview on a DNG. Each test checks one new history entry, Undo to the previous manual settings and history, and Redo to the camera balance. Lines 91–115 check that two distinct clicks on one track still undo separately.

In `crates/ui/src/app/develop/drafts.rs:98–110`, the end-of-frame handler flushes the pending default before committing a recognized reset, including when the compact slider reports no further change on release. The Global Luminance test in `crates/ui/tests/develop/sliders/gestures.rs:58–89` checks a nonzero intermediate value, zero after the timeout, no open draft, a full-quality frame, one history entry and Undo to the prior settings and history.

I inspected only the repair and its regression tests. The coordinator owns the build, runtime gates and desktop verification. The movement tests use a synthetic DNG, and the independent-click and compact-slider tests use a PNG.

## Findings and disposition

| ID | Finding | Disposition and reason | Evidence |
| --- | --- | --- | --- |
| F1 | Second press and release | [Resolved](#recheck-of-the-two-slider-reset-findings). The track that took the press handles both releases. | Two RAW pointer tests and a separate two-click case. |
| F2 | Compact luminance slider | [Resolved](#recheck-of-the-two-slider-reset-findings). The end of the gesture includes an unchanged default. | Test of the pending draft, history, render quality and Undo. |

## Verification

The original revision failed both temperature movements and the compact slider test. Two distinct clicks correctly made separate steps. The repair passed all sixteen slider checks and the driver's single-click test. Formatting, strict Clippy, 1,986 tests (10 ignored) and build passed on macOS.

Rebuilt and verified the ad hoc signature. In a sandboxed catalog the [A7R V](https://raw.pixls.us/) opened at 9504 × 6336. After a change to 5600 K, double-click and one Undo, the 1600-pixel render matched the 5600 K edit byte for byte. Reset and Redo both matched As Shot. The closed catalog contained just the two expected steps. The movement checks above use individual UI events in tests. The desktop driver sends both clicks at the centre.

On an [ISO 6400 Sony A7 IV bird photo](https://discuss.pixls.us/t/noisy-birds-2-files/62170), applied Brilliance +48, the camera estimate of −10 and Auto Denoise (23 luminance, 62 colour). Reset and restored each in turn. The reset of Noise Color to 25 at 1:1 left luminance at 23. All nine comparisons of the 1536-pixel renders agreed with the expected equality or difference. Checked the actual pixels on the 1:1 canvas, returned to Fit and reopened a copy of the closed catalog. Only Brilliance, Lens Distortion and Noise Reduction were in history. SHA-256 checks on the original files passed.

## Round outcome

Both findings resolved. Windows and macOS CI follow the combined push.
