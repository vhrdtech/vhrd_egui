# ve_chart_benchmarks

Benchmarks of `ve_chart`, without a GPU or a window:

- `cargo bench -p ve_chart_benchmarks`: the time of a frame of 10 million points against the budget of 1 ms, and of a hit
  test. The charts are lines, a histogram, unsorted curves and a density.
- `cargo test -p ve_chart_benchmarks`: a warm frame of the same charts allocates nothing, and the checker finds no fault.
