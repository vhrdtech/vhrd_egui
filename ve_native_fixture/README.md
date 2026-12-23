# ve_native_fixture

Test-only, never ships: `two_windows`, an app whose windows count their frames, and the tests that move them to hidden workspaces of a headless sway, on OpenGL and on Vulkan (PLT-24). `just hidden-windows` prints the rates, plain eframe first.

The tests start a sway of their own in a runtime folder of their own and touch nothing of the running desktop. Two of them nest a Hyprland in that sway and switch between windows that are tabs of one group; they also need Hyprland, bwrap, a C compiler and Wayland's headers. A test whose tools are missing says so and passes.
