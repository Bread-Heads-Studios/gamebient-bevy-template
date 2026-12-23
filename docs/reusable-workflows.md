# Reusable workflows

CI, deploy and release logic lives in three reusable workflows in this repo.
A game carries three short caller files and pins a tag, so a workflow change is
one template PR plus a one-line tag bump per game.

| Reusable workflow | Caller file | What it does |
|---|---|---|
| `.github/workflows/game-ci.yml` | `ci.yml` | shellcheck, fmt, clippy, tests, content/look/size/entitlement checks |
| `.github/workflows/game-deploy.yml` | `deploy.yml` | wasm build (with the replay gate) and Vercel prebuilt deploy |
| `.github/workflows/game-release.yml` | `release.yml` | manual web/x86/pi build and GitHub Release |

The template's own `ci.yml`, `deploy.yml` and `release.yml` call the same files
by local path (`uses: ./.github/workflows/game-ci.yml`), so every template PR
exercises them. `tools/caller-workflows/` holds the remote-calling versions a
game gets; `init-game.sh` installs them and deletes the reusable files.

## What stays in the caller

GitHub does not let a called workflow own these (see "Why" below):
`on:` triggers and path filters, `concurrency:`, `permissions:` (release needs
`contents: write`), and the runner choice. The caller reads its own repo
variables and passes them in as inputs.

## Caller files

Copy the three files from `tools/caller-workflows/` (they are the source of
truth; shown here for orientation).

`.github/workflows/ci.yml`:

```yaml
name: CI
on:
  push:
    branches: [main]
    paths: ['**', '!docs/**', 'docs/build-and-release.md']
  pull_request:
    paths: ['**', '!docs/**', 'docs/build-and-release.md']
concurrency:
  group: ci-${{ github.ref }}
  cancel-in-progress: true
jobs:
  check:
    uses: Bread-Heads-Studios/gamebient-bevy-template/.github/workflows/game-ci.yml@workflows-v2
    with:
      runner: ${{ vars.GX_RUNNER || 'ubuntu-latest' }}
```

`deploy.yml` and `release.yml` are in `tools/caller-workflows/` and call
`game-deploy.yml@workflows-v2` and `game-release.yml@workflows-v2`.

### Inputs

`game-ci.yml`: `runner` (label or JSON array, default `ubuntu-latest`),
`timeout_minutes` (75), `cutter_test_modules` (`test_cut_clips`; Dive Rise and
Tire Stack pass `test_cut_clips test_trailer`), `look_2d_check` (true; Voidrunner
passes false, and so does any game on gamebient-kit v0.2.0 or later: the kit runs
that check), `asset_check_fail` (false: a string literal passed to an
asset `load` call in `src/` that names a file missing from `assets/` is a
warning; true makes it fail), `extra_test_commands` (shell, default empty).

`game-deploy.yml`: `production`, `vercel_org_id`, `vercel_project_id` (empty
skips the job), `runner`, `timeout_minutes` (45), `wasm_budget_mb` (6: the
deploy prints each bundle's brotli wasm size and fails above this; 0 only
prints), `metadata_gate` (true: the deploy fails first, before building, when
`assets/info.json` has `PLACEHOLDER`, a version ending `+unknown`, or a
`game_url` equal to `demo_url`); secret `VERCEL_TOKEN` via `secrets: inherit`.
Games pin `@workflows-v2`, so these gates apply to a game only once that tag
moves.

`game-release.yml`: `binary` (required, cargo bin name), `artifact_name`
(file prefix package.sh uses, default `binary`; BeerPong: `binary: table_titans`,
`artifact_name: table-titans`), `kiosk_manifest` (Gravestone Gauntlet: true).

Optional pieces are skipped, not failed: the shellcheck step ignores
`.claude/hooks/` when the game has none, and the extreme-content step runs only
when the game has the editor content kit (`src/game/content/saved.rs` exists,
checked with `hashFiles`). That guard is automatic rather than an input because
the kit's presence is a fact about the repo, so a per-game `extreme_content_check`
setting could only drift from it (new games from the template have the kit and
keep the check with no configuration). A game that has the kit but is missing
a piece the script edits still fails loudly. `tools/test_game_size.sh` accepts
any sanctioned `src/display.rs` size (960x720, 720x720, 720x960, or legacy 1280x720).

