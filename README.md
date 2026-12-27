# Embercore

A task manager for Linux, written in Rust with GTK 4 and libadwaita. It tells you in plain words what slows your computer
down, lets you rewind the last five minutes, and has your fans and lights in the same window. Made for GNOME, it also opens
on other desktops.

> [!WARNING]
> **Embercore is made by AI.** Claude, an AI by Anthropic, wrote the code, the tests and these texts. A human decides what
> gets built, but do not assume that a human has checked every line. Embercore can quit your apps, so save your work first.

![Performance: what is going on, the last five minutes, readings and apps](Vorschau.png)

(Pictures with example data)

## Current status

| Area | Status |
|---|---|
| Performance | complete. Graphics cards: only the first NVIDIA card |
| Cooling | shows readings from CoolerControl, changes nothing. Tested on one computer |
| Lighting | tested with one computer. Other devices should work, but nobody has tried them yet |
| Fedora with GNOME | used on a real computer |
| Arch, Ubuntu 26.04, Debian 13, openSUSE Tumbleweed | tested in containers, not yet on real computers |

## What it does differently from btop

- **Plain words:** At the top you read what slows things down right now (heat, memory, graphics memory, processor, disk,
  graphics card) and which app is behind it.
- **Rewind:** Move the mouse over the history and the whole page shows that moment, processes included. A click holds it,
  Esc or "Back to now" returns. It goes back five minutes.
- **Apps instead of processes:** All processes of a browser are one row, Steam games have their name and picture. Click a
  row to see its processes, and its share in the history.
- **Freeze:** Pauses an app without closing it, and lets it continue later.
- **A calm list:** While the mouse is over the list, no row jumps away.
- **Cooling and lighting** in the same window, see below.

## Installing

