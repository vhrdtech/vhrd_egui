# ve_os

Facts about the process and the OS around a vhrd egui app, for measuring what a switch-back after swapping costs.

- `stat`: a task's page faults and CPU time; `ThreadFaults` reads the calling thread's faults without allocating, for a counter per frame.
- `status`: resident and swapped memory of a process (`VmRSS`, `VmSwap`), the machine's memory and swap.
- `smaps`: the mappings of a process and a `Breakdown`: anonymous against file-backed memory, the mappings holding most, the most swapped.
- `cgroup`: the process's cgroup v2, who shares it, `memory.reclaim`.
- `rehearse`: the swap rehearsal. It pushes the app's memory to swap through its own cgroup's `memory.reclaim`, as real memory pressure would, then wakes the app and records the frames that bring it back. It runs only when the cgroup holds the app alone (`systemd-run --user --scope APP`); a systemd user scope belongs to the user, so it needs no root.
- `prefetch`: brings the process's swapped memory back on worker threads before the UI thread needs it. `Prefetch::start` returns at once and is meant for the first sign of a return; it reads the swapped pages of the private mappings (from `/proc/self/maps` and the swapped bit of `/proc/self/pagemap`) and the absent pages of mapped code through `/proc/self/mem`, safe code with no `madvise`. Pages of a `HotSet` captured before the app went away come first. It brings back at most `bytes_max`, never more than `MemAvailable` above a reserve, and is skipped while the machine thrashes (PSI `full avg10`). Progress, cancel and a wake at the end let the host draw a "coming back" frame meanwhile.
- `psi`: memory pressure from the kernel's PSI: the averages of `/proc/pressure/memory` or a cgroup's `memory.pressure`, and a `Watcher` whose thread waits on a trigger in each file, counts each edge and wakes the UI.
- `presence`: whether the person can see the app (shown, in the background, hidden), from the window system, the desktop and an idle rule, each saying how sure it is.
- `hyprland`: the window's place and whether its workspace is shown, from Hyprland's IPC sockets, kept by one listener thread per process; a context wakes only for what it read.
- `watch`: another process's main-thread faults, CPU and swap over time, without a change to that app. The `ve_os` command of `ve_os_cli` prints it.

Linux reads procfs and cgroupfs; elsewhere every read fails with an I/O error. The crate does not depend on eframe, so `ve_shell` can take it; egui only with the feature `egui` (the Hyprland listener shared by the process's egui contexts, facts from `egui::ViewportInfo`).

## Prefetch threads

With zram and `vm.page-cluster` 0, each page comes back with one fault and one decompression on the CPU, so threads over disjoint pieces are what makes a prefetch faster. `systemd-run --user --scope ve_os prefetch-trial` pushes a buffer of its own to swap and measures it. On a 24-core laptop with zstd zram, 256 MiB buffer, median of 3:

| Threads | Until the buffer is back | Rate |
|---|---|---|
| 0 (the touch faults it in) | 110 ms | 2.3 GiB/s |
| 1 | 110 ms | 2.3 GiB/s |
| 2 | 65 ms | 3.9 GiB/s |
| 4 | 49 ms | 5.1 GiB/s |
| 8 | 37 ms | 6.7 GiB/s |

The default is 4 threads: twice the rate of one, while 8 add a third more and take cores from the compositor and the GPU driver at the moment the app returns. After a prefetch the touch took no major fault.
