#!/bin/bash
# =============================================================================
# bot_twitch — deploy the Rust container image from Docker Hub.
#
# Runs ON the server, invoked by .github/workflows/deploy.yml over SSH with
# DEPLOY_TAG=<commit short SHA> exported. The image is built and pushed in CI
# (public repo gunlinuxloki/bot_twitch — no docker login needed here); this
# script pulls that exact tag, installs the three bot@twitch_* systemd units
# with the tag baked in, migrates token state into ./data and restarts them.
# Idempotent: safe to re-run.
#
# Replaces the previous native `uv run` deploy; the server no longer needs a
# Python toolchain or a local build.
# =============================================================================
set -euo pipefail

REPO_DIR="/home/loki/projects/bot/bot_twitch"
BRANCH="main"
IMAGE="gunlinuxloki/bot_twitch"
UNITS=("bot@twitch_getter" "bot@twitch_sender" "bot@twitch_worker")

cd "$REPO_DIR" || exit 1

TAG="${DEPLOY_TAG:?DEPLOY_TAG is required (commit short SHA)}"

# Enforce the real remote so `git fetch` always pulls this repo.
git remote set-url origin git@github.com:gunlinux/bot_twitch.git

# --- 1. Pull the deployed commit ----------------------------------------------
git fetch --all
git reset --hard "origin/$BRANCH"

# Guard: refuse to run if the checkout lacks the deploy artifacts.
for unit in "${UNITS[@]}"; do
    if [ ! -f rust/Dockerfile ] || [ ! -f "services/$unit.service" ]; then
        echo "ERROR: origin/$BRANCH lacks rust/Dockerfile or services/$unit.service — refusing to deploy." >&2
        exit 1
    fi
done

# The Docker units read secrets from .env on the host. The secret stays on the
# host, never in this repo.
if ! grep -q '^NATS_URL=' .env; then
    echo "ERROR: no NATS_URL in .env — add it before deploying." >&2
    exit 1
fi
if ! grep -qi '^DATABASE_URL=' .env; then
    echo "ERROR: no DATABASE_URL in .env — add it before deploying." >&2
    exit 1
fi

# docker --env-file does NOT strip quotes (unlike systemd EnvironmentFile);
# normalize any KEY="value" lines so the container gets clean env.
sed -i -E 's/^([A-Z_]+)="(.*)"$/\1=\2/' .env || true

# --- 2. Stop the native services before moving token state ---------------------
sudo systemctl stop bot@twitch_getter bot@twitch_sender bot@twitch_worker || true

# Token files are written at runtime by the getter and read by the sender;
# keep them in a host directory mounted into the containers at /data.
mkdir -p "$REPO_DIR/data"
for f in tokens.json channels_tokens.json; do
    if [ -f "$REPO_DIR/$f" ] && [ ! -f "$REPO_DIR/data/$f" ]; then
        mv "$REPO_DIR/$f" "$REPO_DIR/data/$f"
    fi
done

# --- 3. Pull the image ---------------------------------------------------------
docker pull "$IMAGE:$TAG" >/dev/null

# --- 4. Install the units with the commit-hash tag baked in --------------------
for unit in "${UNITS[@]}"; do
    sed -e "s|@IMAGE_TAG@|$TAG|g" \
        "services/$unit.service" | sudo tee "/etc/systemd/system/$unit.service" >/dev/null
done
sudo systemctl daemon-reload

# --- 5. Swap services -----------------------------------------------------------
for unit in "${UNITS[@]}"; do
    sudo systemctl enable "$unit.service"
    sudo systemctl restart "$unit.service"
done

echo "Deployment completed: $IMAGE:$TAG"
