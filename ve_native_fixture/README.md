# ve_native_fixture

Test-only, never ships: `two_windows`, an app whose windows count their frames, and the tests that move them to hidden workspaces of a headless sway (PLT-24). `just hidden-windows` prints the rates, plain eframe first.

The tests start a sway of their own in a runtime folder of their own and touch nothing of the running desktop. Without sway or a GPU they say so and pass.
