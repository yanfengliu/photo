# Review 0: implementation

## Target

Photo `d13fad1b1a36040f5a8c4a7d4e4d4ee72c5fafa1..9b88b0cf70e33d07def05ed1a8cd5d29f24da5c2`. Check the Develop slider reset, single clicks, other input, rendering and saved history against [the plan](../plan.md).

## Reviewers and coverage

An independent Codex reviewer in this session inspected the committed change and callers. The revision, index and working tree stayed unchanged. Automatic approval review had rejected sending private source to external command-line reviewers. No external review ran.

## Reports

### Independent Codex reviewer

#### Independent review of the Develop slider reset

I reviewed `d13fad1b1a36040f5a8c4a7d4e4d4ee72c5fafa1..9b88b0cf70e33d07def05ed1a8cd5d29f24da5c2` against `docs/work/21_slider-reset/plan.md`. I found two material issues that can still put the first click in history. Both examples below are based on source inspection. The coordinator owns the runtime checks.

**High severity. A valid double-click can still save the first click.** In `crates/ui/src/app/develop/drafts.rs:166–192`, `settle_click` tests both the second press and release against the first click's distance and the track rectangle. egui 0.37 keeps the target from the press and compares release positions when counting clicks. On a decoded RAW at 5600 K, click Temp at the horizontal centre one point inside its top edge. Press there again, move two points up and release within 0.3 seconds. The release outside the rectangle commits 10000 K before the track resets. The same failure can occur entirely inside the track by clicking its centre, pressing seven points to the right and releasing four points to the right of the centre. The three-point movement still gives egui a double-click. Keep a possible same-track reset open until the actual click or drag result is known. Use separate pointer events to verify both motions, one added history entry, Undo to 5600 K and Redo to As Shot. Also check two distinct clicks on the same track.

**High severity. A compact slider can commit the wrong value and leave its reset open.** In `crates/ui/src/widgets/color_wheel.rs:125–136` and `crates/ui/src/app/develop/right/color.rs:128–129,148–151`, the wheel passes on only the luminance slider's change and finish flags. Set Global Luminance to 80, click two points right of the track centre, press there again, move to the centre and release within the double-click interval. The waiting draft already shows zero when the reset arrives, so only the reset flag is true. After the timeout, `settle_click` commits the intermediate value and `pace` sends zero as an uncommitted draft. Closing can then add another step. Carry the reset through the wheel as for a regular slider. Check the session is no longer editing, the current frame is full quality, and one Undo recovers 80 even after the interval expires.

The UI owns gesture timing and the engine retains catalog and history writes. I found no change to saved formats or separate defect in the ordinary single-click, drag, keyboard, accessibility, numeric entry, tool draft, photo switch, shutdown or harness wait paths. The full-quality render when settings return to their committed values addresses the no-op commit case. The new tests cover fixed-position resets and several transitions, but the small movements above need deterministic coverage. I ran no builds, tests or desktop captures during this read-only review.

## Findings and disposition

| ID | Finding | Disposition and reason | Evidence |
| --- | --- | --- | --- |
| F1 | [Movement between releases](#independent-review-of-the-develop-slider-reset) | Accepted. Two separate pointer sequences reproduced an intermediate 10000 K step on a RAW. | `cf04b011ab9d072fe3d570dd304c3a2eda7ce128` uses the target and click count from egui. |
| F2 | [Compact slider](#independent-review-of-the-develop-slider-reset) | Accepted. The first click had committed +4 while the reset to zero was still a draft. | The same revision finishes an outstanding reset at frame end, even when the control already displays its default. |

## Verification

Reproduced the original problem on the [61 MP A7R V sample](https://raw.pixls.us/) using the signed 0.3.8 build. A double-click on the temperature track reset 5600 K to As Shot. Undo returned to 10000 K and changed the image. A copy of the closed catalog still contained the intermediate step.

Five of the ten initial slider cases failed. This included a drag that returned to the original exposure and left only a draft render. After the first change, all twelve slider checks passed, including a follow-up drag and a third click. A test of the headless driver then showed that a single click could still be waiting to commit when the driver reported idle. Advanced its simulated clock through the click interval and reran the test. The first revision passed formatting, strict Clippy, 1,982 tests (10 ignored) and build on macOS. A centred double-click on the same Sony file gave matching pixels before the gesture and after Undo.

## Round outcome

Two material findings. Recheck just those repairs in [round 1](1_implementation.md).
