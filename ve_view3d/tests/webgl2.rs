//! The shader keeps to what WebGL2 has: it validates without optional capabilities and translates to GLSL ES 3.0.

use naga::back::glsl;
use naga::valid::{Capabilities, ValidationFlags, Validator};

const SHADER: &str = include_str!("../src/gpu/view3d.wgsl");

#[test]
fn the_shader_translates_to_webgl2() {
    let module = naga::front::wgsl::parse_str(SHADER)
        .unwrap_or_else(|e| panic!("{}", e.emit_to_string(SHADER)));
    let info = Validator::new(ValidationFlags::all(), Capabilities::empty())
        .validate(&module)
        .expect("valid without optional capabilities");
    assert_eq!(module.entry_points.len(), 6);
    for ep in &module.entry_points {
        let options = glsl::Options {
            version: glsl::Version::Embedded {
                version: 300,
                is_webgl: true,
            },
            ..glsl::Options::default()
        };
        let pipeline = glsl::PipelineOptions {
            shader_stage: ep.stage,
            entry_point: ep.name.clone(),
            multiview: None,
        };
        let mut out = String::new();
        let policies = naga::proc::BoundsCheckPolicies::default();
        glsl::Writer::new(&mut out, &module, &info, &options, &pipeline, policies)
            .and_then(|mut writer| writer.write())
            .unwrap_or_else(|e| panic!("{}: {e:?}", ep.name));
        assert!(out.contains("#version 300 es"), "{}", ep.name);
    }
}
