---
name: generating-cartridge-metadata
description: Use when filling in, fixing, or reviewing a Gamebient game's assets/info.json before it is minted or published on the ColecoVision GX marketplace, or when a game's metadata shows a placeholder description, a dead or wrong Vercel host, a 1x1 cartridge.png, or a binary_url that 404s
---

# Generating Cartridge Metadata

## Overview

`assets/info.json` is what the marketplace mints and what the website reads to
launch the game. It must be true on the live site the day it is minted. The
file has a fixed shape; the work is filling four things well (description,
genre, tags, host), letting `tools/store-assets.sh` write the fields it owns,
and verifying every URL.

The shape is the template's own `assets/info.json`; what the site does with
each field is "Metadata contract" in the website repo's `docs/publish-api.md`.
When this page and those two disagree, they win.

## The contract

`info.json` IS this, and only this, 4-space indented. `<host>` is the game's
production host on Vercel (step 2 finds it) and `<slug>` its crate name:

```json
{
    "name": "Grand Theft Otto",
    "description": "A top-down GTA parody in which you steal nothing. You are Otto Kleinschmidt, tax auditor: hunt petty crimes, write them in your notebook, and file the report before your own jaywalking earns five wanted stars.",
    "image": "https://<host>/assets/cartridge.png",
    "external_url": "https://ColecoVisionGX.com",
    "attributes": [
        { "trait_type": "Genre", "value": "Bureaucratic Crime Parody" },
        { "trait_type": "Platform", "value": "Web" },
        { "trait_type": "Players", "value": "1" },
        { "trait_type": "Developer", "value": "Bread Heads Studios" },
        { "trait_type": "Developer URL", "value": "https://ColecoVisionGX.com" },
        { "trait_type": "Tags", "value": "arcade, parody, top-down, comedy" }
    ],
    "properties": {
        "files": [
            { "uri": "https://<host>/assets/cartridge.png", "type": "image/png" }
        ],
        "category": "game",
        "game_url": "https://<host>/full/",
        "demo_url": "https://<host>",
        "verify_url": "https://<host>/verify.zip",
        "binary_url": "https://<host>/assets/<slug>.tar.gz",
        "binary_type": "bevy-tar",
        "aspect": "4:3",
        "marquee": "https://<host>/assets/marquee.png",
        "bezel": "https://<host>/assets/bezel.png",
        "screenshots": ["https://<host>/assets/screenshots/01.png"],
        "trailer_url": "https://<host>/assets/trailer.mp4",
        "version": "1.0.0+abc1234",
        "released_at": "YYYY-MM-DD"
    }
}
```

Written by hand:

| Field | Rule |
|-------|------|
| `description` | One or two sentences, 20–45 words: the hook, then the core loop, in the game's own voice. Facts come from `docs/game-brief.md` (pitch, core loop) when present, README, design spec, and in-game copy. |
| `Genre` | A recognizable genre phrase of one to three words, specific to this game ("Rail Shooter", "Rhythm Fighter", "Arcade Golf", "Arena Eater"), never bare "Arcade" when something truer exists. |
| `Players` | "1" or "2" as the game actually supports. |
| `Developer`, `Developer URL` | The studio name and an https URL for it. Ask when the game is not the studio's own. |
| `Tags` | Three to five lowercase tags, comma-separated (the site reads at most eight), `arcade` among them. |
| extra attributes | Only a gameplay fact a player cares about (`Missions: 5`, `Holes: 9`). Nothing else. |
| `image`, `files[0].uri` | Identical; both `https://<host>/assets/cartridge.png`; the file must be a real 768x1024 PNG, not the 1x1 placeholder. |
| `demo_url` | `https://<host>`, the host root. It serves the demo bundle and every public file (`assets/`, `verify.zip`). |
| `game_url` | `https://<host>/full/`, with the trailing slash. The full bundle; the game's `middleware.ts` answers 403 there unless the URL carries an owner's token, which the website appends. Never the host root: that would hand owners the demo. |
| `verify_url` | `https://<host>/verify.zip`; `build_web.sh` publishes it at the host root. |
| `binary_url` | `https://<host>/assets/<tarball>` where `<tarball>` is the flat cartridge name in `release.yml` and `fetch-cartridge.sh`'s `ASSET=`. All three must agree. |
| score fields | Only for a game where a lower score wins or the score is not points: `score_order`, `score_label`, `score_format` as the website's `docs/publish-api.md` defines them, matching `HIGHER_SCORE_IS_BETTER` in `src/game/scoring.rs`. Set them before the game's leaderboard fills. |

