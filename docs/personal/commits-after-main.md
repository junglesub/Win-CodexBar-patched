# Personal branch policy for upstream syncs

Active rules for bringing upstream (`nesszer/Win-CodexBar`) `main` into
`personal`. Keep this file short and current: it holds only rules that still
apply. Past sync records, the original per-commit catalog, and the DAG note
live in [`sync-history.md`](sync-history.md).

A sync is done only when every **Post-merge consistency gate** at the end of
this file passes on the sync PR. See the **Done criteria** at the top of
`UPSTREAM_SYNC_RESOLUTION_PROMPT.md`.

---

## How to use this document

1. When upstream/`main` changes a file or concept listed under **Collision risk**, read the matching entry in `sync-history.md` before merging.
2. Treat **concept** collisions as more important than line conflicts. A clean merge can still invert Float Bar semantics, Antigravity quota mapping, or updater behavior.
3. **Conflict priority (충돌 시 무시 우선):** When upstream changes collide or conflict with `personal` features, policies, or intentional behavior, prioritize ignoring, skipping, or dropping the conflicting upstream changes over forcing a merge or overwriting `personal`. The default is to preserve `personal` as-is and ignore the conflicting upstream delta.
4. Theme tags:

   - `float-bar-usage` — overlay quota display model
   - `antigravity` — Gemini quota fetch / CLI detection
   - `identity-updater` — fork identity and the `personal-latest` updater
   - `release-ci` — personal GitHub Actions, installer, CodeRabbit
   - `settings-ui` — Float Bar appearance settings
   - `docs` — README / architecture / design specs only

---

## Concept snapshot (personal vs current `main`)

These are the durable product rules `personal` added. If a later `main` commit changes the same rule, it is a concept collision even when the files still merge.

### 1. Float Bar quota display (`float-bar-usage`)

On `main`, each provider pill shows **one** metric via `selectSingleMetricUsageWindow`: remaining or used percent (`showAsUsed`), pill-level warn/crit tone from remaining, optional inline reset icon + localized prose.

On `personal`, the pill is a **three-slot used-quota strip**:

| Rule | Personal behavior |
| --- | --- |
| Slots | Fixed order `5h / weekly / monthly` |
| Values | Always **consumed** percent; global `showAsUsed` is ignored |
| Missing / informational / unsupported | `—` |
| Classification | `windowMinutes` wins: `300` → 5h; `10,080`–`40,319` → weekly; `40,320`–`44,640` → monthly; anything else unsupported. Label fallback only if minutes are absent (`5h`/`5-hour`, `weekly`/`7-day`, `monthly`). First canonical match (`primary` → `secondary` → `tertiary`) wins per cadence |
| Cadence-less fallback | If **all three slots empty**, show a **single** labeled metric: explicit `providerMetrics` preference if usable, else `modelSpecific` → `primary` → `secondary` → `tertiary` (skip informational) |
| Inline reset | When `floatBarShowResetInline`, append a locale-independent countdown (`Nm` / `Nh` / `Nd`, largest unit only) **beside** the percent. Tooltip still has localized reset text |
| Color | Pill/icon stay neutral; **each metric** is ok/warn/crit from **its own** used percent vs `highUsageThreshold` / `criticalUsageThreshold` |
| Sort | Highest used percent among recognized slots (or the fallback) |
| Errors | Provider error still crit-styles metrics; Antigravity “language server not running” replaces metrics with overlay copy `FloatBarAgyRunNeeded` |
| Hover | Per-slot cadence/used/reset plus relative last-updated from `updatedAt` (30s shared clock) |
| Out of scope | Cost pills stay separate. Extra rate windows never fill the three slots. `modelSpecific` is fallback-only |

Local implementation: `apps/desktop-tauri/src/floatbar/FloatBar.tsx` only. Shared `usageWindows.ts` and other surfaces were not switched to this model.

### 2. Antigravity usage source (`antigravity`)

**Active personal policy (2026-11-28, supersedes the 2026-09-18 `main`-wins note):**

