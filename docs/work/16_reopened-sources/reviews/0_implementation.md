# Review 0: implementation

## Target

Photo `794a39c714a79f14586f4dbf4b5746eaa82b5908..7052ea55d14094b26ef51cfb5487dad4059cd869`. Explicit Open of a replaced original, its catalog transaction, preview invalidation, filters, export metadata, and related tests.

## Reviewers and coverage

An independent Codex reviewer in this session inspected the committed diff and surrounding code on main. Before and after checks found the same revision and clean checkout. Automatic approval review previously declined sharing private source with external command-line reviewers. No external CLI report was available.

## Reports

### Independent reopening reviewer

# Independent review of reopened sources

**Verdict — request changes.** Reviewed `794a39c714a79f14586f4dbf4b5746eaa82b5908` through `7052ea55d14094b26ef51cfb5487dad4059cd869` on a clean primary `main`. The catalog transaction updates the master and copies together and preserves authored attributes, history and edit versions. Three gaps remain.

1. **Medium — Develop can suppress a needed EXIF check.** `crates/engine/src/import/reopen.rs:36–46` trusts the decoded pixel stamp. Ordinary Library → Develop sets this stamp independently of the catalog header (`develop/load.rs:312–320`, `sources.rs:64–67`). Import a DNG, replace it with an equal-length DNG with different ISO or GPS and a different subsecond mtime within the same second, then enter Develop through Library and explicitly Open it. The stamp matches the new pixels, the stored seconds and size still match, and the old EXIF persists into exports. Only skip after a verified metadata read for that path and full stamp. Test with two fixed-width ISO tags and explicit file times, retaining the repeated-Open fast path after verification.

2. **Medium — Smart collection counts stay stale.** `crates/engine/src/import/reopen.rs:136` calls `Refresh::list()`, which skips the collections cache (`browse.rs:80–86,267–269`). Lens, camera, ISO and date rules can change membership. The Library sidebar still draws the old `photo_count` (`crates/ui/src/app/library/left/collections.rs:126`) even when selecting that collection returns the new list. Refresh smart collection and containing set counts with the list. Test a lens change moving a master and copy out of a smart collection and compare the cached counts with actual membership.

3. **Medium — Returning the same file can persist a false missing flag.** `crates/engine/src/import/reopen.rs:118–120` exits before retiring missing reports when metadata and the stored stamp match. In `crates/engine/src/engine/tests/reopen.rs:128–143`, rename `gone.jpg` back unchanged instead of copying a larger file. The queued missing event survives the successful check and `engine.rs:380–401` records the present file as missing. Also test settling that event while the check waits. Reconcile current missing state and stale pending reports for the master and copies on verified return, even when the header itself needs no update.

Read-only inspection covered the committed diff, reopen tests, catalog writes, loading and preview jobs, selection, cached counts and export metadata. `git diff --check` passed. The scenarios above are code traces. I did not run builds, tests, the signed app, the TIFF check or CI. The coordinator reported passing workspace gates and 1,935 tests.

## Findings and disposition

| ID | Finding | Disposition and reason | Repair or follow-up |
|---|---|---|---|
| F0 | [A pixel stamp could hide stale EXIF](#independent-review-of-reopened-sources) | Accepted. The test decoded new pixels while ISO stayed at 100 instead of 6400 for the same size and second. Only an explicit header check can establish the fast path. | `c3223f1d8848c4a79c0568e2afb0d3d46c74d778`, `decoding_new_pixels_before_open_does_not_verify_the_catalog_headers` |
| F1 | [A smart collection could show a stale count](#independent-review-of-reopened-sources) | Accepted. The smart collection still counted two photos while its list was empty. The parent correctly counts only regular collections under the existing `Source::Collection` contract. The test checks both. | `c3223f1d8848c4a79c0568e2afb0d3d46c74d778`, `smart_lens_counts_follow_a_replacement_including_copies` |
| F2 | [Returning a file could leave it marked missing](#independent-review-of-reopened-sources) | Accepted. The same bytes on the same file path still allowed an obsolete report through. Recheck catalog state on delivery and retire pending reports for the master and copies even if EXIF is unchanged. | `c3223f1d8848c4a79c0568e2afb0d3d46c74d778`, `restoring_the_same_file_retires_missing_reports_before_during_and_after_the_check` |

## Verification

The four required checks passed on macOS with Rust 1.95 on both revisions. The initial suite had 1,935 tests passing. Each new failure was reproduced before the repair. The targeted tests then passed, followed by 1,938 tests across the workspace, with 10 optional reports skipped. Formatting, Clippy with warnings denied, and the build passed as well. These runs used synthetic DNGs and JPEGs for the timing cases. The TIFF exported by 0.3.4 was independently decoded at 9504 × 6336, without changing the harness image allocation limit.

## Round outcome

All three material cases reproduced. The fixes go to [one focused recheck](1_implementation.md). A replacement preserving both size and the full filesystem timestamp is still indistinguishable using the existing stamp.
