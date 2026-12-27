#!/bin/bash
# Interface test: ./pruefen.sh [scene …], without arguments all of them at once: ruhig, spiel, knapp, echt.
# Every scene runs in an invisible GNOME session of its own. The pictures end up in target/bilder.
# "echt" measures the real computer, so its picture shows your apps. "knapp" shows the lighting page as others see it.
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")"
./bauen.sh build --features pruefung
bilder=$PWD/target/bilder; mkdir -p "$bilder"

wand=$(gsettings get org.gnome.desktop.background picture-uri-dark | sed "s/^'file:\/\///; s/'\$//") || wand=

pruefe() {
    local lauf; lauf=$(mktemp -d)
    if [[ $1 == echt ]]; then
        # a process of its own in a unit of its own, which the test may freeze and quit
        cp "$(command -v sleep)" "$lauf/embercoreprobe"
        systemd-run --user --quiet --collect --slice=app.slice --scope "$lauf/embercoreprobe" 60 &
    fi
    env -u DISPLAY -u WAYLAND_DISPLAY XDG_RUNTIME_DIR="$lauf" XDG_CONFIG_HOME="$lauf/config" GTK_A11Y=none GVFS_DISABLE_FUSE=1 GSETTINGS_BACKEND=memory \
        EMBERCORE_PRUEFUNG="$1" EMBERCORE_BILDER="$bilder" EMBERCORE_WAND="$wand" timeout 50 dbus-run-session -- mutter --headless --no-x11 \
        --wayland-display embercore-0 --virtual-monitor 1400x1000 -- bash -c \
        'WAYLAND_DISPLAY=embercore-0 GDK_BACKEND=wayland "$0"; kill $PPID' "$PWD/target/debug/embercore" > "$bilder/$1.log" 2>&1 || true
    rm -rf "${lauf:?}"
    echo "== $1"; grep -E '^(OK|FAIL|FERTIG|INFO)|panicked|(Gtk|Gdk|Gsk|Adwaita|GLib[A-Za-z-]*)-(WARNING|CRITICAL)' "$bilder/$1.log"
}

[[ $# -gt 0 ]] || set -- ruhig spiel knapp echt
for ablauf; do pruefe "$ablauf" & done
wait
cd "$bilder"
fertig=$(grep -lE '^FERTIG' "${@/%/.log}" | wc -l) || true
if [[ $fertig -lt $# ]] || grep -HE '^FAIL|panicked|(Gtk|Gdk|Gsk|Adwaita|GLib[A-Za-z-]*)-(WARNING|CRITICAL)' "${@/%/.log}"; then echo "Not everything passed."; exit 1; fi
echo "All $(cat "${@/%/.log}" | grep -c '^OK') checks passed."
