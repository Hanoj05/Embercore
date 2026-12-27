#!/bin/bash
# Builds, tests and packs the ready-made program, in a Debian 13 container:
#   podman run --rm -v "$PWD:/bau" -w /bau debian:13 .github/archiv-bauen.sh
# Of all systems in README.md, Debian 13 has the oldest libraries, so the program also runs on the newer ones.
set -euo pipefail
export DEBIAN_FRONTEND=noninteractive
apt-get update -q
# the packages from the table in README.md
apt-get install -qy --no-install-recommends ca-certificates \
    $(sed -n '/^| Debian 13/s/[^`]*`\([^`]*\)`.*/\1/p' README.md)
rustup default stable
# a folder of its own: cargo would not notice that a program lying there was built on another system
export CARGO_TARGET_DIR=$PWD/target/debian
./bauen.sh test --locked
./bauen.sh build --release --locked

archiv=$CARGO_TARGET_DIR/archiv
rm -rf "$archiv"; mkdir -p "$archiv/embercore"
cp -r "$CARGO_TARGET_DIR/release/embercore" install.sh data LICENSE "$archiv/embercore"
# the Rust packages inside the program want their licenses to be passed on
find ~/.cargo/registry/src -maxdepth 3 -type f \( -iname 'licen[cs]e*' -o -iname 'copy*' \) -exec tail -vn +1 {} + \
    > "$archiv/embercore/LICENSES-RUST"
tar -C "$archiv" -czf "embercore-$(uname -m).tar.gz" embercore
ls -l embercore-*.tar.gz
