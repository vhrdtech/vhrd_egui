# ve_os_cli

The `ve_os` command, a thin layer over the `ve_os` crate.

`ve_os watch TARGET` samples a process's main thread (the UI thread of an eframe app) and its memory: major and minor page faults, CPU, resident and swapped memory. It needs no change in the app, so it works for apps that are not on the vhrd egui shell. Start it, switch away from the app, let it swap, switch back: the rows show what the switch-back cost.

```sh
ve_os watch ve_demo                 # by exact command name
ve_os watch 4242 --interval-ms 50   # by process id, sampled every 50 ms
ve_os watch ve_demo --for 30 --all  # 30 s, a row per sample even when idle
source <(COMPLETE=bash ve_os)       # completion, with running process names
```

`ve_os prefetch-trial` measures how fast a prefetch brings memory back from swap: it fills a buffer, pushes itself to swap through its cgroup's `memory.reclaim`, prefetches with each thread count (0: the touch alone), then touches every page and counts the major faults left. It needs a cgroup of its own and free swap for twice the buffer.

```sh
systemd-run --user --scope ve_os prefetch-trial                                    # 256 MiB, 0, 1, 2, 4 threads
systemd-run --user --scope ve_os prefetch-trial --mib 512 --threads 1,4,8 --rounds 5
```
