# ve_view3d_web

Checks `ve_view3d` in browsers on WebGL2. For wasm32 it is a page with 64 moving parts and a page of 64 cells. Natively it is the runner: it serves the page, opens it in Chromium and Firefox, and compares the pictures with its own.

```sh
just view3d-web                     # build the page and check it in both browsers
just view3d-web --only firefox      # in one
just view3d-web --serve             # leave it open for a browser of your own
just view3d-web-size                # bytes of an egui page, then of the same page with ve_view3d
```

It needs `wasm-bindgen` of the version in `Cargo.lock`, `wasm-opt` and `brotli`. Firefox has no WebGL without a display, so it runs in a headless `sway` of its own. A browser that is not installed is skipped, and the runner says so. The pictures are in `target/view3d-web/pictures`.
