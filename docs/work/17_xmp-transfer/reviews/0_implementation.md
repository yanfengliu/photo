# Review 0: implementation

## Target

Photo `3f09b82b2bad27013765b835f1ef54b8a7203578..fb2568a2fe7d30980ffd66928986ffe7487408f4`. Desktop XMP operations, protected file handling and the test harness, as described in [the plan](../plan.md).

## Reviewers and coverage

An independent Codex reviewer in this session inspected the exact commit and local callers. The checkout and index were clean and unchanged across the review. The automatic approval review had declined sharing private repository code with external command-line reviewers, so there was no separate external report.

## Reports

### Independent XMP reviewer

#### Independent review of XMP transfer

I reviewed `3f09b82b2bad27013765b835f1ef54b8a7203578..fb2568a2fe7d30980ffd66928986ffe7487408f4` against `docs/work/17_xmp-transfer/plan.md` by inspecting the committed diff and its local callers. I found two material defects. The coordinator owns builds, automated tests and desktop verification. I ran none of those checks.

**High severity. Two folder names can lead to one sidecar.** In `crates/engine/src/sidecars/plan.rs:69–77,130–145`, both checks compare the spelling of a path after case folding and Unicode normalization. Open `photos/IMG.dng` and `alias/IMG.arw` with `alias` a directory link to `photos`, give them different edits, then select both in Grid. The catalog preserves directory links. The plan accepts both paths and `SaveOrder` gives them independent tickets. Both saves can succeed while one edit replaces the other in `photos/IMG.xmp`. Read applies one packet to both photos. Compare the parent directories by identity or resolved path and the filenames by the existing name key before starting the batch. A regression should include an unrelated photo and verify that neither direction starts work on any target.

**Medium severity. A special file can trap the user in the read dialog.** After importing a temporary RAW on macOS, put a named pipe with no writer at its XMP path and confirm Read XMP. The job in `crates/engine/src/sidecars/files.rs:172–173` reaches the blocking open in `crates/xmp/src/file.rs:213–217`. Cancel sets the task token but the worker cannot return, so `crates/ui/src/app/dialogs/sidecars.rs:151–173` keeps showing “Stopping…” and shutdown waits for the worker. Check that an existing read source resolves to a regular file before opening it. A Unix regression can assert the specific refusal for a nonregular source without relying on a timeout.

**Minor reporting issue.** In `crates/engine/src/sidecars.rs:324–343` a read with any issue suppresses the missing-sidecar summary. Select one RAW with no sidecar and one with malformed XML. The error report names the malformed packet but gives no indication that the other was absent. The same report uses save-specific cancellation text for a stopped read with an issue in `crates/ui/src/app/dialogs/sidecars.rs:272–279`.

The UI, engine and XMP responsibilities remain separate. The new checks cover a second catalog, pending tool edits, original bytes, unknown XMP fields, virtual copies, confirmation, undo, cancellation, a relink, a final-component link and direct writes inside and outside the harness run. The harness resolves the parent on the worker before writing. I found no further material issue in these paths. The held-results UI test could also attempt a manual adjustment before cancellation to verify that the modal blocks it.

## Findings and disposition

| ID | Finding | Disposition and reason | Repair or follow-up |
|---|---|---|---|
| F0 | [Directory aliases](#independent-review-of-xmp-transfer) | Accepted. A link to a folder let two originals claim the same packet. Verify resolved folders for repeated sidecar names before either operation starts. | `513b57b948b2c0497550d637aa339425c0238bff`, `sidecar_destinations_through_folder_aliases_are_checked_before_any_transfer` |
| F1 | [Blocked read](#independent-review-of-xmp-transfer) | Accepted. A link to a nonregular file reached the parser. Check the type before opening a stream. The regression uses a character device and a directory so a failure will finish. | `513b57b948b2c0497550d637aa339425c0238bff`, `a_sidecar_must_be_a_regular_file_before_a_reader_can_wait_on_it` |
| F2 | [Mixed reports and cancellation text](#independent-review-of-xmp-transfer) | Accepted. A mixed selection applied the valid rating but the report lost the absent count. Keep it alongside the errors and show the cancellation message for the operation requested. A rating shortcut attempted during the held read now also checks modal isolation. | `513b57b948b2c0497550d637aa339425c0238bff`, `a_read_reports_both_missing_and_broken_sidecars_in_one_selection` and `read_can_be_stopped_before_it_replaces_the_catalog_and_never_saves_back` |

## Verification

The initial macOS run passed formatting, Clippy with warnings denied, 1,951 tests and a locked build. Ten optional checks were skipped. Desktop tests covered DNG round trips, undo, pending controls, metadata and Camera Raw values. Tests for the final path link and harness boundary each reproduced a write to an unintended disposable path before the initial protections. The alias, special-file and mixed-report tests then failed at the reviewed revision and passed after the repair, along with the other focused checks (26 passed).

## Round outcome

Both material issues and the reporting issue went to [a focused recheck](1_implementation.md).
