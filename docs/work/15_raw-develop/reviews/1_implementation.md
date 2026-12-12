# Review 1: implementation

## Target

Photo `3ad4516c34ddbea128503210dbe61b9b96f07ef9..11bc8a083574d3ef76e0db02d27b2ea7606c9479`. Only the three repairs and their regression tests from [round 0](0_implementation.md).

## Reviewers and coverage

A fresh reviewer checked the changed code, test ordering and possible side effects of the repairs. Each reviewer read the exact commits in the primary checkout. A comparison of the revision, working tree and index before and after each review found no changes. Automatic approval review previously blocked transmission of the private diff to external Claude and Codex command-line reviewers. The review used independent Codex reviewers in this session. Neither external CLI supplied a report.

## Reports

### Independent repair reviewer

I reviewed `3ad4516c34ddbea128503210dbe61b9b96f07ef9..11bc8a083574d3ef76e0db02d27b2ea7606c9479` in Photo, limited to the three prior findings and their regression coverage. All three are addressed. I found no material regression in the repairs.

- F0. Explicit Open now checks the active master's decoded source stamp and retries when a decode failed. A new load generation rejects late Develop results and retires old canvas textures, including the zoom underlay. The settings and view survive. The two tests in `crates/ui/tests/library/open_photo/reopen.rs` cover an unchanged reopen, replacement with a different-sized DNG, and recovery from a broken file. They verify the same catalog entry, retained edit and history, undo, and pixel equality against a fresh full-size still render. This comparison exercises the render path without writing a separate export.
- F1. `crates/engine/src/quick.rs` retains the measured path and file stamp, then checks both against the current catalog and disk before applying the batch. The one-worker test in `crates/engine/src/engine/tests/quick.rs` holds the final completion, replaces the first file, and checks that only the other photo gains an edit and history entry. It also checks undo. The ordering is deterministic and independent of how fast decoding runs.
- F2. `PhotoApp::drop` in `crates/ui/src/app/mod.rs` forwards the waiting draft only to the matching open photo. The engine's existing close path owns the single commit. The guided distortion test in `crates/ui/tests/develop/raw.rs` establishes that the control shows +60 while the engine still holds +30, closes without Done, then reopens the catalog and checks +60 and one step.

The freshness checks use the existing file size and modification time convention. They cannot distinguish replacements preserving both values. The final batch check performs one filesystem metadata read per candidate on the engine thread. I did not measure latency on a slow volume. I reviewed the code and tests and checked the diff for whitespace errors. I did not run builds, tests, a desktop session or camera files.

## Findings and disposition

| ID | Finding | Disposition and reason | Repair or follow-up |
|---|---|---|---|
| F0 | [Explicit reopen could keep stale pixels](#independent-repair-reviewer) | Verified. The replacement is decoded and the restored file is retried with the edit intact. | `11bc8a083574d3ef76e0db02d27b2ea7606c9479`, both cases in `crates/ui/tests/library/open_photo/reopen.rs` |
| F1 | [A batch could save an obsolete measurement](#independent-repair-reviewer) | Verified. Only the unchanged file gets a history step, undone in one action. | `11bc8a083574d3ef76e0db02d27b2ea7606c9479`, `a_source_replaced_while_auto_denoise_finishes_its_batch_gets_no_edit` |
| F2 | [Closing could lose the newest draft](#independent-repair-reviewer) | Verified. The pending draft reaches the right session and saves once. | `11bc8a083574d3ef76e0db02d27b2ea7606c9479`, `quitting_with_a_guided_adjustment_waiting_saves_the_last_displayed_value_once` |

## Verification

The author ran the formatting, Clippy, test and build gates on macOS. The first review target passed 1,924 tests. All four added regression cases failed at that revision and passed with the repairs. The repaired workspace passed all four gates with 1,928 tests and ten optional checks ignored. The file stamp compares size and modification time. Files with identical stamps and batch performance on slow storage were outside the verification.

## Round outcome

The repairs address all three findings. No material issue remains from this review.
