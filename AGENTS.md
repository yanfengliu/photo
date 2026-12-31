# AGENTS.md — photo

## What this is

A catalog-based, non-destructive photo organiser and raw developer for macOS and Windows in Rust, following the Lightroom Classic workflow: a Library module (import, browse, rate, flag, label, keyword, collect, filter), a Develop module (parametric edits rendered by one CPU pipeline in linear Rec. 2020; crop, healing, masks, history, snapshots, presets), export to JPEG, PNG and TIFF, and XMP sidecars. An egui interface over a UI-less engine crate, a SQLite catalog, camera RAW via rawler.

## Local rules

`docs/policies/local-rules.md` — this repo's own rules: colour science, persistence, loading, and test infrastructure. Read it when working in those areas. What could be gated instead is a gate, with its claim in the gate's own header and its mutation proof in `docs/learning/gate-proofs.md`.

<!-- FLEET-CANON:BEGIN sha=9aa6cadc4547 From ../fleet/FLEET.md. Do not edit. Local rules in docs/policies/local-rules.md -->
## Fleet constitution

Read `../fleet/docs/work-rules.md` first. Local rules may only tighten these. [R13]

- Main agent owns delivery. Use subagents for independent work to save main-thread tokens or improve speed or quality. Summarize results. Keep small or tightly coupled tasks local. [R2, R3]
- `main` in primary checkout only. No side branches or linked worktrees. Check status first. Commit only your paths. Never revert or overwrite others' work. [R7]
- Ask before force-pushing, history rewrites, deploying/publishing, major product/architecture/dependency changes, persistent format or security changes and external actions. Edit rules, skills, runbooks or memory only on request. [R8]
- Fast checks and small commits at each working step and stop. Pass full gates and inspect outgoing commits before pushing to `main`. Follow code CI. Docs alone need content and docs gates. [R14, R15]
- Batch reads. Script routine work. Back off empty polls. Serialize shared writes and heavy gates. Fix contention. Trim stale context at milestones. [R5, R6, R22]
- For substantial or high-risk changes, use independent review when available. Review the exact revision against the task's criteria; `../fleet/docs/skills/multi-cli-review.md` provides the review mechanics. [R10]
- Desktop by default. Verify headlessly at full resolution via real controls, fixed and random views. Rethink after 2 failures per cause, stop at 5. [R11, R16]
- Test invariants and owner defects. Log defects in `docs/learning/defect-register.md`. Gitignore raw output. No binaries >512 KiB, files >1 MiB or `docs/devlog/`. Plans/reviews in `docs/work/`. [R9, R17, R23, R24]
- Node 24 baseline; plain words, one line per paragraph. Reviewers never hardcode CLI versions or model IDs; use the latest flagship model at highest thinking effort with fallback per `../fleet/docs/skills/multi-cli-review.md`. [R25, R28, R29]
<!-- FLEET-CANON:END -->

## Gates

`cargo test` · `cargo clippy --all-targets -- -D warnings` · `cargo fmt --check` · `cargo build` — all four before every code commit; only affected tests while iterating. Dependency changes re-lock with `cargo update` and audit with `cargo audit`.

## Session start

Read `docs/learning/lessons.md` and `docs/architecture/decisions.md` before starting work, and check recent history with `git log --first-parent`.

## Agent harness (drive the app like a user)

Launch `./target/release/photo --harness` and drive it with `./target/release/harnessctl <cmd>` from the repo root (`photo.exe` and `harnessctl.exe` on Windows): screenshots (real GPU frames), CPU render dumps with image statistics (clipping, percentiles, histograms), and image diffs land in a per-run artifact directory under `tmp/harness-runs/`. Storage is sandboxed by default, so sessions never touch the real library. Use it whenever a change affects rendering, edit math, or UI behavior — observe the result yourself instead of asking the human how it looks, and record findings per the documented contract. Guide (statistics semantics, improvement loop, findings contract, and gotchas): `docs/guides/agent-harness.md`.

## Invariants & boundaries

- TDD for behavior changes: tests first, testing the contract (app experience and mechanisms), not the code.
- File size: keep files under 500 LOC (hard ceiling 1000, enforced by `tests/repo_hygiene.rs`); split god-objects by lifecycle/role.
- Recursive loop status: photo does not run `playtest:recursive` yet — the agent harness is loop step 1.
- `src/repo.rs` is the single owner of repo-root discovery and of the harness sandbox override. Every repo-local store (`catalog/`, `edited/`) resolves through it, stays a visible directory directly under the repo root, and is added to the list in `repo::tests::repo_local_dir_names`. A private copy of discovery anywhere else escapes the sandbox by construction.
- Rotation and crop are decided once and read by four legs — preview fit, actual-size zoom, status text, and the exported file. A new consumer reads the same rotated, pixel-snapped rectangle, not the pre-rotation size.

## Conventions

- Changelog `docs/changelog.md` + `Cargo.toml` version: user-visible changes only (external audience; migration focus). Bump `c` per non-breaking change, `b` (reset `c`) per breaking change, `a` only when the user says so; one bump per coherent shipped change.
- Architecture: cross-cutting architectural choices and tried dead ends live in `docs/architecture/decisions.md` (edited or deleted in place when superseded, never append-only). Non-structural fixes do not touch it.
- Lessons: `docs/learning/lessons.md` per the fleet evidence-anchor rule; code lessons need a real test id; photo-processing lessons record the affected sample image or batch and the before-after pixel diff or quality metric.
- Canonical doc surfaces are README, `docs/architecture/decisions.md`, changelog, and `docs/guides/agent-harness.md`. There is deliberately no `docs/api-reference.md` — the Rust types are the API reference. README changes when user-visible features change.

## Run cleanup

Reuse the Cargo target during a task. For isolated builds, set `CARGO_TARGET_DIR` to a dedicated ignored directory and remove it on exit. After the last build or test, clear your unused debug and incremental output once idle. In `tmp/harness-runs/`, remove disposable pixel dumps and test copies after inspection. Preserve the release app, original photos, test data, catalogs, sidecars, local edits, exports and required evidence.
