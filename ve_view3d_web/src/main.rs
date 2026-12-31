//! ve_view3d in a browser (V3D-9). For wasm32 this is the page: 64 parts that move, a page of 64 cells, and its
//! pictures posted back to where it came from. Natively it is the runner that serves the page, opens it in a
//! headless Chromium and Firefox on WebGL2 and compares the pictures with its own.
//!
//! ```sh
//! just view3d-web                    # build the page, check it in both browsers
//! just view3d-web --serve            # leave it open at the address printed, for a browser of one's own
//! ```

#[cfg(feature = "view3d")]
mod pictures;
#[cfg(feature = "view3d")]
mod read;

#[cfg(all(not(target_arch = "wasm32"), feature = "view3d"))]
mod browser;
#[cfg(all(not(target_arch = "wasm32"), feature = "view3d"))]
mod compare;
#[cfg(all(not(target_arch = "wasm32"), feature = "view3d"))]
mod runner;
#[cfg(all(not(target_arch = "wasm32"), feature = "view3d"))]
mod server;

#[cfg(target_arch = "wasm32")]
mod page;

#[cfg(target_arch = "wasm32")]
fn main() {
    page::start();
}

#[cfg(all(not(target_arch = "wasm32"), feature = "view3d"))]
fn main() -> std::process::ExitCode {
    runner::main()
}

/// The page without the view has no pictures to check.
#[cfg(all(not(target_arch = "wasm32"), not(feature = "view3d")))]
fn main() {}
