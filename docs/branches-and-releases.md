# Branches, upstream bumps and releases

How this fork is kept, day to day. The README says what the files are; this
page says what to do.

## Branches

| Branch | What it is | Who changes it |
| --- | --- | --- |
| `main` | The default branch. Patches, overlay, scripts, workflows and these docs. No upstream code. | Pull requests only |
| `bot/upstream-bump` | The open upstream bump. Rewritten by the bot on every run. | The bot; a person only to resolve a conflict |
| `fix/<topic>`, `feat/<topic>` | One upstream pull request each, started from upstream `main`. Its commit is `patches/00NN-<topic>.patch`. | You, while the upstream PR is open |
| `patch/<topic>` | A change to `main` itself: a new or edited fork patch, overlay file or doc. | You, until it is merged |
| `archive/*` | Heads of the old merge flow on 2026-12-09: `upstream-main` (the old upstream mirror `main`), `personal-2026-12`, `sync-upstream`, `sync-upstream-2`. | Nobody |

Tags:

| Tag | What it points at |
| --- | --- |
| `vX.Y.Z+patched.N` | A published release: upstream app version `X.Y.Z`, `N`th release of it. Points at the built tree, version stamp included. |
| `fork-build/<upstream>-<main>-patched.N` | Only while a release run is going: lets the build job check out the tree. Deleted at the end of the run; a published release keeps the commit under its `v` tag. |
| `personal-latest` | Retired rolling prerelease of the old flow. No longer updated; apps installed from it need the latest release installed once by hand. |

Retired branches: `personal` stays as it is (frozen, never merged into again)
because existing one-line installs fetch `scripts/install-personal.ps1` from
it. `sync/*` and the old upstream mirror `main` are gone; upstream is always
fetched straight from `nesszer/Win-CodexBar`.

## Upstream bump (automatic)

`.github/workflows/upstream-bump.yml` runs every day (and on dispatch). When
upstream `main` moved past `fork/upstream-base`, it runs
`scripts/bump-upstream.sh` and keeps one pull request open from
`bot/upstream-bump`, like a release-please release PR:

- Every patch applied: the PR refreshes `patches/` (offsets and context
  only, unless a patch had to change), deletes patches that upstream now
  contains (a `00NN` PR was merged), and moves `fork/upstream-base`. Its
  description lists the upstream range, the patches that changed and the
  first 60 new upstream changelog entries.
- A patch conflicts: the PR is titled "(conflict)", changes nothing yet and
  names the patch and the files. Resolve it as below.

While the PR is open, later runs replace it with the newer upstream. A run
never overwrites the branch once someone else pushed to it.

`fork-check.yml` runs on the PR: the patches must apply, and the fork tree
must pass the Linux Rust tests of every workspace crate, the bindings check,
`tsc` and `vitest`.
Merging the PR releases (below).

### Resolve a conflict

```bash
git fetch https://github.com/nesszer/Win-CodexBar main
git switch bot/upstream-bump      # or a patch/<topic> branch from main
scripts/bump-upstream.sh FETCH_HEAD /tmp/fork-tree /tmp/body.md   # stops at the conflict
# fix the conflicted files in /tmp/fork-tree, then
git -C /tmp/fork-tree add <files>
scripts/apply-fork.sh /tmp/fork-tree --continue   # repeat for each conflict
scripts/export-patches.sh /tmp/fork-tree
git rev-parse FETCH_HEAD > fork/upstream-base
git commit -am "Bump upstream to $(git rev-parse --short FETCH_HEAD)" && git push
```

Rules for the fix:

- A patch that deletes or rewrites upstream code means the fork chose that.
  Re-apply that intent on upstream's new code; do not keep both sides.
- Upstream deleted or moved something the patch only touched (a test it
  called low-value, a renamed script): follow upstream and drop that part of
  the patch.
- A file the fork replaces whole (for example `README.md` in 9001): take the
  patch side.
