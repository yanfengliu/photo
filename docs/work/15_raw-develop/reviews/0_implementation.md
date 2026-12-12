# Review 0: implementation

## Target

Photo `270241f2c7c58b5553e2a8c8275b790b29a1ff03..3ad4516c34ddbea128503210dbe61b9b96f07ef9`. All changes in the RAW Develop work, including opening, controls, noise estimation, geometry, saved settings, XMP, preview and export.

## Reviewers and coverage

The independent implementation reviewer inspected the whole change, including persistence and concurrency. Each reviewer read the exact commits in the primary checkout. A comparison of the revision, working tree and index before and after each review found no changes. Automatic approval review previously blocked transmission of the private diff to external Claude and Codex command-line reviewers. The review used independent Codex reviewers in this session. Neither external CLI supplied a report.

## Reports

### Independent implementation reviewer

I reviewed `270241f2c7c58b5553e2a8c8275b790b29a1ff03..3ad4516c34ddbea128503210dbe61b9b96f07ef9` against the RAW Develop plan. Three cases need correction before approval.

1. Explicitly reopening the active photo can show different pixels from the export. Open a DNG, replace it at the same path with a valid DNG of different dimensions, then drop that path again. The desktop calls `follow_active` (`crates/ui/src/app/open/desktop.rs:157–159`), which returns on a matching photo ID (`crates/ui/src/app/develop/mod.rs:148–153`). The engine also returns before checking the file (`crates/engine/src/develop/load.rs:48–55`). Develop and Auto Denoise keep the previous source while export reads the new file stamp (`crates/engine/src/export/job.rs:66–69`). Explicit Open should reload a changed source and retry a failed decode, preserving the catalog edit. Test both paths and compare the reopened frame with export.

2. Quick Develop can save a measurement from a replaced file. Start Auto Denoise on two photos, let the first finish, replace that file while the second is still processing, then let the batch finish. The worker checks the stamp before returning but discards it (`crates/engine/src/quick.rs:244–252`). The batch stores only the measurements and checks the current settings when applying them (`crates/engine/src/quick.rs:107–115,265–296,312–332`). Carry the source identity through completion and skip or remeasure changed files. Hold the last completion in a test and verify that only valid measurements reach history.

3. Quitting during a guided adjustment can lose the last value. With the photo rendered, open Guided Distortion, hold render results, set the guide slider to +30 then +60, and close the app before pressing Done. The control queues the second draft (`crates/ui/src/app/develop/tools/lens.rs:142–145`) while the first render is pending (`crates/ui/src/app/develop/drafts.rs:70–77,95–98`). PhotoApp has no exit flush, so the engine saves only +30 (`crates/engine/src/engine/closing.rs:48,63–74`). Flush the waiting draft into its own session on normal close. Reopen in a test and verify +60 and a single history step.

I found no further material issue in format 1 compatibility, private XMP settings, Brilliance, cancellation, lens fitting, crop geometry, overlays or the shared render path. This was a read-only review of code and tests. The reproductions follow from the code paths. I did not run builds, tests, the desktop harness or Sony files. Saving calibrated lens profiles was outside scope.

## Findings and disposition

| ID | Finding | Disposition and reason | Repair or follow-up |
|---|---|---|---|
| F0 | [Explicit reopen could keep stale pixels](#independent-implementation-reviewer) | Accepted. A replacement DNG still showed the old dimensions and a restored file could stay in the failed state. | `11bc8a083574d3ef76e0db02d27b2ea7606c9479`, both cases in `crates/ui/tests/library/open_photo/reopen.rs` |
| F1 | [A batch could save an obsolete measurement](#independent-implementation-reviewer) | Accepted. The test observed a spurious history entry on the replaced source. | `11bc8a083574d3ef76e0db02d27b2ea7606c9479`, `a_source_replaced_while_auto_denoise_finishes_its_batch_gets_no_edit` |
| F2 | [Closing could lose the newest draft](#independent-implementation-reviewer) | Accepted. The guide showed +60 but the catalog reopened at +30. | `11bc8a083574d3ef76e0db02d27b2ea7606c9479`, `quitting_with_a_guided_adjustment_waiting_saves_the_last_displayed_value_once` |

## Verification

The author ran the formatting, Clippy, test and build gates on macOS. The first review target passed 1,924 tests. All four added regression cases failed at that revision and passed with the repairs. The repaired workspace passed all four gates with 1,928 tests and ten optional checks ignored. The reviewers read the code and tests. The author ran the test programs.

## Round outcome

The review found three material issues. All were reproduced and repaired. [Round 1](1_implementation.md) checks those repairs.
