# Review 0: implementation

## Target

Photo commit `c9a6291a9407fdb56e60c402c3e3154765ab7b8c`, the full Library culling change from `b4c665352a190de9aaeb33ab5f1f04d38aaad646`. The staged tree was identical to the committed tree.

## Reviewers and coverage

An independent local Codex reviewer inspected the staged changes, tests and surrounding code. The review covered native-resolution Library viewing, worker cancellation, photo and edit changes, marking behaviour and keyboard shortcuts. Automatic approval review prevented sending the private source diff to the external Claude and Codex CLIs. Neither CLI produced a report.

## Reports

### Independent local reviewer

**Changes requested** for staged tree `c9707b85be88ecec5bb77b8943aeb913ea76e77d` on base `b4c665352a190de9aaeb33ab5f1f04d38aaad646`.

1. **A replaced original can leave stale pixels labelled 1:1.** `crates/engine/src/previews/loupe.rs:68-79,173-188` discards the decoded file stamp. The newest interactive job runs first (`crates/engine/src/jobs/queue.rs:80-90`), so the tile can read file A before the previews read replacement B. Only B is watched (`crates/engine/src/previews/mod.rs:402-405`). Subsequent rechecks see an unchanged file and keep A indefinitely. Retain the tile stamp and reconcile it with preview stamps in either completion order. Test by settling detail A, replacing the file, loading standard B and requesting the same rectangle again.

2. **Fit and Fill can distort a replacement photo.** `crates/ui/src/app/library/loupe.rs:44-49` prefers catalog geometry even when a fresh standard preview is available. After invalidation, `crates/engine/src/library.rs:111-128` reconstructs the old dimensions until a 1:1 render refines them. A portrait replacement can appear stretched into the former landscape rectangle. Use the displayed preview’s aspect for Fit and Fill and test on-screen placement after replacement.

Static review found no further material issues in pixel mapping, pan and edit cancellation, single or batch marking, Shift handling, sort and filter transitions, refused writes or Crop shortcuts. No builds or runtime tests were run during this review.

## Findings and disposition

| ID | Finding | Disposition and reason | Repair or follow-up |
|---|---|---|---|
| F0 | Report item 1, stale 1:1 detail | Accepted. A deterministic file replacement returned old pixels after a new standard preview was available. | Compare source stamps on both completions. See [round 1](1_implementation.md). |
| F1 | Report item 2, wrong aspect after replacement | Accepted. Fill showed the centre of a landscape after a portrait took its place. | Follow the preview aspect for Fit and Fill. See [round 1](1_implementation.md). |

## Verification

Local checks covered formatting, Clippy with warnings denied, all workspace tests and the debug build on macOS. 1,876 tests passed. Nine opt-in timing reports were skipped. Separate reproductions confirmed both findings before repair.

## Round outcome

Two changes requested. The next round checks only these fixes and their tests.
