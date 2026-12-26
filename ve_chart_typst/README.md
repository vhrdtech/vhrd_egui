# ve_chart_typst

The charts of [`ve_chart_doc`](../ve_chart_doc) in [Typst](https://typst.app): the crate is a plugin of Typst, a wasm
module, and `package/` is the Typst package `scopewright-charts` around it. How a page uses it stands in
[package/README.md](package/README.md); [examples/page.typ](examples/page.typ) is a page with four charts.

- `just typst-plugin` builds the plugin into `package/charts.wasm`, which git leaves out.
- `just typst-install` also puts the package among the local ones of this machine, so that a page can import
  `@local/scopewright-charts:0.1.0`. The package is not in the Typst universe.

A page draws in two steps. It asks the plugin which characters a chart may write (`letters`) and measures them in its
own font. The plugin then lays the chart out with these widths (`draw`) and answers with an SVG picture without texts,
and with each text and its place. The page sets the texts itself, so they have its font and can be selected.

The plugin imports nothing but the two functions of Typst's plugin protocol, which is the crate's only unsafe code
(`src/plugin.rs`). The functions behind it are also those of the library, and the tests compare the bytes of both.
