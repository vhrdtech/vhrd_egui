# ve_chart_benchmarks

Benchmarks of `ve_chart`, without a GPU or a window:

- `cargo bench -p ve_chart_benchmarks`: the median time of a frame of 10 million points as a line over even samples, a
  line over times of its own, a histogram, an unsorted curve and a density, whole and zoomed in; and of a hit test. The
  budget of a frame is 1 ms.
- `cargo test -p ve_chart_benchmarks`: a warm frame of the same charts allocates nothing, counted by `ve_alloc_count`
  installed as the test's allocator, and has no more points than its pixels can show.
