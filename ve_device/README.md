# ve_device

The controls of a device panel for egui: the panel of a power switch, a debug probe, a sound card or a bus. Each control
draws what the app passes and hands back what the person asked for. None of them talks to a device.

A control shows the thing it changes. A switch is a gap in the wire, a limit is a mark on the live value, and an off
time is the dip it makes. Every control takes the same `State`, and a state looks the same on all of them.

![Twelve kinds of control in ten states, in the dark theme](tests/snapshots/states_dark.png)

To try them, run `cargo run -p ve_demo -- --page device`. The crate's documentation lists which control fits which need.
