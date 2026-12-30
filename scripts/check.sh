#!/bin/sh
# One headless gate for a prepared checkout. Fetch the locked dependencies once first.
set -eu
cd "$(dirname "$0")/.."
export CARGO_NET_OFFLINE=true
scratch=$(mktemp -d)
trap 'rm -rf -- "$scratch"' EXIT
export NVIM_LOG_FILE="$scratch/nvim.log"
export XDG_CONFIG_HOME="$scratch/config" XDG_STATE_HOME="$scratch/state"
export XDG_DATA_HOME="$scratch/data" XDG_CACHE_HOME="$scratch/cache"
unset WAYLAND_DISPLAY DISPLAY DBUS_SESSION_BUS_ADDRESS
# Only put the reference editor on PATH. Leave all other tools untouched.
reference=${ZETWERK_NVIM:-"$PWD/target/tools/nvim-0.12.7/bin/nvim"}
if [ -x "$reference" ]; then
    ln -s "$(realpath "$reference")" "$scratch/nvim"
    export PATH="$scratch:$PATH"
fi
if command -v nvim >/dev/null; then
    nvim --version | sed -n '1p'
else
    echo "Neovim is missing. Install the reference editor to run the comparison tests." >&2
    exit 1
fi
cargo fmt --all -- --check
python3 scripts/licenses.py
cargo clippy --locked --offline --workspace --all-targets -- -D warnings
cargo test --locked --offline --workspace --no-fail-fast
