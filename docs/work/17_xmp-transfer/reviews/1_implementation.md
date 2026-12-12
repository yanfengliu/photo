# Review 1: implementation

## Target

Photo `fb2568a2fe7d30980ffd66928986ffe7487408f4..513b57b948b2c0497550d637aa339425c0238bff`. Recheck of [the directory, input and reporting findings](0_implementation.md) and their direct side effects.

## Reviewers and coverage

The same independent Codex reviewer read the precise repair and regression tests. The checkout and index were unchanged across the review. The external CLI restrictions from round 0 still applied.

## Reports

### Independent XMP reviewer

#### Independent recheck of XMP fixes

I reviewed `fb2568a2fe7d30980ffd66928986ffe7487408f4..513b57b948b2c0497550d637aa339425c0238bff` for the two material findings and the related reporting change. Both findings are addressed. I found no new material issue in the fixes. This was a source and regression test review. The coordinator runs the tests.

**F0 resolved.** The engine groups equal sidecar filenames, resolves their parent directories and refuses ambiguous or unverifiable destinations before starting any transfer. The regression covers a directory link on Unix and a path through `..`, checks both confirmed and direct reads and saves, and verifies that no unrelated file is written. It also verifies that two independent folders can each receive a sidecar with the same name.

**F1 resolved.** The XMP reader now checks the file type before opening an existing path, so an unattended named pipe is refused. The test asserts the specific error for a directory and, on Unix, a link to a device. The device exercises the same nonregular-file check without risking a stalled test.

The report counts absent sidecars separately from read errors and uses cancellation text appropriate to the transfer direction. The mixed selection test checks the missing count, the broken filename, the unchanged rating for the absent file and undo for the successful read. The held read test now also checks that a manual rating shortcut cannot change the photo before cancellation.

## Findings and disposition

| ID | Finding | Disposition and reason | Repair or follow-up |
|---|---|---|---|
| F0 | [Folder aliases](#independent-recheck-of-xmp-fixes) | Resolved. The initial path check stays in memory. Confirmation checks the actual parent folders of repeated names. | `513b57b948b2c0497550d637aa339425c0238bff`, link and parent-directory regressions |
| F1 | [Nonregular reads](#independent-recheck-of-xmp-fixes) | Resolved. The reader refuses an existing non-file before it opens the input stream. | `513b57b948b2c0497550d637aa339425c0238bff`, nonregular file test |
| F2 | [Mixed report and cancellation](#independent-recheck-of-xmp-fixes) | Resolved. Counts exclude errors, and the read and save cancellation messages describe different effects. | `513b57b948b2c0497550d637aa339425c0238bff`, mixed batch and modal tests |

## Verification

The reviewed repair passed formatting, Clippy with warnings denied, the locked workspace tests (1,954 passed and ten optional checks skipped) and a locked build on macOS. The coordinator ran the following additional checks with the optimized signed Mac bundle.

Using a [public Sony A7R V sample](https://raw.pixls.us/) at 4752 × 3168, cancelling made no sidecar. The confirmed save held all eight Basic edits, Brilliance +38, luminance 10, colour 29, distortion +4 and four stars. A separate XML reader verified format 2, the private settings and shared fields. Explicit Read, Undo, Redo and import into a fresh catalog each matched the corresponding full-size rendered pixels exactly. Selecting the original and a virtual copy produced one unchanged packet. The closed catalogs agreed.

A separate simulated Camera Raw packet set 13 controls on the same model, including 5600 K, tint −11, distortion −7 and noise reduction 17/48. Undo reproduced the previous 1600 × 1067 render. Saving retained an unknown XML attribute and element, keywords and title. These checks establish which values make the round trip. Colour parity with another application was outside this test. In particular, the custom temperature exposed a magenta cast in the already balanced reduced Sony RAW. This is a separate decoding issue. No Adobe application or private catalog was used.

A malformed document survived Save byte-for-byte. A mixed read named that document and counted the absent one. An empty named pipe with no writer was reported immediately as a nonregular file. Hashes of all original test images and the protected test files matched.

After the recheck, the signed run revealed a presentation problem with long paths. At `0840325097e7db31f97922fa1cfb09f32f5f21d6`, the coordinator put each destination name above its folder and shortened the duplicate notification. Both corresponding desktop assertions failed before the change and passed afterwards. The last revision passed all four workspace gates (1,954 passed, ten optional checks skipped). In the macOS debug rerun both filenames were visible, the report had room for both errors, and the inputs matched their original hashes. The reviewer did not review this presentation change.

## Round outcome

The single focused recheck found no further material problem. Tests concern disposable catalogs and files. The application does not lock other software out of a directory or provide cross-process filesystem transactions.
