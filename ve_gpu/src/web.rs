//! Which of wgpu's two web backends a page draws with, in one bundle that holds both (feature `webgl`).
//!
//! WebGPU needs a secure page (https or localhost) and an adapter; WebGL2 runs everywhere else, such as on the
//! `http://` start page of a device. [`Choice::Auto`] tries them in that order; a setting or the page's address
//! (`?renderer=webgpu`, `?renderer=webgl`) forces one:
//!
//! ```
//! use ve_gpu::web::Choice;
//!
//! let setting = Choice::Auto;
//! assert_eq!(Choice::from_query("?renderer=webgl&demo").unwrap_or(setting), Choice::WebGl);
//! ```
//!
//! [`configuration`] turns the choice into what eframe's `WebOptions::wgpu_options` takes, [`in_use`] says which one
//! runs. A forced backend the browser does not offer is an error of the start, never the other one in silence.

use egui_wgpu::wgpu::{Adapter, Backend, Backends, DeviceDescriptor, Limits};
use egui_wgpu::{RenderState, WgpuConfiguration, WgpuSetup, WgpuSetupCreateNew};
use std::sync::Arc;

/// The key of the page's address that forces a backend.
pub const QUERY_KEY: &str = "renderer";

/// The widest and highest texture asked for, where the adapter has it: a 4K display at two pixels per point.
const TEXTURE_SIDE_MAX: u32 = 8192;

/// The backend a page asks for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Choice {
    /// WebGPU where the page offers it, WebGL2 elsewhere.
    #[default]
    Auto,
    /// WebGPU alone.
    WebGpu,
    /// WebGL2 alone.
    WebGl,
}

impl Choice {
    /// Every choice, in the order a setting lists them.
    pub const ALL: [Self; 3] = [Self::Auto, Self::WebGpu, Self::WebGl];

    /// The word of the page's address and of a settings file.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::WebGpu => "webgpu",
            Self::WebGl => "webgl",
        }
    }

    /// The choice named `word`, `None` for a word that names none.
    #[must_use]
    pub fn from_word(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|choice| choice.word() == word)
    }

    /// The choice a page's address makes, from its query string (`location.search`, with or without the `?`).
    ///
    /// `None` without the key or with a word that names no backend: then the setting decides.
    #[must_use]
    pub fn from_query(query: &str) -> Option<Self> {
        query
            .trim_start_matches('?')
            .split('&')
            .filter_map(|pair| pair.split_once('='))
            .find(|(key, _)| *key == QUERY_KEY)
            .and_then(|(_, word)| Self::from_word(word))
    }

    /// The backends wgpu may take for this choice.
    #[must_use]
    pub const fn backends(self) -> Backends {
        match self {
            Self::Auto => Backends::BROWSER_WEBGPU.union(Backends::GL),
            Self::WebGpu => Backends::BROWSER_WEBGPU,
            Self::WebGl => Backends::GL,
        }
    }
}

/// egui's wgpu configuration for `choice`: eframe's `WebOptions::wgpu_options`.
#[must_use]
pub fn configuration(choice: Choice) -> WgpuConfiguration {
    let mut setup = WgpuSetupCreateNew::without_display_handle();
    setup.instance_descriptor.backends = choice.backends();
    setup.device_descriptor = Arc::new(device);
    WgpuConfiguration {
        wgpu_setup: WgpuSetup::CreateNew(setup),
        ..WgpuConfiguration::default()
    }
}

/// The device of `adapter`: WebGL2's limits on that backend, and textures no larger than the adapter has.
///
/// egui's own setup asks for [`TEXTURE_SIDE_MAX`] in any case, which a browser with 4096 refuses.
fn device(adapter: &Adapter) -> DeviceDescriptor<'static> {
    let base = if adapter.get_info().backend == Backend::Gl {
        Limits::downlevel_webgl2_defaults()
    } else {
        Limits::default()
    };
    DeviceDescriptor {
        label: Some("egui wgpu device"),
        required_limits: Limits {
            max_texture_dimension_2d: texture_side(adapter.limits().max_texture_dimension_2d),
            ..base
        },
        ..DeviceDescriptor::default()
    }
}

/// The texture side to ask an adapter for that has `offered`.
fn texture_side(offered: u32) -> u32 {
    offered.min(TEXTURE_SIDE_MAX)
}

/// The backend `render_state` draws with, as a person reads it: `WebGPU`, `WebGL2`, or a native backend's name.
#[must_use]
pub fn in_use(render_state: &RenderState) -> &'static str {
    match render_state.adapter.get_info().backend {
        Backend::BrowserWebGpu => "WebGPU",
        Backend::Gl if cfg!(target_arch = "wasm32") => "WebGL2",
        other => other.to_str(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_address_forces_a_backend_only_by_a_known_word() {
        for (query, choice) in [
            ("?renderer=webgpu", Some(Choice::WebGpu)),
            (
                "?device=ws%3A%2F%2F10.1.2.1%2Fww&renderer=webgl",
                Some(Choice::WebGl),
            ),
            ("renderer=auto", Some(Choice::Auto)),
            ("?renderer=glow", None),
            ("?renderer", None),
            ("?webrenderer=webgl", None),
            ("", None),
        ] {
            assert_eq!(Choice::from_query(query), choice, "{query}");
        }
    }

    #[test]
    fn a_forced_backend_leaves_no_other() {
        assert_eq!(Choice::WebGl.backends(), Backends::GL);
        assert_eq!(Choice::WebGpu.backends(), Backends::BROWSER_WEBGPU);
        assert!(
            Choice::Auto
                .backends()
                .contains(Backends::GL | Backends::BROWSER_WEBGPU)
        );
        let WgpuSetup::CreateNew(setup) = configuration(Choice::WebGl).wgpu_setup else {
            panic!("a page makes its own device");
        };
        assert_eq!(setup.instance_descriptor.backends, Backends::GL);
    }

    #[test]
    fn textures_stay_within_what_the_adapter_has() {
        assert_eq!(texture_side(4096), 4096);
        assert_eq!(texture_side(16384), TEXTURE_SIDE_MAX);
    }
}