A game needs `tools/wasm-bindgen-version.sh`, `rust-toolchain.toml` and the
`tools/test_*.sh` scripts the CI workflow runs. A game missing one fails loudly:
that is a missed template rollout, not something to skip.

## Bumping the tag

In each game, change `@workflows-v2` to the new tag in all three caller files
(or leave it alone for compatible changes: see the release process). One PR per
game.

## Adding a game-specific job

Add it to the caller file next to `check`; it is ordinary workflow YAML:

```yaml
jobs:
  check:
    uses: Bread-Heads-Studios/gamebient-bevy-template/.github/workflows/game-ci.yml@workflows-v2
    with:
      runner: ${{ vars.GX_RUNNER || 'ubuntu-latest' }}
  my-extra:
    runs-on: ${{ vars.GX_RUNNER || 'ubuntu-latest' }}
    steps:
      - uses: actions/checkout@v4
      - run: ./tools/my-check.sh
```

For a one-liner after the standard tests use `extra_test_commands` instead.

## Releasing a new workflows tag

1. Merge the workflow change to template `main`; the template's CI ran it.
2. Compatible change (new optional input with a default, a fix): move the
   floating major tag: `git tag -f workflows-vN <sha> && git push -f origin workflows-vN`.
   Games pick it up on their next run. Pushing tags is a deliberate owner step.
3. Breaking change (removed or renamed input, new required input or secret):
   create the next tag (`workflows-v2`, then `-v3`), then one PR per game moves
   the caller files.
   `workflows-v2` is a fresh tag, not a move of `workflows-v1`: it makes the CI
   fixes below (they change what runs in games already pinned to v1) and leaves
   v1 untouched. Push it right after the PR merges: `git tag workflows-v2 <merge-sha>
   && git push origin workflows-v2`.
4. For a risky change, test first from a game branch with `@<branch>` or a
   full SHA, which is also the safest pin if you want immutability.

## Why it is built this way (GitHub docs)

Sources: [reusing workflows](https://docs.github.com/en/actions/how-tos/reuse-automations/reuse-workflows),
[reusable workflow reference](https://docs.github.com/en/actions/reference/workflows-and-actions/reusing-workflow-configurations),
[workflow syntax](https://docs.github.com/en/actions/reference/workflows-and-actions/workflow-syntax),
[contexts](https://docs.github.com/en/actions/reference/workflows-and-actions/contexts).

- **Access:** private repos can call reusable workflows in a public repo; the
  caller's Actions settings must allow it.
- **`vars`:** the docs say only that `vars` is allowed in a caller's `with:` and
  is how to share variables across workflows. They do not state whose variables
  a called workflow reads, so nothing here relies on it: `GX_RUNNER` and the
  Vercel ids are inputs the caller fills from its own `vars`.
- **`secrets: inherit`:** passes all of the caller's secrets, across repos in
  the same organization. Only to the directly called workflow.
- **`github` context** is the caller's, so `actions/checkout` checks out the
  caller's repo and ref, `github.repository` is the game, and `github.token`
  is the caller's token.
- **`runs-on`:** the calling job cannot set `runs-on`; the called job can, and
  `inputs` and `vars` are allowed in it. The docs do not show a JSON-array
  example; `game-ci.yml` uses `fromJSON` only when the input starts with `[`.
  Self-hosted runners in the caller's org are available to the called workflow.
- **Concurrency / permissions:** the called workflow inherits the caller's
  `github.workflow`, so a shared `cancel-in-progress` group would cancel the
  caller: keep `concurrency:` in the caller. `GITHUB_TOKEN` permissions can only
  be downgraded by the called workflow: release grants write in the caller.
- **Limits:** 10 nesting levels, 50 unique reusable workflows per file; workflow
  `env` is not propagated either way (jobs set their own `env`).