1. **Remote Google OAuth disabled (`personal` wins — do NOT re-enable on upstream sync):**
   - To avoid Google Antigravity ToS enforcement risk from third-party OAuth token polling against internal Google endpoints (`cloudcode-pa.googleapis.com` / `daily-cloudcode-pa.googleapis.com`), remote OAuth is completely disabled in production builds.
   - `rust/src/providers/antigravity/remote.rs` (and remote-only helpers in `offline_reason.rs` and `legacy_status.rs`) are gated under `#[cfg(test)]` so remote OAuth transport code is not compiled into release binaries.
   - `AntigravityProvider::supports_oauth()` returns `false`, `available_sources()` returns `[Auto, Cli]`, `SourceMode::OAuth` fails immediately with a disabled error without network I/O, and `SourceMode::Auto` never invokes `RemoteFetcher`.
   - `apps/desktop-tauri/src/surfaces/settings/providers/sections/usageSourcePolicy.ts` exposes only `auto` and `cli` for `antigravity` (no `oauth` / `Google OAuth` option).
   - **Collision rule:** When `main` updates `rust/src/providers/antigravity/{mod,remote,offline_reason,legacy_status}.rs` or `usageSourcePolicy.ts`, keep remote OAuth disabled and omitted from the UI unless a developer explicitly chooses otherwise.
2. **Incomplete IDE `GetUserStatus` upgrade via official `agy` CLI (`personal` wins):**
   - When the local IDE language server returns `404` on `RetrieveUserQuotaSummary` and falls back to `GetUserStatus` with Gemini models omitted (only 3P Claude/GPT at 100%), `resolve_legacy_status_or_cli` upgrades the snapshot using the official `agy -p /usage --output-format json` command (`cli_fallback`) while preserving account email and plan from `GetUserStatus`.
   - When `GetUserStatus` already includes Gemini models or `agy` is not installed, the local `GetUserStatus` snapshot is kept.
   - When Gemini is omitted and the `agy` upgrade **fails** (2026-12-07, `4e266a91e`), the 3P-only snapshot is not published: the fetch fails with `IncompleteLocalStatus`, skips the CLI retry and offline history, and the shell keeps the last good snapshot once (`PreserveOnceThenSurface`). The CLI failure is logged at `WARN`. Without this, the Float Bar shows the placeholder `Claude 100%` until the next refresh.
   - Successful Antigravity fetches log `source` and static `endpoint` name at `INFO` level for debugging.

*Historical note (2026-08-19 to 2026-09-18):* earlier personal summary-first local parsing was superseded by `main` on 2026-09-18 before the 2026-11-28 rules above were added.

### 3. Fork identity and updater (`identity-updater`)

Canonical repo `junglesub/Win-CodexBar`, site `https://junglesub.github.io/Win-CodexBar/`. Keep `steipete/CodexBar` credit, `nesszer/Win-CodexBar` as read-only upstream-sync source, `Finesssee.Win-CodexBar` as Winget ID. Keep `scripts/gh-safe.sh` bound to `junglesub/Win-CodexBar` with repository-scoped `gh api` validation.

Release builds embed their commit SHA and compare it with the
`junglesub/Win-CodexBar` `personal-latest` tag. Startup and manual checks,
tray/pop-out banners, optional auto-download, and install-on-quit are active;
local development builds without an embedded SHA skip the check. The rolling
GitHub release and in-app updater therefore form one fork-specific channel.

### 4. Personal delivery (`release-ci`)

CircleCI release path removed. GitHub Actions `personal-release.yml` builds on `personal` and **replaces** the rolling `personal-latest` prerelease in place. Optional `irm … \| iex` installer (`scripts/install-personal.ps1`). `upstream-sync.yml` ff-only-updates `main` from `nesszer/Win-CodexBar` and opens a PR into `personal`. Hosted `pr-check.yml` was deleted then replaced with a slimmer personal workflow.

### 5. Float Bar background (`settings-ui`)

New settings: `floatBarBackgroundColor` (`#RRGGBB`, default `#FFFFFF`) and `floatBarBackgroundOpacity` (`0..=100`, default `8`). Independent of whole-window `floatBarOpacity`. Invalid colors normalize to white.