- Docs: upstream's text plus the fork's own lines; fork-only notes live in a
  "This fork" section.

### Resolution notes for e35672b

- 0103 keeps Antigravity family warnings available and gates only the
  remote module behind `#[cfg(test)]`.
- 0105 keeps the fork's three Float Bar slots. Upstream's extra Claude
  model segment and DeepSeek balance text need a separate layout decision.
- 9001 uses upstream's static CRT setting and checks. Keep the fork's
  build SHA tracking and release channel.

### Resolution notes for d1b4c68

- 0103 keeps upstream's `pub use` of `family_quota_lanes` (the Antigravity
  provider is now its own crate and `rust/app` calls it) and still gates the
  remote module behind `#[cfg(test)]`.
- 0105 adds its locale strings and settings helpers next to upstream's new
  ones; both sides are kept.
- 9001 takes the fork's `.coderabbit.yaml` and `README.md` whole and drops
  upstream's release/SignPath/CircleCI workflow assertions (the fork deletes
  those files). `local-check.ps1` keeps upstream's forward slashes and the
  frontend-check-scope test, without the deleted interaction-guard test.
- 9001 adds `mockito` back to `codexbar-base`'s dev-dependencies: upstream
  dropped it in the crate split, and the fork's updater tests use it.

### Where docs go

- How the fork is kept (branches, bumps, releases, CI): this branch's
  `docs/`, never a patch. Upstream's CI and release docs stay upstream's.
- What a fork feature does (settings keys, provider behavior): the feature's
  own patch, next to its code, so it is sent upstream or dropped with it.
- What a user of the built source must know (README, clone and update
  instructions, privacy, the AGENTS "This fork" note): patch 9001.
- When the resolution leaves the patch empty, `--continue` drops it; delete
  the patch file (export does it).

## Send a change upstream (`00NN`)

```bash
git fetch https://github.com/nesszer/Win-CodexBar main
git switch -c fix/<topic> FETCH_HEAD
# change, test, commit (one behavior, short imperative message)
git push -u origin fix/<topic>       # open the PR against nesszer/Win-CodexBar
git -c core.abbrev=12 format-patch -1 --zero-commit --no-signature --stdout > ../00NN-<topic>.patch
```

Add the file to `patches/` on a `patch/<topic>` branch from `main` and merge
it, so the fork ships the change before upstream does. When review changes
the PR, export again over the file. When upstream merges it, the next bump
deletes the patch; delete the branch then.

## Change a fork patch (`01NN`, `9NNN`)

Work in a built tree, where each patch is one commit:

```bash
git switch -c patch/<topic> main
git fetch https://github.com/nesszer/Win-CodexBar "$(cat fork/upstream-base)"
git worktree add --detach /tmp/fork-tree "$(cat fork/upstream-base)"
scripts/apply-fork.sh /tmp/fork-tree
cd /tmp/fork-tree
git reset --hard HEAD~1             # drop the overlay commit while editing
# edit, then fold the change into the patch's commit:
git commit -a --fixup <commit of that patch>
GIT_SEQUENCE_EDITOR=: git rebase -i --autosquash "$(cat "$(git rev-parse --git-path fork-base)")"
cd - && scripts/export-patches.sh /tmp/fork-tree
git commit -am "<what changed>" && git push -u origin patch/<topic>
```

A new patch: add a commit in the tree, export it with `format-patch` as
`patches/<NNNN>-<topic>.patch` (the number sets its place in the order), and
rebuild the tree to check it.

Files that exist only in the fork and that upstream never touches (installer
script, personal docs) belong in `overlay/` instead of a patch.

## Releases

`.github/workflows/fork-release.yml` runs when `patches/`, `overlay/`,
`fork/`, `scripts/apply-fork.sh` or `scripts/stamp-version.sh` change on
`main` (a merged bump or patch PR), or on dispatch.

