# Review 0: implementation

## Target

Photo `292d67a7f37cedb74cf989714a782ff5373eb74f..d3c3560ab7215660da8bebdb1a3a6e973502aec9`. Check interruption, completed pixels and cache reuse against [the plan](../plan.md).

## Reviewers and coverage

An independent Codex reviewer inspected the committed changes and callers in this session. The worktree and index stayed clean throughout. Automatic approval review had rejected sharing private source with external command-line reviewers. No external review ran.

## Reports

### Independent Codex reviewer

#### Independent review of denoise cancellation

I found no material defect in `292d67a7f37cedb74cf989714a782ff5373eb74f..d3c3560ab7215660da8bebdb1a3a6e973502aec9` against the plan for work 18. I checked the committed diff and its callers on a clean `main`.

The Develop worker shares a one-way cancellation flag with the renderer. Global luminance and both colour channels check it throughout each wavelet pass. Masked luminance also checks during strength calculation, decomposition, thresholding and reconstruction. The final check after RGB assembly rejects skipped rows. An interrupted stage returns through `develop_front` before `Renderer::front` can replace its cache. A fresh token can reuse the renderer and any complete earlier stages.

The combined channel pass retains the clamp, square roots, weighted sum and subtraction order. Wavelet arithmetic, padding, mask indexing and strength limits remain unchanged, including for texture and sharpening. Passing a callback keeps the imaging crate independent of Develop. In-flight rows and full-plane allocations or copies can still take time to finish.

Minor test note. The work-count checks in `crates/imaging/tests/contracts/filters.rs` exercise interruptions inside bands. The successful calls compare against wrappers that now call the same implementation. They check API consistency. The planned comparison of complete global and masked renders against the base revision provides the independent pixel check. The existing pipeline timing and renderer reuse test is unchanged.

This was a read-only review. The coordinator owns workspace gates, before-and-after pixel comparisons, two-worker timing and Sony RAW desktop checks. I did not run those checks.

## Findings and disposition

| ID | Report | Disposition | Evidence |
| --- | --- | --- | --- |
| F0 | [Shared implementation](#independent-review-of-denoise-cancellation) | Minor. Keep the API checks and compare separate builds for completed output. | The 0.3.6 and 0.3.7 executions below agree in all tested channels. |

## Verification

Formatting, Clippy with warnings denied, tests and the debug build passed on macOS. 1,956 tests passed, 10 were ignored. The existing cancellation and cache test ran unchanged. Built the release bundle and verified its ad hoc signature.

Compared complete global and masked renders at 2400 × 1600 with three workers and 3600 × 2400 with two workers. A separate run covered seven configurations, five output spaces and Draft and Full quality. All 70 pairs at 8 and 16 bits were identical across builds, including 73,471,650 16-bit samples.

Repeated the two-worker 3600 × 2400 experiment and timed the return after signalling cancellation during denoise. For global denoise the old and new runs had 11 samples each. The median fell from 14.19 to 0.03 ms and the maximum from 23.37 to 2.08 ms. For masked denoise the median fell from 11.62 to 0.04 ms and the maximum from 41.97 to 0.37 ms across 12 old and 10 new samples. This isolates one possible delay. The earlier CI log did not identify the stage running at cancellation.

In the sandboxed Mac desktop, compared two ISO 6400 [Sony and Tamron concert samples](https://froknowsphoto.com/tamron35150/) at 35 and 150 mm. Both 49,766,400-pixel results matched before and after Auto Denoise across versions. At 35 mm, luminance and colour were 35 and 74. At 150 mm, they were 29 and 74. Luma standard deviation in two sample patches fell from 12.009 to 6.080 and 11.714 to 7.388 respectively. Fine hair and some grain remained visible at 1:1.

Restored a 4752 × 3168 [A7R V sample](https://raw.pixls.us/) in a new catalog using XMP with zero changed pixels. Checked the 9504 × 6336 sample at actual size, applied automatic amounts 6 and 29, adjusted to 37 and 48 and verified the twelve saved history entries. Runs used isolated copies. Windows execution is left to CI.

## Round outcome

No material findings. The independent render comparison covers the minor observation.
