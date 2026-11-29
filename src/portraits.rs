//! Checks for the live WGSL portrait shaders in `assets/shaders/portraits/`.
//!
//! Bevy compiles a portrait when it first loads (and again on every hot reload); a WGSL
//! mistake there only logs an error and leaves a blank aperture. These tests parse and
//! validate each file with naga up front, standing in for Bevy's `#import` and bind-group
//! substitutions.

#[cfg(test)]
mod tests {
    use std::path::Path;

    const VERTEX_OUTPUT: &str = "struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) world_position: vec4<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
};";

    fn standalone(src: &str) -> String {
        src.replace("#import bevy_pbr::forward_io::VertexOutput", VERTEX_OUTPUT)
            .replace("#{MATERIAL_BIND_GROUP}", "2")
    }

    #[test]
    fn every_portrait_shader_parses_and_validates() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/shaders/portraits");
        let mut checked = 0;
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|e| e != "wgsl") {
                continue;
            }
            let src = standalone(&std::fs::read_to_string(&path).unwrap());
            let module = naga::front::wgsl::parse_str(&src)
                .unwrap_or_else(|e| panic!("{}:\n{}", path.display(), e.emit_to_string(&src)));
            naga::valid::Validator::new(
                naga::valid::ValidationFlags::all(),
                naga::valid::Capabilities::all(),
            )
            .validate(&module)
            .unwrap_or_else(|e| panic!("{}: {e:?}", path.display()));
            assert!(
                module.entry_points.iter().any(|ep| ep.name == "fragment"),
                "{}: needs a `fragment` entry point",
                path.display()
            );
            assert!(
                src.contains("u.params"),
                "{}: reads the portrait uniforms",
                path.display()
            );
            checked += 1;
        }
        assert!(checked >= 15, "found only {checked} portraits");
    }
}
