# Review 1: implementation

## Target

Photo `487d0cb681ada3e5f8f104319f85a6da2c10f219..4472c312b33a7dd768469acffcdfbdff524259ac`. Recheck the three findings in [round 0](0_implementation.md). See [the acceptance criteria](../plan.md#acceptance-criteria).

## Reviewers and coverage

An independent Codex reviewer in this session inspected the committed changes and their tests on a clean primary checkout. The revision, index and worktree stayed unchanged. Automatic approval review had rejected sending private source to external command-line reviewers. No external review ran. The coordinator ran the checks below.

## Reports

### Independent Codex reviewer

#### Focused recheck of the Sony white balance fixes

I inspected `487d0cb681ada3e5f8f104319f85a6da2c10f219..4472c312b33a7dd768469acffcdfbdff524259ac` and its regression tests on a clean primary checkout of `main`. All three original findings are addressed. The tests cover replacing old previews and histograms, reusing the replacement, reconnecting an unchanged original, limiting the sensor gain before compensating for encoded balance at 2000 K and tint +45, and falling back to daylight for a TIFF payload at byte 7. The cache rebuild applies once to all RAWs with white balance changed from As Shot.

One minor edge remains in `crates/engine/src/previews/recheck.rs:145–153`. If a 1:1 detail is still held when a drive disconnects and a requested size has only a legacy preview, `reconcile_loupe` immediately discards that offline fallback because its marker cannot equal the detail’s stamp. Repeated requests can reload and discard it until the detail clears. This is a code inspection finding. The coordinator owns runtime verification. I found no material issue requiring another review.

## Findings and disposition

| ID | Finding | Disposition and reason | Evidence |
| --- | --- | --- | --- |
| F0 | [Preview compatibility](#focused-recheck-of-the-sony-white-balance-fixes) | Resolved. Keep the legacy preview offline, replace it once online. | Checked an actual 0.3.7 cache and the reconnected original path. |
| F1 | [Gain limit](#focused-recheck-of-the-sony-white-balance-fixes) | Resolved. The limiting step now acts on the same gain in both encodings. | The test compares effective gains at 2000 K, tint +45. |
| F2 | [Header offset](#focused-recheck-of-the-sony-white-balance-fixes) | Resolved. Data at byte 7 falls back to daylight. | Malformed measurement fixture. |
| F3 | [Disconnect during 1:1](#focused-recheck-of-the-sony-white-balance-fixes) | Accepted. A retained detail can invalidate a serviceable offline image repeatedly. | `f0ca83356020ea89c3600a21b00a84b2e2eb7b40` keeps the offline fallback until the next source check. |

## Verification

The disconnect test failed before the repair. All nine focused tests then passed. The complete macOS run passed formatting, strict Clippy, tests (1,965 passed, 10 ignored) and debug build. Built the release and verified the ad hoc signature.

The nine [A7R V captures](https://raw.pixls.us/) kept their sample hashes and working-space transforms. All six mosaic files retained their former results. Small, Medium and cropped Small now read 5388.5 K and +19.47, previously 2165.4 K and −150. Re-entering their displayed balance reduced maximum relative gain error from 0.29037 to 0.0000025. For the files with the same capture balance, 5600 K and −11 produced relative red and blue gains of 0.93987 and 0.88624 in both encodings.

Opened a copy of a closed 0.3.7 catalog with the original present. At the same 5600 K and tint −11, the 2048 × 1365 Library image changed from pink to green on the lawn. Mean 8-bit RGB in the middle 60% of the width between 71% and 96% of the height changed from (251.1, 162.2, 131.1) to (162.7, 199.7, 44.2). The histogram covered all 2,795,520 pixels. The thumbnail and standard preview were reused on the next load. The edit stayed at revision zero.

In isolated Mac desktop catalogs, the manual sliders and an imported 13-field Camera Raw test packet produced identical pixels on the Small file at 1600 pixels on the long edge. The pre-read result and Undo matched the earlier version exactly. The picker on the greenhouse read 5653 K and +28.3, and Undo restored the starting pixels. Resetting both sliders on each of the three RGB files returned exactly to As Shot. The existing Photo sidecar and full 4752 × 3168 output round-tripped unchanged.

A separate UI check found a pre-existing reset issue on the full mosaic file. After moving Temperature to 5600 K and double-clicking the track, Undo can land on 10000 K, the position of the first click. Reset itself gives the correct As Shot pixels. This affects the grouping of slider edits and is separate from Sony decoding.

## Round outcome

The reviewed issues are closed. No material finding remains in the recheck. The extra disconnect case was reproduced and repaired with a focused regression. No additional review round. Windows and macOS CI follow the push.
