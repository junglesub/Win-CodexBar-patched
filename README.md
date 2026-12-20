# Win-CodexBar fork: patch stack

[![Release](https://img.shields.io/github/v/release/junglesub/Win-CodexBar-patched)](https://github.com/junglesub/Win-CodexBar-patched/releases/latest)
[![Release workflow](https://github.com/junglesub/Win-CodexBar-patched/actions/workflows/fork-release.yml/badge.svg)](https://github.com/junglesub/Win-CodexBar-patched/actions/workflows/fork-release.yml)
[![License: MIT](https://img.shields.io/github/license/junglesub/Win-CodexBar-patched)](LICENSE)

This branch holds no upstream code. It holds what this fork changes, as
patches and files applied onto a `nesszer/Win-CodexBar` commit to produce the
fork's build tree. Syncing with upstream means re-applying the patches on the
new upstream commit, not merging upstream into a long-lived branch.

Current upstream base: see `fork/upstream-base`.

| Path | Role |
| --- | --- |
| `patches/00NN-*.patch` | Changes sent (or ready to send) upstream as single-purpose PRs. Each has its own branch. Delete the patch once upstream merges it. |
| `patches/01NN-*.patch` | Fork features, one theme per patch, in dependency order. Parts may go upstream later. |
| `patches/9NNN-*.patch` | Fork-only changes that never go upstream: identity, updater channel, release scripts, docs. |
| `fork/upstream-base` | The upstream commit the patches were last applied and tested on. |
| `fork/delete-paths.txt` | Upstream paths the fork removes (git pathspecs; globs also catch new files of the same kind). |
| `overlay/` | Fork-only files copied in: installer, `docs/personal/`, design specs. |
| `scripts/apply-fork.sh` | Applies the patches with `git am -3 --keep-cr`, then the deletions and overlay. Skips patches upstream already has. |
| `scripts/export-patches.sh` | Writes the commits of a built tree back over `patches/`. |
| `scripts/stamp-version.sh` | Writes the release version (`X.Y.Z+patched.N`) into a built tree as one commit (what the release workflow runs). |
| `scripts/bump-upstream.sh` | Moves the stack to a newer upstream commit (what the bump workflow runs). |
| `.github/workflows/` | `upstream-bump.yml` (daily bump PR), `fork-check.yml` (PR tests), `fork-release.yml` (build and publish a `vX.Y.Z+patched.N` release). |
| `docs/branches-and-releases.md` | Branches, the bump PR, resolving conflicts, editing patches, releases, settings, renaming. **Start here.** |
| `tools/` | How the 01NN/9NNN patches were first cut from `personal` (`split_delta.py`, `build_stack.sh`, commit messages). |
| `LICENSE` | MIT license: upstream's copyright notice plus one for this fork's changes. |
| `docs/pilot-report-2026-12-08.md` | Why this layout was chosen and what the first sync found. |

## Patches

| Patch | Contents | Upstream |
| --- | --- | --- |
| `0001-pi-session-test-short-names` | Pi session cost test compares the canonical home path (macOS/Windows short names) | branch `fix/pi-session-test-short-names` |
| `0002-claude-login-test-pid-read` | Claude login test waits until the pid file is fully written | branch `fix/claude-login-test-pid-read` |
| `0003-claude-cli-source-uses-cli-login` | Explicit CLI source for Claude uses the CLI login, not a saved cookie/token account | branch `fix/claude-cli-source-uses-cli-account` |
| `0004-monthly-lane-pace` | Pace for the monthly (tertiary) lane in `usage` text/JSON and the dashboard | branch `feat/monthly-lane-pace` |
| `0005-claude-walk-path-order` | Claude transcript walk in path order, so session counts don't depend on the file system | branch `fix/claude-walk-path-order` |
| `0101-test-and-toolchain-fixes` | Clippy and test-fixture fixes for the fork's toolchain | not sent (needs the pinned toolchain to verify) |
| `0102-claude-cli-without-oauth-fallback` | Claude CLI source never falls back to OAuth; workspace-trust prompt reported | no (policy) |
| `0103-antigravity-local-only` | Remote OAuth compiled out, `agy` CLI usage, keep last good snapshot | no (policy) |
| `0104-usage-pace-lanes` | Elapsed/reset times, per-lane pace for the Float Bar, hidden Codex Spark rows | parts, later |
| `0105-float-bar` | Three-slot used-quota strip and Float Bar options | options maybe (opt-in redesign) |
| `0106-tokenharbor-provider` | Token Harbor weekly Pass and free-model allowance provider (API key or browser cookies) | no (fork provider) |
| `0107-deploy-portal-provider` | Deploy Portal (`portal.deploy.com`) remaining credits provider (browser cookies) | no (fork provider) |
| `0108-floatbar-balance-text` | Show informational balance text (e.g. `$1.23`) in Float Bar pills for balance-only providers | no (fork feature) |
| `9001-fork-identity-updater` | Updater that follows this fork's latest release, URLs, installer metadata, release scripts, the fork's README, AGENTS "This fork" section, privacy and clone instructions | no |

The 00NN patches are the format-patch output of their PR branches, so the
patch and the PR stay the same change. When a PR changes in review, export
the branch again over the patch.

## Build the fork tree

```bash
git -C <repo> fetch upstream main
git -C <repo> worktree add --detach /tmp/fork-tree upstream/main
scripts/apply-fork.sh /tmp/fork-tree
```

The result is one commit per patch plus a last commit with the deletions and
overlay files.

## Sync with upstream, change a patch, release

See [`docs/branches-and-releases.md`](docs/branches-and-releases.md). In short:
a daily workflow keeps one "Bump upstream" pull request open; merging it (or
any change to `patches/`, `overlay/` or `fork/`) builds the fork on Windows
and publishes it as release `vX.Y.Z+patched.N`, marked latest, which
installed apps update from.

## Tests

On Linux (with the WebKitGTK dev packages for the Tauri crate):

```bash
cd rust && cargo test -p codexbar
cargo test -p codexbar-desktop-tauri
cd apps/desktop-tauri && pnpm install --frozen-lockfile && pnpm exec tsc --noEmit && pnpm exec vitest run
```

Four tests fail on Linux on plain upstream too and are not fork problems:
`quota_requests_carry_bearer_and_hub_user_agent`,
`failed_switch_does_not_leave_the_target_isolated`,
`chosen_directories_must_be_absolute_single_line_paths` (codexbar) and
`matches_exe_file_name_across_install_dirs` (desktop-tauri).

Windows-only checks (the 0002 test, CUA proof for UI patches, the installer)
need a Windows run.

## License

MIT, as upstream: [`LICENSE`](LICENSE) keeps upstream's copyright notice and adds one
for the changes in this repository.
The patches change upstream code, so they carry upstream's license and
copyright notice. The built tree keeps upstream's own `LICENSE` file.
