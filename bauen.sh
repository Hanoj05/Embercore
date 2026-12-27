#!/bin/bash
# Builds or checks Embercore: ./bauen.sh [cargo arguments], without arguments "build --release".
# Fedora and systems based on it build in a container, all others with their own Rust.
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")"
[[ $# -gt 0 ]] || set -- build --release
. /etc/os-release

if [[ " $ID ${ID_LIKE:-} " != *' fedora '* ]]; then
    # the same versions as in Cargo.toml
    if ! pkg-config --print-errors --exists 'gtk4 >= 4.18' 'libadwaita-1 >= 1.7'; then
        echo 'Embercore cannot be built without these libraries, see "Building it yourself" in README.md.' >&2
        exit 1
    fi
    exec cargo "$@"
fi

# one image per Fedora version, so the libraries still match after a system upgrade
image=embercore-bau:$VERSION_ID
podman image exists "$image" || podman build --build-arg VERSION="$VERSION_ID" -t "$image" .
exec podman run --rm --security-opt label=disable -v "$PWD:/bau" -v embercore-cargo:/root/.cargo/registry -w /bau \
    "$image" cargo "$@"
