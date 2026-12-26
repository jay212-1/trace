# Trace

Signal paths for shows and broadcasts: draw devices and the cables between them, follow a signal from
its source to where it ends up, and see what happens when something fails. Part of the Showtime Suite,
written in Rust (egui).

- **Draw:** devices from a library (general ones, real models, your own) with named ports. Drag from
  port to port, or onto a device to take its first free port that fits.
- **Follow:** click a device, a port or a cable. Its whole path lights up, the rest steps back. For a
  destination it also lists what has no spare.
- **Failure:** switch things off and see what goes dark, what loses sources and what runs on a backup.
  Power counts too: without its supply a device is off.
- **Checks:** wrong plugs, missing converters, sockets used twice, feedback, network rings, long cables.
- **Racks:** put racks together from the front, unit by unit; keep whole racks with their cabling for the
  next plan.
- **Cables and prints:** cable list with labels, what to pack, CSV, PDF and PNG.

Plans are `.sigtrace` files (JSON).

**What a path means:** where one cable carries many channels (Dante, AES50, a mixer), the path is
everything the signal *can* reach that way. Which channel is routed where inside a desk is not part of
the plan.

## Install

From source, for now. On a Mac:

```bash
bash install-mac.sh
```

On Linux:

```bash
./install.sh
```

Finished versions will be at [trace-releases](https://github.com/jay212-1/trace-releases/releases).

## Develop

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo run -p trace
```

License: MIT OR Apache-2.0.
