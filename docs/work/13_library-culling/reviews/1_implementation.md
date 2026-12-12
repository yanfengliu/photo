# Review 1: implementation

## Target

Review covered the two file replacement repairs staged on Photo commit `c9a6291a9407fdb56e60c402c3e3154765ab7b8c`. The exact reviewed patch is retained locally in the ignored file `tmp/review-runs/13_library-culling/1_implementation.patch` with SHA-256 `d6b585fc292355891fab2713532dcb3549e34cf00dffbf4dddeaab92461bdbad`. The final repair commit `31be623a0744bd2d5e511a8b52295c1020b4fc8b` includes a subsequent correction for restored originals.

## Reviewers and coverage

The independent local reviewer checked the two repairs and tests in the engine and Library UI against the original findings.

## Reports

### Independent local reviewer

**Approved** for staged tree `eb82de6aa5c168c6a112f0e480a572036d1eff85` on base `c9a6291a9407fdb56e60c402c3e3154765ab7b8c`. Both findings are resolved.

**F0.** Tile completion checks cancellation before storing the source stamp (`crates/engine/src/previews/loupe.rs:136-150`). Preview completion records its stamp (`crates/engine/src/previews/mod.rs:402-405`). Both paths now discard conflicting pixels and cached dimensions (`crates/engine/src/previews/recheck.rs:125-165`). The regression test forces both delivery orders with periodic rechecks disabled, then verifies a fresh tile and matching replacement dimensions (`crates/engine/src/engine/tests/rechecks.rs:32-69`).

**F1.** Fit and Fill follow the displayed preview’s aspect while 1:1 retains full output dimensions (`crates/ui/src/app/library/loupe.rs:61-67`). The landscape-to-portrait test checks Fit pixels when rendering is available and always checks the visible Fill region (`crates/ui/tests/library/loupe.rs:45-70`).

Static review only. No builds or tests were run during this check.

## Findings and disposition

| ID | Finding | Disposition and reason | Repair or follow-up |
|---|---|---|---|
| F0 | Stale 1:1 pixels | Resolved. Conflicting file stamps retire both results when the jobs can overlap. A known older preview alone is discarded if the detail request began later. | `preview_and_detail_must_show_the_same_file_in_either_delivery_order` |
| F1 | Wrong Fit and Fill proportions | Resolved. Only 1:1 needs to size the displayed image from the full developed output. | `fit_and_fill_follow_a_replacement_with_a_different_aspect_ratio` |

## Verification

The two new tests passed on the reviewed repair, but the workspace run caught a regression in `offline_a_cached_preview_is_never_presented_as_full_detail`. Restoring an original changed its timestamp, and the stamp check discarded a new tile alongside a known older preview. The correction retains the tile if its request began after the previous check. The existing recovery test and `a_detail_requested_after_a_cached_preview_replaces_only_the_stale_preview` both passed, along with the six other focused file checks. Formatting, Clippy with warnings denied, all 1,879 enabled tests and the build passed on macOS. Nine opt-in timing reports were skipped.

## Round outcome

The reviewer approved both repairs. The additional recovery correction was verified by deterministic tests after that review. Both findings are closed.
