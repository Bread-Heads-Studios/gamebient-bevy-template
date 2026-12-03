#!/bin/bash
# One-time setup: turn this template into a named game by replacing placeholder
# tokens, then remove this script. Run once, from the repo root.
#
#   ./init-game.sh "My Game" [OWNER/REPO]
#
# - "My Game"   display name / window title
# - OWNER/REPO  GitHub repo for release hosting (leave blank to fill in later)
set -euo pipefail

NAME="${1:-}"
REPO="${2:-OWNER/REPO}"
if [ -z "$NAME" ]; then
    echo "Usage: $0 \"My Game\" [OWNER/REPO]" >&2
    exit 1
fi

# Idempotency guard: refuse if the template tokens are already gone.
if ! grep -q 'gamebient-game' Cargo.toml 2>/dev/null; then
    echo "ERROR: template tokens not found in Cargo.toml — already initialized?" >&2
    exit 1
fi

# Derive slugs from the display name.
slug=$(echo "$NAME" | tr '[:upper:]' '[:lower:]' | sed -E 's/[^a-z0-9]+/-/g; s/^-+|-+$//g')
snake=$(echo "$slug" | tr '-' '_')
upper=$(echo "$NAME" | tr '[:lower:]' '[:upper:]')

echo "Name:  $NAME"
echo "Slug:  $slug   (crate, artifacts, wasm bundle)"
echo "Snake: $snake  (Rust identifier form)"
echo "Repo:  $REPO"
echo

# Files to rewrite. Prefer tracked files; fall back to a filtered find. Always
# skip binary assets and generated dirs.
if files=$(git ls-files 2>/dev/null) && [ -n "$files" ]; then
    :
else
    files=$(find . -type f \
        -not -path './.git/*' -not -path './target/*' -not -path './dist/*' \
        -not -name '*.png' -not -name '*.tar.gz')
fi

while IFS= read -r f; do
    [ -n "$f" ] || continue
    case "$f" in *.png | *.tar.gz) continue ;; esac
    [ -f "$f" ] || continue
    sed -i.gxbak \
        -e "s/gamebient_game/${snake}/g" \
        -e "s/gamebient-game/${slug}/g" \
        -e "s/GAMEBIENT GAME/${upper}/g" \
        -e "s/Gamebient Game/${NAME}/g" \
        -e "s#OWNER/REPO#${REPO}#g" \
        "$f" 2>/dev/null && rm -f "$f.gxbak" || true
done <<< "$files"

# A game calls the versioned reusable workflows from the template repo instead
# of carrying their logic. The template's own callers use local paths, so swap
# in the remote-calling ones (already renamed by the loop above) and drop the
# reusable files and the staging folder. See docs/reusable-workflows.md.
if [ -d tools/caller-workflows ]; then
    cp tools/caller-workflows/*.yml .github/workflows/
    rm -rf tools/caller-workflows
    rm -f .github/workflows/game-ci.yml .github/workflows/game-deploy.yml .github/workflows/game-release.yml
fi

echo "Done. Next steps:"
echo "  0. Fill in docs/game-brief.md (pitch, core loop, MVP <= 7 items)."
echo "     Then pick the game's ratio: set GAME_WIDTH / GAME_HEIGHT in src/display.rs"
echo "     (960x720 = 4:3, the default; 720x720 = 1:1; 720x960 = 3:4)."
echo "  1. cargo build         # refresh Cargo.lock with the new package name"
echo "  2. git add -A && git commit -m 'chore: initialize $NAME from template'"
echo "  3. Create the GitHub repo $REPO and push."
echo "  4. In Vercel: import the repo and set GH_TOKEN (fine-grained PAT, Contents: Read)."
echo "  5. Tag a release (git tag v0.0.1 && git push --tags) to build cartridge artifacts."
echo "  6. Before the first push and the first deploy: AGENTS.md, \"New game checklist\""
echo "     (re-record tests/fixtures/selftest-wasm.gxr once the sim is the game's own)."
echo

# Remove this script.
rm -- "$0"
echo "Removed init-game.sh."
