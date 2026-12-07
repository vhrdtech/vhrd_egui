# ve_os_cli

The `ve_os` command, a thin layer over the `ve_os` crate.

`ve_os watch TARGET` samples a process's main thread (the UI thread of an eframe app) and its memory: major and minor page faults, CPU, resident and swapped memory. It needs no change in the app, so it works for apps that are not on the vhrd egui shell. Start it, switch away from the app, let it swap, switch back: the rows show what the switch-back cost.

```sh
ve_os watch ve_demo                 # by exact command name
ve_os watch 4242 --interval-ms 50   # by process id, sampled every 50 ms
ve_os watch ve_demo --for 30 --all  # 30 s, a row per sample even when idle
source <(COMPLETE=bash ve_os)       # completion, with running process names
```