Later opt-in Float Bar options (all default off; zero visual change when off):
battery cells (`float_bar_battery_style`, `float_bar_battery_slots`,
`float_bar_battery_low_percent`), remaining-percent text
(`float_bar_show_remaining`), custom provider order
(`float_bar_follow_provider_order`), and a number instead of a battery cell when
a slot is exactly 100% remaining (`float_bar_battery_full_percent`).

The Float Bar settings section (`floatbar/SettingsSection.tsx`) sits in the Menu
tab and must use the same grouped layout as its neighbours: `SettingsGroup`,
trailing switch toggles, menu-style selects (2026-12-08, `cd28a322e`). When
upstream restyles the Menu tab or `FormControls.tsx`, migrate this section too.

---

## Collision map for a future `main` ← upstream, then `personal` ← `main`

Read this table when reviewing an upstream/`main` diff. “Same files” means textual conflict is likely; “same concept” means even a clean merge can be wrong.

| Area | Personal commits | Likely overlapping `main` files | Concept to preserve on personal |
| --- | --- | --- | --- |
| Float Bar pill | `7d060749` … `6c2703bb`, `7d57b026`, `ba637a40` | `FloatBar.tsx`, `FloatBar.css`, `FloatBar.test.tsx`, `usageWindows.ts` (still used on `main` and other surfaces) | Three used-% slots + cadence-less fallback; ignore `showAsUsed` on this surface; per-metric color; append countdown; `modelSpecific` fallback-only |
| Float Bar settings | `94e6bb24`, `ba637a40` | `settings.rs`, `raw.rs`, `commands/settings.rs`, `floatbar/mod.rs`, `bridge.ts`, `SettingsSection.tsx` | `provider_metrics` notifies overlay; background color/opacity independent of window opacity |
| Antigravity fetch | `bc595aaa`, `bb7b4a78`, `7d57b026` | `rust/src/providers/antigravity/mod.rs` | Summary-first Gemini 5h/weekly mapping; legacy fallback; CLI regex; no `model_specific` from summary |
| Updater | `acccc72e`, `6b04f5c6` | `App.tsx`, `AboutTab.tsx`, `tray_menu.rs`, `tray_bridge.rs`, `updater.rs`, `system.rs` | Keep the active `junglesub` `personal-latest` commit-SHA update channel; local dev builds skip checks |
| Identity / URLs | `acccc72e` | Cargo.toml, ISS/WiX, About, README*, PRIVACY | `junglesub` current; `nesszer` upstream-sync; `Finesssee` Winget; `steipete` credit |
| CI / release | `ca40b594` … `3b9df0a0`, `d2e164a3` | `.github/**`, `.circleci/**`, `docs/release/**`, `CONTEXT.md` | Keep `personal-release.yml`, `upstream-sync.yml`, `install-personal.ps1`. Decide whether to take upstream `pr-check.yml` (Blacksmith) or keep the slim personal one. Do not resurrect CircleCI as the personal publisher |
| Docs only | several README/spec commits | `README.md`, `ARCHITECTURE.md`, `PROVIDERS.md` | Personal README is fork-specific; architecture Float Bar paragraph is the three-window contract |

### Relatively independent (low product-logic risk)

- CodeRabbit (`.coderabbit.yaml`)
- `scripts/antigravity-doctor.ps1`
- Personal-release probe/rename/in-place publish iteration (`5b11cfcb`–`3b9df0a0`)
- Design specs under `docs/superpowers/` (unless you delete them in a merge)

### Surfaces **not** converted to three-window usage

Tray panel, pop-out, settings provider list, and CLI still follow shared/`main` usage-window helpers. A `main` change to `selectSingleMetricUsageWindow` affects those surfaces on personal too, but does **not** automatically change Float Bar. Do not “fix” Float Bar by restoring that helper unless you are intentionally reverting theme `float-bar-usage`.

---

## Suggested merge checklist

When `main` has new upstream commits:

