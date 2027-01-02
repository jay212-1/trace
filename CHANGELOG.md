# Changelog

## 0.2.2

- Windows: the installer does not open Trace afterwards when Showtime Suite asks it not to (`/START=0`).

## 0.2.1

- NDI as a kind of video connection: it fits every network socket, passes through network switches and is
  packed as a network cable.
- NDI devices in the library: camera, production computer and converters from and to HDMI and SDI.
- Several cables in one network socket: the check asks for a network switch, not for a splitter.

## 0.2.0

- Racks: a new page shows racks from the front with numbered units. Devices are dragged in from the library or
  from the plan and moved from slot to slot; halves and thirds sit side by side, nothing can overlap. What goes
  into a rack is in the plan too, with its cables, and the panel lists every cable that leaves the rack.
- Rack parts: blank and vent panels, shelves, drawers, light, power strip and patch panels.
- "Keep in my racks" keeps a rack with its devices and the cables between them for every plan; a click puts it
  into the plan with an area around it.
- Racks are printed on pages of their own.
- Every device can have a rack size (height, and full, half or third width).
- USB interfaces in the library: general ones for audio, HDMI, SDI, MIDI and DMX, a hub, and models by
  Focusrite, RME, MOTU, Behringer, Elgato, Magewell and ENTTEC.
- Computers have USB ports for them. USB is one kind of cable now: no more warnings about adapters between USB
  sockets. MIDI and DMX sockets of a USB interface pass on to its USB socket.
- In small windows the title no longer lies under the buttons.

## 0.1.1

- Ready to be released like the other suite apps: `release.sh`, the installer for Windows, the archive for Linux
  and `install.sh`.

## 0.1.0

The first version.

- Drawing: devices with named ports, cables from port to port that find their way around the devices,
  areas, several sheets (a device can be on more than one), signals shown or hidden per sheet.
- Eight kinds of signals: video, audio, lighting, network, intercom, control, sync and power.
- Follow: a click lights up everything a signal comes from and everything it can reach, and lists what
  has no spare on the way to a destination.
- Failure: switch devices and cables off and see what is lost, what goes on over a backup and what loses
  its power.
- Checks: plugs that do not fit, missing converters, sockets used twice, feedback, network rings, long
  cables, destinations without a source.
- A library of general devices and real models, and your own devices.
- Cable list with labels and lengths, what to pack, CSV; PDF in A4 / A3 / A2, PNG.
- Undo, autosave, backups and recovery.
