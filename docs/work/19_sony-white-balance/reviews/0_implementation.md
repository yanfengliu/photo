# Review 0: implementation

## Target

Photo `6553cee66955d38cc791dd423f28e1aa68c79ecb..487d0cb681ada3e5f8f104319f85a6da2c10f219`. Check the Sony RAW white balance calculation, file parsing, compatibility and downstream use. See [the acceptance criteria](../plan.md#acceptance-criteria).

## Reviewers and coverage

An independent Codex reviewer in this session inspected the committed changes and their tests on a clean primary checkout. The revision, index and worktree stayed unchanged. Automatic approval review had rejected sending private source to external command-line reviewers. No external review ran. The coordinator ran the checks below.

## Reports

### Independent Codex reviewer

#### Independent review of Sony white balance

I reviewed `6553cee66955d38cc791dd423f28e1aa68c79ecb..487d0cb681ada3e5f8f104319f85a6da2c10f219` against `docs/work/19_sony-white-balance/plan.md` on a clean primary checkout of `main`. I found two material issues and one minor issue.

**Material, medium severity. Existing Library previews can retain the old pink cast.** In 0.3.7, save a Small ARW at 5600 K and tint −11 and let Library finish its thumbnail and standard preview. Reopen that catalog in 0.3.8 with the original present and the edit unchanged. `crates/engine/src/previews/job.rs:87–104` accepts the old JPEG and histogram as final because the edit version, size, original file stamp and origin all match. The cache path and header format in `crates/engine/src/previews/disk.rs:31–50` are unchanged. Develop and export use the corrected gains. Test an online request against a seeded old preview and ensure it regenerates once while keeping a usable offline preview when the original is absent.

**Material, medium severity. The same custom setting can still produce different gains.** In `crates/color/src/camera.rs:96–106`, the gain limit is applied after dividing by the balance in the samples. With the camera fixture and `shot = [2.4765625, 1.0, 1.7363281]` in `crates/color/tests/white_balance.rs:93–126`, compare the blue gains at `custom(2000.0, 45.0)`. The mosaic gain caps at 64. The reduced file uses an effective blue gain of about 80 after including its encoded gain. Apply the sensor gain limit consistently before compensating for the encoded gain and keep a bound on the resulting multiplier. Test the gain relation separately from the picker at this edge of the slider range.

**Minor. A malformed measurement can start inside the TIFF header.** In `crates/decode/src/raw/sony/tests.rs:7–15`, take `sample([2536, 1024, 1024, 1778])` and set `data[36..40]` to the little-endian bytes of `7u32`. The bounds check in `crates/decode/src/tiff_meta.rs:205–218` allows the read. The decoder treats header and directory bytes as levels `[256, 18944, 1025, 256]`, giving red and blue gains near 0.02564 instead of the daylight fallback. Reject an out-of-line measurement starting before byte 8. The read stays within the file.

The ordinary gain and picker equations are inverse operations. As Shot leaves the decoded samples, highlight handling and working-space matrix intact. The format, sample count and remaining gains guard excludes mosaics, DNG and other formats. The decoder reuses the mapped input and limits the work to two bounded directories on full decode. I found no new pixel pass, change to the saved settings format or change to metadata-only ingestion.

I inspected the committed code and tests and ran `git diff --check` successfully. The examples above are derived from code inspection. The coordinator owns the builds, test execution, nine-file comparison, desktop and XMP checks, and undo verification.

## Findings and disposition

| ID | Finding | Disposition and reason | Evidence |
| --- | --- | --- | --- |
| F0 | [Library previews](#independent-review-of-sony-white-balance) | Accepted. A saved custom balance can keep old pixels after an upgrade. | `4472c312b33a7dd768469acffcdfbdff524259ac` rebuilds the preview and histogram once and keeps the old version for offline use. |
| F1 | [Extreme gains](#independent-review-of-sony-white-balance) | Accepted. Both kinds of file should hit the same sensor limit. | `4472c312b33a7dd768469acffcdfbdff524259ac` limits the gain before removing the encoded balance and also bounds the multiplier. |
| F2 | [TIFF header](#independent-review-of-sony-white-balance) | Accepted. An out-of-line payload cannot begin in the header. | `4472c312b33a7dd768469acffcdfbdff524259ac` rejects the offset and tests the fallback. |

## Verification

Formatting, strict Clippy, tests and debug build passed on macOS for the reviewed commit (1,961 passed, 10 ignored). All three new checks reproduced the findings on that code. They passed with the repairs (1,964 passed, 10 ignored across the workspace). Formatting, strict Clippy and build passed again.

## Round outcome

Both material issues and the minor input check were repaired. The [focused recheck](1_implementation.md) covers those changes and the real-file checks.
