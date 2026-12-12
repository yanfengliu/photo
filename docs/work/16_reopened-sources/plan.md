# Keep camera details and exports current when reopening a replaced file

Status: complete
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

Codex delivered explicit header verification at `7052ea55d14094b26ef51cfb5487dad4059cd869`, the independent review fixes at `c3223f1d8848c4a79c0568e2afb0d3d46c74d778`, and a regression for the interim camera JPEG at `ed9d3f106729dd23b87fbac642d1d788c8513077`. See [the review](reviews/0_implementation.md) and [its recheck](reviews/1_implementation.md).

Formatting, Clippy with warnings denied, all 1,939 default tests and the build passed on macOS. Ten optional reports were skipped in the full run. Separate measurements on a 24 MP fixture had medians of 37 ms to a 2.5 MP slider draft and under 1 ms to estimate noise on already decoded pixels. These figures exclude RAW decoding, display and file export.

The signed 0.3.5 bundle ran on Metal in temporary catalogs. Replacing a disposable 840 × 480 DNG with a 2400 × 1600 chart kept ID 1 and +39 Brilliance. Undo matched the freshly imported chart exactly. Three guide points recovered +62 and trimming gave 2149 × 1432. Reopening the catalog confirmed the new dimensions and lens step. Six controlled DNGs got separate noise strengths from 0/0 through 46/84, with one Undo and Redo.

All nine [Sony A7R V samples](https://raw.pixls.us/) reached a full render and agreed with independently read ARW dimensions, including 9504 × 6336, 6240 × 4160 and 4752 × 3168. The default and eight-slider results matched 0.3.3 at 1600 × 1067 for the main compressed ARW and at 3072 × 2048 for the DNG. Changing Brilliance altered both. The closed ARW catalog retained all 12 steps and the two manually adjusted denoise controls.

Additional private test runs used [Mats Knutsson’s Sony A7 III file](https://discuss.pixls.us/t/looking-for-help-about-colour-and-crisp-in-attach-image/29210) and [lkzk’s Sony A7 IV files](https://discuss.pixls.us/t/noisy-birds-2-files/62170), shared for editing under [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/). The catalog recognized the Tamron 150–500 mm at 500 mm, with manual distortion undo and redo matching the corresponding renders. The scene lacked a straight line for checking calibration. At ISO 6400 the auto amounts were 23/62. On one 165 × 180 background patch at (1860, 3180) in the upright image, luma standard deviation fell from 7.63 to 3.31 and red minus blue from 17.55 to 5.42. Wing detail was visible at 1:1 with some residual grain. The ISO 320 sample with lifted shadows used 5/24. SHA-256 checks passed for the originals. No test images are included.

The 9504 × 6336 16-bit sRGB TIFF from the RAW workflow reopened in Photo. The harness comparison decoder exceeded its allocation limit on this file. A separate local check compared 180,652,032 channels with the reference render at display precision. Of those, 177,831,771 matched exactly and all others differed by one level. No change to the decoder or allocation limit was needed.

Limits include a replacement preserving both size and the full modification timestamp. No catalog schema or edit format changed. The real catalog was never opened. The hosted checks run on the combined push after this record.