Embercore is ready-made for 64-bit PCs (x86-64). For other computers, you can [build it yourself](#building-it-yourself).

### 1. Get the libraries

Pick your system. Ubuntu 24.04 and everything based on it, like Linux Mint 22, is too old.

#### Fedora and systems based on it, like Bazzite and Silverblue

With GNOME, everything is already there. With other desktops:

```sh
sudo dnf install gtk4 libadwaita
```

On systems with a read-only base, use `rpm-ostree install --allow-inactive` instead of `sudo dnf install` and restart
afterwards.

#### Arch and systems based on it

```sh
sudo pacman -S --needed gtk4 libadwaita
```

#### Ubuntu 26.04

```sh
sudo apt install curl libgtk-4-1 libadwaita-1-0
```

#### Debian 13

```sh
sudo apt install curl libgtk-4-1 libadwaita-1-0
```

#### openSUSE Tumbleweed

```sh
sudo zypper install curl libgtk-4-1 libadwaita-1-0
```

#### Other systems

You need GTK ≥ 4.18 and libadwaita ≥ 1.7. The installer says which libraries are missing or too old.

### 2. Install Embercore

```sh
curl -L https://github.com/Hanoj05/Embercore/releases/latest/download/embercore-x86_64.tar.gz | tar -xz
embercore/install.sh
```

This installs Embercore for the current user, without root. Run the same two lines again to update, Embercore does not look
for new versions by itself. To remove it: `embercore/install.sh --entfernen`

To open it with Ctrl+Shift+Esc like on Windows: GNOME Settings → Keyboard → Custom Shortcuts, with the full path of
`~/.local/bin/embercore` as the command.

## Cooling

Shows temperatures, fan speeds and how hard the fans are driven, all from
[CoolerControl](https://gitlab.com/coolercontrol/coolercontrol) (written for version 5.2.1 on `localhost:11987`).
Embercore only reads. The fans are still controlled in CoolerControl.

![Cooling: temperatures, fans and pump](Vorschau-Kuehlung.png)

Set it up once:

1. In CoolerControl, under Access → Access Tokens, create a token **without** "Write Access" and copy it.
2. Paste the token into the file `~/.config/embercore/coolercontrol-token` and save. Embercore has already created it with
   a note where the token goes, and only you can read it. To open it: `xdg-open ~/.config/embercore/coolercontrol-token`

If others can read the file, Embercore does not use it and tells you so.

- **Names** come from CoolerControl. Rename a fan there and restart Embercore.
- **Empty connectors** stay hidden. A fan shows up as soon as it spins for the first time, and Embercore remembers it in
  `~/.config/embercore/fans`.
- **Warning:** If a fan you have used before stands still although it is driven at 20% or more, its card turns red and the
  tab gets a warning sign. So a pump that is already dead when you open Embercore is noticed, too.
- If you took a fan out for good, delete `~/.config/embercore/fans`. Embercore then learns your fans again.
- The fans of the graphics card are only shown, without a warning.

## Lighting

Sets everything [OpenRGB](https://openrgb.org) knows to a fixed color: mainboard, memory, fans, keyboard and more. OpenRGB
must be installed (as an AppImage in `~/AppImages` or `~/Applications`, as a package or as a Flatpak) and closed.

![Lighting: list of devices with their colors](Vorschau-Licht.png)

"Find lights" asks OpenRGB what is there. Pick a device or everything, pick a color, then "Apply". Only then something
changes, which takes a few seconds.

- Devices get the mode "Static". Those that do not have it get "Direct", and devices with neither are grayed out.
- Something stays dark? Mainboards do not know how many LEDs hang on a connector. Set the number in OpenRGB once.
- OpenRGB cannot read back the color of most devices, so check for yourself that everything is lit.
- Embercore remembers the colors in `~/.config/embercore/lights` and sets them again after every login, twice within a
  few seconds, because some hardware ignores the first try right after switching on. Nothing is stored in the devices
  themselves. By hand: `embercore --light`. What happened after login: `journalctl --user -b | grep Lights`
- To forget a device, delete its line in that file. To turn this off for all:
  `rm ~/.config/autostart/de.aislop.Embercore.Licht.desktop`. The next update turns it on again.

A 3D model can take the place of the list. It shows one particular PC with lit fans, pump and memory, so it is off by
default. To turn it on, write the names of your mainboard and your memory into `~/.config/embercore/model`, one per line and
exactly as OpenRGB shows them, then restart Embercore. If connectors of the mainboard stay dark, add a line for each with its
name in OpenRGB and the number of LEDs, for example `ARGB1 24`.

![Lighting with the 3D model](Vorschau-Modell.png)

## Keys

| Key | What it does |
|---|---|
| just type, Ctrl+F | search for an app, process or PID |
| Ctrl+1, Ctrl+2, Ctrl+3 | Performance, Cooling, Lighting |
| ← → (after a click on the history or the model) | go back and forth, turn the model |
| Esc | back to now |
| Ctrl+W | close |

## Good to know

- Percentages are for the whole computer: with 20 threads, 5% is one full thread.
- Memory only counts what belongs to a process alone, without shared and swapped memory.
- The history starts with Embercore and is not saved.
- You can only quit and freeze your own processes. Before every signal, Embercore checks that the PID still belongs to the
  same process.
- Frozen apps stay frozen even if you close Embercore. GNOME may then say that they do not respond.
- Embercore sends nothing to the internet.

## What is missing

Network per app (needs root), graphics cards other than the first NVIDIA card, free disk space, battery, changing
priorities, a light theme. It does not run over SSH, btop is still better for that.

## Its own footprint

Measured on 2026-12-25 on a desktop computer, at the same time for 45 seconds, with Embercore visible on the page "Performance":

| | Processor (share of one core) | Memory (PSS) | measures |
|---|---|---|---|
| Embercore | 1.27% | 111 MB | every second |
| btop | 0.56% | 27 MB | every 2 seconds (default) |

Per measurement both are about equal, but overall btop is more economical. While its window is covered or minimized,
Embercore draws nothing and only keeps measuring.

## Building it yourself

This takes a few minutes. You need Rust ≥ 1.92 and these packages:

| System | Packages |
|---|---|
| Fedora and systems based on it | `git podman` |
| Arch | `git base-devel rust gtk4 libadwaita` |
| Ubuntu 26.04 | `git cargo libgtk-4-dev libadwaita-1-dev` |
| Debian 13 | `git gcc rustup libgtk-4-dev libadwaita-1-dev`, then run `rustup default stable` |
| openSUSE Tumbleweed | `git cargo gtk4-devel libadwaita-devel` |

```sh
git clone https://github.com/Hanoj05/Embercore.git
cd Embercore
./install.sh    # builds Embercore and installs it
```

On Fedora, Embercore is built in a Podman container, so you do not have to install Rust. The first build creates the image
`embercore-bau:<Fedora version>` (about 1.4 GB) and the volume `embercore-cargo`. To get rid of them:
`podman rmi embercore-bau:45; podman volume rm embercore-cargo`.

## Where to find what

| File | Purpose |
|---|---|
| `src/sample.rs` | Measures and assigns processes to apps, without any interface |
| `src/verdict.rs` | The sentence at the top: what slows things down? |
| `src/metric.rs` | Readings, units, scales |
| `src/draw.rs` | History, rings, bars, fans, colors, background |
| `src/cooling.rs`, `cooling_view.rs` | Cooling: asking CoolerControl, and the page |
| `src/light.rs`, `light_view.rs` | Lighting: calling OpenRGB, and the page |
| `src/model.rs` | Puts the PC model together in the chosen colors |
| `src/table.rs` | List, freezing, quitting |
| `src/window.rs`, `style.css` | Window, history, look |
| `modell/` | The PC model and how it is rendered |
| `.github/` | Builds, tests and publishes new versions |

The comments in the code are in German.

## Tests

```sh
./bauen.sh test    # function tests: measuring, sentences, CoolerControl, OpenRGB
./pruefen.sh       # uses the interface in invisible sessions, needs mutter; pictures are in target/bilder

# builds the archive for everyone, then installs, opens and removes it on a bare system, here Debian 13
podman run --rm --security-opt label=disable -v "$PWD:/bau" -w /bau debian:13 .github/archiv-bauen.sh
podman run --rm --security-opt label=disable -v "$PWD:/embercore:ro" debian:13 /embercore/.github/archiv-pruefen.sh
```

No test touches your real lights.

## Rendering the PC model

`modell/pc.py` builds the PC in Blender, `rendern.py` renders it from 25 angles, `packen.py` turns that into
`modell/pc.dat`. With a dedicated graphics card this takes about five minutes:

```sh
mkdir -p target/modell
flatpak run --filesystem="$PWD" org.blender.Blender -b --factory-startup -P "$PWD/modell/rendern.py" -- "$PWD/target/modell" 900 96
python3 modell/packen.py target/modell modell/pc.dat && ./bauen.sh
```

If the graphics memory is not enough, add `0,1,2 cpu`: only these angles, on the processor.

## Publishing a new version

`./veroeffentlichen.sh 1.1.0` raises the version number and pushes. GitHub builds the program, tries it out on all systems
from [Installing](#installing) and only then publishes it.

## Documentation

- [Roadmap](docs/roadmap.md) – what is done and what is next
- [Decisions](docs/decisions.md) – why things are built the way they are

## License

Copyright © 2026 Hanoj05. Embercore is under the [GPL-3.0](LICENSE): You may use, change and share it. If you share a changed
version, share its source code under the same license.
