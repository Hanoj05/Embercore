#!/bin/bash
# Tries out the finished archive on a bare system, in a container:
#   podman run --rm -v "$PWD:/embercore:ro" debian:13 /embercore/.github/archiv-pruefen.sh
# Installs the packages README.md names for this system, then installs, opens, updates and removes Embercore.
set -euo pipefail
quelle=$(dirname "$(readlink -f "$0")")/..

if [[ ${1:-} != innen ]]; then
    . /etc/os-release
    echo "### $PRETTY_NAME"
    # the code under the heading of this system
    befehl=$(sed -n "/^#### ${NAME%% *}/,/^\`\`\`\$/p" "$quelle/README.md" | sed '1,/^```sh/d; /^```/d')
    case $ID in
        fedora) mehr='dbus-daemon weston glib2' schalter='-y --setopt=install_weak_deps=False' ;;
        arch) mehr='dbus weston glib2' schalter=--noconfirm; pacman -Syu --noconfirm ;;
        ubuntu | debian) mehr='dbus weston libglib2.0-bin' schalter='-y --no-install-recommends'; apt-get update -q ;;
        opensuse*) mehr='dbus-1-daemon weston glib2-tools' schalter='-y --no-recommends' ;;
    esac
    befehl=$(sed "1s/^sudo \([a-z]* [^ ]*\)/\1 $schalter/" <<< "$befehl")
    DEBIAN_FRONTEND=noninteractive bash -c "$befehl $mehr"

    export HOME=/tmp/heim XDG_RUNTIME_DIR=/tmp/lauf LANG=C.UTF-8
    export WAYLAND_DISPLAY=embercore-0 GDK_BACKEND=wayland GSK_RENDERER=cairo LIBGL_ALWAYS_SOFTWARE=1
    mkdir "$HOME"; mkdir -m 700 "$XDG_RUNTIME_DIR"
    weston --backend=headless --socket="$WAYLAND_DISPLAY" --idle-time=0 &> /tmp/weston.log &
    exec dbus-run-session -- "$0" innen
fi

cd "$HOME"
programm=$HOME/.local/bin/embercore
eintrag=$HOME/.local/share/applications/de.aislop.Embercore.desktop
set -E
trap 'echo "FAIL in line $LINENO: $BASH_COMMAND"' ERR
trap '[[ $? == 0 ]] || tail -n 30 embercore.log /tmp/weston.log' EXIT

warte() { local i; for i in {1..200}; do ! "$@" &> /dev/null || return 0; sleep 0.1; done; echo "Waited in vain: $*"; exit 1; }
fenster() { gdbus introspect --session -d de.aislop.Embercore -o /de/aislop/Embercore/window/1 | grep org.gtk.Actions; }

warte test -S "$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY"
tar -xzf "$quelle"/embercore-*.tar.gz
embercore/install.sh
[[ -x $programm ]] && grep -q "$programm" "$eintrag"
echo 'OK   installed'

"$programm" &> embercore.log & pid=$!
warte fenster
sleep 5
kill -0 "$pid"
if grep -E 'panicked|CRITICAL' embercore.log; then exit 1; fi
echo 'OK   opens and measures'

embercore/install.sh
kill -0 "$pid"
echo 'OK   an update leaves the open window alone'
kill "$pid"; wait "$pid" || true

"$programm" --light
echo 'OK   login without saved colors does nothing'

embercore/install.sh --entfernen
[[ ! -e $programm && ! -e $eintrag && ! -e $HOME/.config/autostart/de.aislop.Embercore.Licht.desktop ]]
echo "OK   removed. Everything works on this system."
