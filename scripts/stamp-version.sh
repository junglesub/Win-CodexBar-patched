#!/usr/bin/env bash
# Stamps a release version onto a built fork tree and commits it.
#
#   scripts/stamp-version.sh <tree-dir> <revision> [<test-id>]
#
# The version is upstream's app version from rust/Cargo.toml plus
# "+patched.<revision>", for example 0.70.0+patched.3. A build that will not
# be published passes a test id and gets "+patched.<revision>.test.<test-id>",
# so it never matches the release later published as that revision. It is written to every
# place the app, the CLI and the installer read their version from, so About,
# `codexbar --version`, the installer and Windows' app list all show it, and
# the updater compares it with the latest release's tag.
#
# Prints the version. The commit uses the same fixed committer as
# apply-fork.sh, so a re-run on the same tree gives the same SHA.
set -euo pipefail

usage="usage: stamp-version.sh <tree-dir> <revision> [<test-id>]"
tree=${1:?$usage}
revision=${2:?$usage}
test_id=${3:-}
[[ $revision =~ ^[1-9][0-9]*$ ]] || { echo "revision must be a positive integer: $revision" >&2; exit 1; }
[[ -z $test_id || $test_id =~ ^[0-9A-Za-z]+$ ]] || { echo "test id must be alphanumeric: $test_id" >&2; exit 1; }

cd "$tree"
base=$(sed -n 's/^version = "\([0-9]*\.[0-9]*\.[0-9]*\)"$/\1/p' rust/Cargo.toml | head -1)
[[ -n $base ]] || { echo "no X.Y.Z version in rust/Cargo.toml" >&2; exit 1; }
version="$base+patched.$revision${test_id:+.test.$test_id}"

# Cargo.toml of the crates that report the version: codexbar-base (updater),
# codexbar (CLI, and the version windows-release-build.ps1 names the files by)
# and the desktop app. The first `version =` line is the package's own.
for manifest in rust/Cargo.toml rust/app/Cargo.toml apps/desktop-tauri/src-tauri/Cargo.toml; do
  sed -i "0,/^version = \"$base\"\$/s//version = \"$version\"/" "$manifest"
done
# Cargo.lock entries of the same crates.
for crate in codexbar-base codexbar codexbar-desktop-tauri; do
  sed -i "/^name = \"$crate\"\$/{n;s/^version = \"$base\"\$/version = \"$version\"/}" Cargo.lock
done
# Tauri config and the desktop package.
for json in apps/desktop-tauri/src-tauri/tauri.conf.json apps/desktop-tauri/package.json; do
  sed -i "0,/^  \"version\": \"$base\",\$/s//  \"version\": \"$version\",/" "$json"
done

changed=$(git diff --numstat | awk '{ n += $1 } END { print n + 0 }')
if [[ $changed -ne 8 ]]; then
  git diff --stat >&2
  echo "expected 8 version lines in 6 files, changed $changed" >&2
  exit 1
fi

export GIT_COMMITTER_NAME="Win-CodexBar fork build"
export GIT_COMMITTER_EMAIL="fork-build@users.noreply.github.com"
export GIT_COMMITTER_DATE="$(git log -1 --format=%cI)"
git -c user.name="$GIT_COMMITTER_NAME" -c user.email="$GIT_COMMITTER_EMAIL" \
  commit --quiet -a --date="$GIT_COMMITTER_DATE" -m "Release $version"
echo "$version"
