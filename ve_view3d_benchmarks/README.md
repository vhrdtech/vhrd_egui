# ve_view3d_benchmarks

`cargo bench -p ve_view3d_benchmarks` draws, headless, 64 moving parts in a view of 1280 x 720 pixels and 64 poses of the default model into a page of cells. It prints the median CPU time of a draw, the time until the GPU is done, and the bytes that go up. `-- --gpu` or `-- --software` picks one adapter.
