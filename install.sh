#!/bin/bash
# Installs or updates Embercore for the current user, without root. Takes the ready-made program next to this script;
# in the source code there is none, so it builds Embercore first.
#   ./install.sh              install, also for updates
#   ./install.sh --entfernen  remove it
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")"

id=de.aislop.Embercore
share=${XDG_DATA_HOME:-$HOME/.local/share}
start=$HOME/.local/bin/embercore
desktop=$share/applications/$id.desktop
autostart=${XDG_CONFIG_HOME:-$HOME/.config}/autostart/$id.Licht.desktop
icon=icons/hicolor/scalable/apps/$id.svg

case ${1:-} in ''|--entfernen) ;; *) sed -n '2,5s/^# *//p' "$0"; exit 1 ;; esac

if [[ ${1:-} == --entfernen ]]; then
    rm -f "${start:?}" "${desktop:?}" "${autostart:?}" "${share:?}/${icon:?}"
    update-desktop-database -q "$share/applications" 2>/dev/null || true
    echo 'Embercore is removed. Its settings are still in ~/.config/embercore.'
    exit
fi

programm=./embercore
if [[ ! -f $programm ]]; then ./bauen.sh; programm=target/release/embercore; fi
if ldd -r "$programm" 2>&1 | grep -E 'not found|undefined symbol'; then
    echo 'These libraries are missing or too old, see https://github.com/Hanoj05/Embercore#installing'
    exit 1
fi
install -D "$programm" "$start.neu"
mv -f "$start.neu" "$start"  # in one step, an open Embercore keeps running
install -Dm644 "data/$icon" "$share/$icon"
# newer than an existing icon-theme.cache, otherwise that one still counts and does not know the logo
touch "$share/icons/hicolor"
mkdir -p "$(dirname "$desktop")" "$(dirname "$autostart")"
sed "s|@START@|\"$start\"|" "data/$id.desktop" > "$desktop"
sed "s|@START@|\"$start\"|" "data/$id.Licht.desktop" > "$autostart"
update-desktop-database -q "$share/applications" 2>/dev/null || true
echo 'Done. You find Embercore among your apps.'