Keep the check and release workflows on the same Node 24 patch version
as upstream's `$minimumNodeVersion` or newer. On GitHub Actions, the
Windows release script must preserve the tool paths selected by setup-node
and pnpm/action-setup ahead of runner defaults.

1. It builds the fork tree, then `scripts/stamp-version.sh` commits the
   version onto it: upstream's app version plus `+patched.N`, where `N` is one
   above the highest `vX.Y.Z+patched.N` tag of that upstream version
   (`0.70.0+patched.1`, `0.70.0+patched.2`, ...; a new upstream version starts
   at 1 again). The version goes into the base, app and desktop
   `Cargo.toml` files, `Cargo.lock`,
   `tauri.conf.json` and `package.json`, so About, `codexbar --version`, the
   installer and Windows' app list all show it. The tree is pushed as tag
   `fork-build/<upstream>-<main>-patched.N` for the build job; the run deletes
   that tag when it ends.
2. It compiles that commit on Windows and names the files
   `CodexBar-Setup.exe` and `CodexBar-portable.exe` (each with a `.sha256`),
   so `releases/latest/download/CodexBar-Setup.exe` always works.
3. It tags the commit `vX.Y.Z+patched.N` and publishes the release as latest.
   The notes list the upstream commit, the merged PR's description and the
   patches. The job then checks that `releases/latest` is the new release.

Installed apps read `releases/latest` (`rust/src/updater.rs`, patch 9001) and
offer it when its tag is not the version they were built as. Builds without
`+patched.N` in their version, or without an embedded commit SHA (local and
dev builds), do not check. Marking an older release as latest on GitHub makes
installed apps offer it; the rollback takes effect once it is installed (by
hand, or by the app when auto-download is on).

The fork strips all upstream Actions workflows and checks the stamped tree
before tagging it. The GitHub App creates both build and version tags.
The publisher reuses a version tag only if it points to the same commit.
It uses `GITHUB_TOKEN` to publish the release and upload assets.

Apps installed before versioned releases read the retired `personal-latest`
prerelease, which is no longer updated: install the latest release once by
hand (`CodexBar-Setup.exe` installs over the old version), and from then on
the app follows `releases/latest`.

Publishing needs the repository variable `FORK_RELEASE_ENABLED=true`. Without
it, and when dispatched with `publish` off or from another branch, the build is
kept as the workflow artifact `fork-release-assets` (14 days) to install and
test by hand. Such a build is versioned `X.Y.Z+patched.N.test.<main>`, so it
never matches a published release and the app offers the next release over
it.
Dispatching on a PR branch builds that branch's tree the same way.

## One-time GitHub settings

- Default branch: `main`.
- Actions secrets and variables (already used by the old sync workflow):
  `APP_CLIENT_ID` (variable) and `APP_PRIVATE_KEY` (secret) of the GitHub
  App. The App needs Contents and Workflows write access for tags on the
  separate build history, and Pull requests write access for upstream bumps.
- After testing an artifact build: variable `FORK_RELEASE_ENABLED` = `true`.
- Disable the old workflows that still sit on `personal` if they are listed:
  "Sync upstream" (already disabled), "Personal release", "PR check",
  "Release", "SignPath Test".
- Branch protection on `main`, if wanted: require "Fork check".

## Renaming the repository

GitHub redirects the old name for git, the REST API and release downloads,
so apps installed before a rename keep updating: the updater's HTTP client
follows redirects. Keep these in mind:

- Never create a new repository with the old name; that ends the redirects.
- GitHub Pages does not redirect: `junglesub.github.io/<old name>/` stops
  working. The About tab, installer help link and README link to it.
- New builds should use the new name. After renaming on GitHub, replace the
  old name in `patches/` and `overlay/` (updater repo, URLs, installer
  metadata, tests) in one `patch/rename-repo` PR; the next release carries it.
- Update the install one-liner in the README and on the Pages site.
