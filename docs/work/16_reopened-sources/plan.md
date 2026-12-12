# Keep camera details and exports current when reopening a replaced file

Status: active
Owner: Codex
Created: 2026-12-12
Updated: 2026-12-12

## Problem and outcome

A signed-app check replaced an 840 × 480 DNG with a 2400 × 1600 DNG. Develop showed the new pixels and retained the edit, but the catalog's camera record still described the earlier original. That record supplies the Library, filters and export metadata. The file's own dimensions, camera data and location should follow the source on explicit Open.

## Scope

Refresh only existing file-derived fields on a master and its virtual copies. Preserve catalog attributes, history, keywords, edits, undo and sidecars. Keep the existing file stamp convention and database format. Verify the large TIFF exported by the RAW workflow in the automation harness without raising its allocation limit.

## Approach

Read changed file headers off the UI thread under the same cancellation controls as Open. Verify path and stamp before writing. Requery the list before revealing the photo, since a camera or lens filter may have changed. Never import the file twice. Keep photographer-authored text separate from embedded credit fields.

## Acceptance criteria

- Reopen a replaced original and check camera data and dimensions throughout the catalog, virtual copies and export, including fields absent from the new file.
- Cancellation, a failed read or another replacement while a result waits must leave the previous file record intact.
- Recheck the 9504 × 6336 export, the full workspace gates, both platforms and a bounded review of the changes.

## Implementation steps

- Codex owns the app, catalog and integration at `794a39c714a79f14586f4dbf4b5746eaa82b5908`.
- The TIFF verification worker owns the bounded harness read and its focused tests. It does not change the application's image decoder.

## Outcome

In progress.