A game with no `middleware.ts` and no `demo` feature in `Cargo.toml` has not
taken the demo/full split and has no `/full/` to point at. Port it first
("Demo and full bundles" in `AGENTS.md`); do not publish it with `game_url`
at the host root, which gives the whole game away on the demo page.

Written by `tools/store-assets.sh` (run it; do not type these):

| Field | Rule |
|-------|------|
| `aspect` | `"4:3"`, `"1:1"` or `"3:4"`: the ratio of `tools/game-size.sh` (960x720, 720x720, 720x960). `"16:9"` only for a game not converted yet. The site sizes the player from this before the game loads, so a wrong value letterboxes the game. |
| `marquee` | `https://<host>/assets/marquee.png`, a real 1080x360 PNG of this game's marquee. The key is absent when the game has no marquee of its own: the cabinets then show the shared ColecoVision GX marquee. The template ships without it. |
| `bezel` | `https://<host>/assets/bezel.png`, a real 1920x1920 PNG of this game's bezel. Absent when the game has none. The template ships without it. |
| `screenshots`, `trailer_url` | Cut from a `tools/record.sh` capture (the `recording-game-footage` skill) into `assets/screenshots/` and `assets/trailer.mp4`. |
| `version` | `<Cargo.toml version>+<commit>`. A value ending in `+unknown` is the template's placeholder. |
| `released_at` | `YYYY-MM-DD`, only with `--released-at`. It is the day the game was released on chain; for a game already published, the website repo's `scripts/game-release-date.mjs <name-or-pda>` prints it. |

`store-assets.sh` builds every asset URL from `demo_url`, so fix the host
before running it. It can also write `Developer`, `Developer URL` and `Tags`
(`--set-developer`, `--set-developer-url`, `--set-tags`) and ends by listing
whichever of those and `released_at` are still unset.

## Process

1. Read README, `docs/` specs, and the title/how-to-play copy in `src/ui/`.
2. Find the live host. The host in the file is whatever `init-game.sh` derived
   from the game's name, `<slug>.vercel.app`, and that is a guess: Vercel
   gives the name to whoever claimed it first, so it can be a suffixed host
   (`<slug>-kappa`) or a stranger's site that answers 200. Read the real one
   from the game's last production deploy:
   ```bash
   gh variable list -R <owner>/<repo>     # no VERCEL_PROJECT_ID: never deployed, there is no host yet
   id=$(gh run list -R <owner>/<repo> --workflow Deploy --branch main --status success -L 1 --json databaseId -q '.[0].databaseId')
   gh run view -R <owner>/<repo> "$id" --log | grep -m1 -o 'Aliased.*'
   ```
   Then prove that host serves this game, not merely that it answers:
   ```bash
   curl -s https://<host>/assets/info.json | python3 -c 'import json,sys; print(json.load(sys.stdin)["name"])'
   ```
   must print this game's `name`. HTML, another name, or an error means the
   host is not this game's. If the game has never been deployed, stop and say
   so: the metadata cannot be finished until its Vercel project exists and a
   `Deploy` run on `main` has succeeded (what that needs is in the header of
   `.github/workflows/deploy.yml`). Probe the production alias only; preview
   deployment URLs are behind Vercel's sign-in.
3. Read the tarball name from `release.yml` and `fetch-cartridge.sh`; use exactly that.
   `fetch-cartridge.sh`'s `REPO=` must name the game's own repo, not `OWNER/REPO`.
4. Write the file to the contract above. Validate: `python3 -m json.tool assets/info.json`.
5. Check the cover: `file assets/cartridge.png` reports 768 x 1024 **and** the
   image, when Read, carries no "PLACEHOLDER" notice. Otherwise the cover is
   not done; use `designing-cartridge-covers` before calling the metadata ready.
