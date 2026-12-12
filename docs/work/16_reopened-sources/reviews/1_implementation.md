# Review 1: implementation

## Target

Photo `7052ea55d14094b26ef51cfb5487dad4059cd869..c3223f1d8848c4a79c0568e2afb0d3d46c74d778`. Only F0 through F2, their tests and their direct side effects from [round 0](0_implementation.md).

## Reviewers and coverage

The same independent reviewer examined the exact fixes on main. The index and working tree were clean before and after review and the revision matched. This was the single bounded recheck. The external CLI coverage limits from round 0 still apply.

## Reports

### Independent repair reviewer

# Reopened sources · bounded recheck

**Verdict — the three original cases are fixed. One medium-severity side effect of F2 needs correction.** Reviewed `7052ea55d14094b26ef51cfb5487dad4059cd869` through `c3223f1d8848c4a79c0568e2afb0d3d46c74d778` on clean primary `main`.

- **F0 resolved.** Explicit header verification keys on the master, path, full stamp and catalog metadata. The equal-size DNG test changes ISO within one second, decodes first and checks both the new ISO and subsequent reuse.
- **F1 resolved.** The refresh reloads both the list and collection counts. The lens test checks a master and copy against actual membership. The parent set correctly remains at zero under `crates/catalog/src/query/mod.rs:39–42`, which counts regular members only. My initial report overstated the parent impact.
- **F2 resolved for missing reports.** Rechecking current state and reconciling every copy covers a queued, settled or late missing result. The unchanged-file test checks catalog and browser state in all three orders.

**F2 side effect — an unchanged Open can leave the Library showing the unedited embedded RAW indefinitely.** `crates/engine/src/previews/recheck.rs:164–174` cancels an in-flight full render but keeps the memory entry when its watch matches the file. After an edit, `crates/engine/src/previews/mod.rs:355–371` installs an interim embedded JPEG with the new edit version while the previous render's watch remains. Reopening the verified, unchanged file at that point cancels the final result (lines 265–266). Every later request accepts the embedded JPEG as ready (lines 201–206). The watch still matches and the edited render never replaces it.

A deterministic regression can verify a DNG, finish its initial standard preview, adjust exposure, request another preview, handle only the embedded progress event, then call `check_open_file` again before processing completion. Request the standard preview again, settle, and require `PreviewOrigin::Rendered` and a histogram. Evict the memory entry whenever retiring an in-flight request, or clear the old watch when installing interim pixels.

Static review only, limited to F0–F2, their regression tests and direct consequences. `git diff --check` passed. The coordinator reported three red regressions before repair and four passing gates with 1,938 tests afterward. I did not run builds, tests, the desktop app or CI.

## Findings and disposition

| ID | Finding | Disposition and reason | Repair or follow-up |
|---|---|---|---|
| F0 | [EXIF and source stamps](#independent-repair-reviewer) | Resolved. A decoded pixel stamp no longer verifies a header. | `c3223f1d8848c4a79c0568e2afb0d3d46c74d778`, same-size DNG test |
| F1 | [Smart counts](#independent-repair-reviewer) | Resolved. The cached count matches the query. The reviewer also confirmed that smart collections do not contribute to the parent set count. | `c3223f1d8848c4a79c0568e2afb0d3d46c74d778`, lens rule test |
| F2 | [Restored file marked missing](#independent-repair-reviewer) | Resolved. The old report cannot outlive verification on either the master or a copy. | `c3223f1d8848c4a79c0568e2afb0d3d46c74d778`, three event orders |
| F3 | [Interim JPEG can keep the old render stamp](#independent-repair-reviewer) | Accepted. Handling only the embedded preview and then reopening the unchanged DNG reproduced it. The interim preview now forgets the previous render stamp so it cannot masquerade as a finished edit. | `ed9d3f106729dd23b87fbac642d1d788c8513077`, `reopening_an_unchanged_raw_during_the_embedded_preview_finishes_the_edited_render` |

## Verification

The interim image was still showing when the new test required the complete render. After the repair, all 32 targeted preview, explicit Open and file-change tests passed. The complete workspace then passed formatting, Clippy with warnings denied, 1,939 tests (10 optional reports skipped) and the build on macOS. This was followed by a separate signed bundle check, recorded in the [plan](../plan.md).

## Round outcome

F0 through F2 passed review. The F3 side effect was fixed and checked deterministically after the recheck. No more review rounds or open material findings.
