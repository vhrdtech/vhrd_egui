-- Windows as tabs of one group, with little else drawn.
hl.config({
  general = { gaps_in = 0, gaps_out = 0, border_size = 0 },
  group = { groupbar = { font_size = 11, font_family = "monospace", indicator_height = 1, indicator_gap = 0, height = 16, gaps_in = 5, gaps_out = 0, gradients = true, gradient_rounding = 0, gradient_round_only_edges = false } },
  animations = { enabled = true },
  dwindle = { preserve_split = true, force_split = 2 },
  misc = { disable_hyprland_logo = true, disable_splash_rendering = true, focus_on_activate = true, anr_missed_pings = 3, on_focus_under_fullscreen = 1, initial_workspace_tracking = 0, vrr = 0 },
  debug = { disable_logs = false },
  xwayland = { enabled = false },
})