6. Check the ratio, the cabinet art and the store media:
   - `tools/game-size.sh` prints the game's size; `aspect` is that size as a
     ratio. Run `tools/store-assets.sh` to write it rather than typing it
     (it needs a `tools/record.sh` capture in `build/record/`; `--dry-run`
     shows what it would write).
   - `grep -l PLACEHOLDER tools/marquee.svg tools/bezel.svg` prints nothing
     once the art is designed. A file it prints is still the template's
     placeholder: either design it (`designing-cartridge-covers`,
     frame-art.md) or leave `assets/marquee.png` / `assets/bezel.png`
     unwritten (delete them if present) and re-run `tools/store-assets.sh`,
     which removes the key so the shared art is used.
   - When the keys are present, `file assets/marquee.png assets/bezel.png`
     reports 1080 x 360 and 1920 x 1920.
   - `grep -n PLACEHOLDER assets/info.json` prints nothing, and `version` does
     not end in `+unknown`.
7. Report which URLs resolve and which do not. The marketplace mints what the
   *deployed* host serves, so curl the live copies, not the local files:
   - `https://<host>/assets/info.json` equals the local file, and
     `https://<host>/assets/cartridge.png` is the real cover, not a stub
     awaiting a deploy. A change reaches the host only when it is on the
     game's `main` and the `Deploy` workflow run for it has succeeded.
   - `curl -sI https://<host>/full/` is **403 with `x-gx-entitlement: missing`**.
     That is the gate working. A 404 or a 200 there is a fault: the full
     bundle or the middleware is not deployed.
   - `verify_url`, every `screenshots` entry, `trailer_url`, and `marquee` and
     `bezel` when set, are 200. A URL that 404s must not be minted.
   - `binary_url` 404s until the game has a GitHub Release carrying the
     tarball (the release workflow is run by hand) and a `Deploy` run after
     it. That is expected for a web-first game; say so. The deploy job
     fetches the tarball with the workflow's own token, so there is no token
     to set in Vercel.

## Common mistakes

| Mistake | Fix |
|---------|-----|
| Three-sentence description listing every unit, mode, and upgrade | Hook + loop, ≤45 words. The store page has the README for the rest. |
| Adding `Engine`, `Controls`, `Input`, `Lives`, `Mode` traits | Delete. The fixed six plus at most one gameplay fact. "Built with Bevy" is never a selling point. |
| Genre left as the template's "Arcade" | Name the actual genre. |
| Host taken from the folder name, or left as `init-game.sh` wrote it | Read it from the `Deploy` run and check the served `name` (step 2). |
| Calling a host good because it answers 200 | A stranger's site answers 200 too. The served `info.json` must carry this game's `name`. |
| `game_url` set to the host root, or `demo_url` set to `/full/` | `demo_url` is the root, `game_url` is `<host>/full/`. Swapped, owners get the demo and the store page gets a 403. |
| Reporting `game_url` as broken because it is 403 | 403 with `x-gx-entitlement: missing` is correct. |
| Building `image`, screenshots or any asset URL under `/full/` | Public files live at the host root; everything under `/full/` is gated. |
| `image` pointing at a marquee PNG or a title screenshot | Point at `cartridge.png`, the 768x1024 cover. The marquee goes in `properties.marquee`. |
| Reformatting to 2-space or compact JSON | Keep the fleet's 4-space style so diffs stay small. |
| `aspect` left at the template's `"4:3"` in a 1:1 or 3:4 game | Run `tools/store-assets.sh`; it writes the ratio from `src/display.rs`. |
| `marquee` / `bezel` pointing at placeholder art | Design the art, or delete the PNGs and let `store-assets.sh` remove the keys. |
| `marquee` / `bezel` set but the PNG is not in `assets/` | The URL will 404 and native cabinets will not find the file. Render with `tools/frame-art.sh` and commit the PNGs. |
| Looking for a missing `GH_TOKEN` in Vercel when `binary_url` 404s | No such token is needed. Check that a GitHub Release with the tarball exists and that a `Deploy` run happened after it. |
