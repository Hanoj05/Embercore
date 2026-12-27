# Decisions

Short notes on why things are built the way they are. Newest first.

## 2026-12-27 – A file turns on the 3D model
- Which computer gets the 3D model is no longer in the code, but in `~/.config/embercore/model` on that computer. So anyone
  can turn the model on.

## 2026-12-27 – Lights are set twice after login
- On the test computer they stayed dark after a cold start, although OpenRGB and the mainboard reported success. The same command
  a few seconds later, by hand, seemed to work. The real cause is not known.
- Undo: Call `restore_once` directly in `restore`, see `src/light.rs`.

## 2026-12-27 – Embercore creates the token file itself
- It is easier to fill in a file that is already there. It is never overwritten.

## 2026-12-27 – Lighting for all devices OpenRGB knows
- Until now it only knew one mainboard and one kind of memory. Others should be able to use it, too.
- Others see a list of their devices. The 3D model and the numbers of LEDs only apply to one computer.
- OpenRGB is given the number of a device from its own list, not the name: it also accepts parts of names and would hit
  devices with similar names.
- Only that one mainboard is asked afterwards whether it took the color. Most devices report nothing useful.
- Catch: Only tested with one computer.
- Undo: Nothing is committed from before, so there is no old version to go back to on GitHub.

## 2026-12-27 – Cooling takes the names from CoolerControl
- The names were fixed to the connectors of one mainboard. Elsewhere, "Radiator" would have been wrong, and an empty
  pump connector would have raised a false alarm.
- Embercore remembers which fans have ever been spinning. Only those can raise an alarm, and only when they are driven at
  20% or more: below that, many fans stop on purpose.
- Catch: A pump that has never been spinning while Embercore was open is not noticed.

## 2026-12-27 – The app only speaks English
- One text per place instead of two. Comments in the code and the names of scripts and switches stay German, as in Fundus.

## 2026-12-27 – License GPL-3.0, first private, then public
- The same license as Fundus. Everything is looked at on GitHub before others can see it.

## 2026-12-27 – No brand names in pictures
- The lettering on the 3D model is gone, and the game in the example data is made up.

## 2026-12-27 – One program for all systems
- It is built on Debian 13, which has the oldest libraries of all supported systems. GTK 4.18 and libadwaita 1.7 are enough.
- Unlike Fundus, Embercore does not look for new versions by itself. Nobody asked for it yet.