1. Fast-forward `main` (this is what `upstream-sync.yml` already does with `--ff-only`).
2. Diff both branches against their merge base. The workflow lists every path changed by both branches in the sync PR as requiring a developer decision.
3. For each hit, decide **keep personal concept**, **take upstream concept**, or **re-implement personal concept on the new code**.
4. Highest-cost files if both sides touched them: `FloatBar.tsx`, `antigravity/mod.rs`, `settings.rs` / `raw.rs`, `App.tsx` / `AboutTab.tsx`, `.github/workflows/pr-check.yml`, `README.md`.
5. After merge, re-verify Float Bar slot classification (minutes bounds), Antigravity summary-then-fallback, the active fork-specific updater, and background color settings load.
6. Pass every post-merge consistency gate below before the sync counts as done.

### Post-merge consistency gates

Conflict review covers only paths Git could not merge. These gates cover drift
in paths Git merged silently. A sync is done only when every gate passes; a gate
that cannot run (for example, a test target that no longer compiles) fails.

1. **Land through the sync PR.** Merge upstream into `personal` only through the
   `sync/upstream` PR, and only after `pr-check.yml` is green. Never merge
   upstream locally and push it to `personal`: that skips gates 2–4.
2. **Every target compiles and passes.** `cargo clippy --workspace --all-targets
   -- -D warnings` and `cargo test --workspace` (both run in `pr-check.yml`).
   Upstream tests that build shared structs (`ProviderDetail`,
   `SettingsSnapshot`, …) must set every Personal-only field.
3. **Generated bindings come from the merged Rust.** Never keep upstream's copy
   of a file under `apps/desktop-tauri/src/types/generated`. Regenerate with
   `cargo test -p codexbar-desktop-tauri export_bindings`, require no diff
   (`scripts/local-check.ps1`), then `pnpm exec tsc --noEmit`.
4. **Snapshots match intentional behaviour.** Registry snapshot
   (`core::provider_registry_snapshot_tests`) and bridge wire-shape fixtures.
   Update a snapshot only for a recorded Personal rule.
5. **Personal UI follows upstream's shared patterns.** If upstream changed
   `FormControls.tsx`, a settings tab layout, or shared CSS tokens, migrate the
   Personal surfaces in that tab (see Concept 5) and attach a screenshot.
6. **Records cite evidence.** Every claim in a Sync resolution record names the
   command or test that proved it. Do not record an unverified claim.

The PR must use a normal merge commit. Do not squash or rebase it: preserving
`main` as an ancestor prevents later sync runs from reconsidering the same
upstream commits. Unresolved conflicts stay in Git's index and are never
committed as marker text; GitHub therefore blocks the PR until a developer
resolves and commits them.

---

## Sync resolution record — 2026-12-07

This merge brings `nesszer/Win-CodexBar` main at `0e1059c0b` into the Personal
history at `c85578475`. It includes the two commits after
`junglesub/sync/upstream` at `c286fa22c`.

- Float Bar keeps its 5-hour, weekly, and monthly slots, cadence-less fallback,
  battery style, pace detail, and separate fill opacity. The upstream weekly
  toggle is hidden in Personal because its weekly slot is already part of the
  fixed layout. The bar uses the shared Tauri event name for configuration refresh.
- Generated bridge definitions and wire fixtures include the Personal Float Bar
  settings and per-lane pace fields alongside upstream's cached-quota indicator.
  The CLI uses upstream's shared pace serializer and retains the Personal
  tertiary lane.
- Antigravity keeps local and official CLI usage sources. The legacy IDE
  response can still use the CLI to fill missing Gemini limits. The incoming
  managed-launch deadline tests cover a separate path.
- Fork identity, rolling updater, GitHub write guard, and personal delivery
  remain authoritative. The build script keeps the embedded release SHA and
  adopts upstream's worktree-aware Git metadata watches. Local CI checks the
  generated bridge files after the Rust export tests.

**Correction (2026-12-08):** this merge (`4ae401f8a`) was made locally, with
`personal` as the first parent, and pushed without the sync PR gate. The claims
above about generated bindings and fixtures were not true: `ProviderDetail.ts`
kept upstream's copy without the Personal lane fields, the Tauri test binary did
not compile (`providers_wire_shape_tests.rs`), the registry snapshot still listed
Antigravity OAuth, and the Float Bar settings section stayed on the old layout.
Fixed in `77cf72284`, `688964b5b`, and `cd28a322e`. The post-merge consistency
gates were added to prevent a repeat.

---
