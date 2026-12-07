# ve_os

Facts about the process and the OS around a vhrd egui app, for measuring what a switch-back after swapping costs.

- `stat`: a task's page faults and CPU time; `ThreadFaults` reads the calling thread's faults without allocating, for a counter per frame.
- `status`: resident and swapped memory of a process (`VmRSS`, `VmSwap`), the machine's memory and swap.
- `smaps`: the mappings of a process and a `Breakdown`: anonymous against file-backed memory, the mappings holding most, the most swapped.
- `cgroup`: the process's cgroup v2, who shares it, `memory.reclaim`.
- `rehearse`: the swap rehearsal. It pushes the app's memory to swap through its own cgroup's `memory.reclaim`, as real memory pressure would, then wakes the app and records the frames that bring it back. It runs only when the cgroup holds the app alone (`systemd-run --user --scope APP`); a systemd user scope belongs to the user, so it needs no root.
- `presence`: whether the person can see the app (shown, in the background, hidden), from the window system, the desktop and an idle rule, each saying how sure it is.
- `hyprland`: the window's place and whether its workspace is shown, from Hyprland's IPC sockets, kept by a listener thread.
- `pressure`: memory pressure from the kernel's PSI. A trigger on the machine's and the own cgroup's pressure file, watched by a thread that counts each edge and wakes the UI.
- `watch`: another process's main-thread faults, CPU and swap over time, without a change to that app. The `ve_os` command of `ve_os_cli` prints it.

Linux reads procfs and cgroupfs; elsewhere every read fails with an I/O error. The crate does not depend on eframe, so `ve_shell` can take it; egui only with the feature `egui` (one Hyprland listener per egui context, facts from `egui::ViewportInfo`).
