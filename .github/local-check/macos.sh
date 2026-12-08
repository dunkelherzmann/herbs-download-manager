#!/bin/sh
# build.yml's macos job, run on the Mac when GitHub gives that job no runner. pr-land.sh (Herb's AI Coding Setup) runs
# this in the mac slot from the PR's checkout at its head, and counts a pass as the job's. Keep the job's steps here
# (tests/release/macos-standin.test.mjs). No looser picture tolerance: on this Mac no pixel may differ.
set -eu
[ "$(uname)" = Darwin ] || { echo "macos.sh: needs a Mac" >&2; exit 1; }
cd "$(dirname "$0")/../.."
export PATH="$HOME/.cargo/bin:$PATH"
app/scripts/build-mac.sh
scripts/test.sh
cargo clippy --workspace --all-targets
