// Offscreen probe for identity_check.py. Compile the actual tinted battle shaders.
// Sample a 128 px square around a shop portrait (radius 55, quad width 220).
use arena::{hero_visual, spirit_render};
use bevy::{
    prelude::{Assets, Shader},
    tasks::block_on,
};
use std::io::{self, Write};
use wgpu::*;

const QUAD: &str = r#"
struct VertexOutput {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
    @location(1) @interpolate(flat) clock: f32,
}
@vertex fn vertex(@builtin(vertex_index) i: u32, @builtin(instance_index) j: u32) -> VertexOutput {
    let xy = vec2f(f32(i & 1u), f32(i >> 1u)) * 2.;
    return VertexOutput(vec4f(xy * vec2f(2., -2.) + vec2f(-1., 1.), 0., 1.),
                        (xy - 0.5) * (128./220.) + 0.5, 1.35 + 1.6 * f32(j));
}
const focus = vec4f(0., 1., -1., 0.);
const strike = vec4f(0., 0., 0., 1.);
const frame_color = vec4f(0.);
const status_a = vec4f(0.);
const status_b = vec4f(0.);
const accent = vec4f(0.);
var<private> knobs: array<vec4f, 64>;
"#;

fn main() {
    let adapter = block_on(Instance::default().request_adapter(&Default::default())).unwrap();
    let (device, queue) = block_on(adapter.request_device(&DeviceDescriptor::default())).unwrap();
    let mut shaders = Assets::<Shader>::default();
    let size = Extent3d {
        width: 384,
        height: 128,
        depth_or_array_layers: 1,
    };
    let format = TextureFormat::Rgba8UnormSrgb;
    let texture = device.create_texture(&TextureDescriptor {
        label: None,
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format,
        usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    let pixels = device.create_buffer(&BufferDescriptor {
        label: None,
        size: (size.width * size.height * 4).into(),
        usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut out = io::stdout().lock();
    for row in io::stdin().lines() {
        let row = row.unwrap();
        let (name, hex) = row.split_once(' ').unwrap();
        let rgb = [0, 2, 4].map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap());
        let index =
            spirit_render::ensure_tinted_hero_shader(&mut shaders, name, Some(rgb)).unwrap();
        assert_eq!(hero_visual::VISUALS[index as usize].name, name);
        let shader = shaders
            .get(spirit_render::battle_shader_handle(index).id())
            .unwrap();
        // Supply a quad and idle material values in place of Bevy's mesh imports.
        let src = shader
            .source
            .as_str()
            .split_once("// SPIRIT_UNIFORMS_END")
            .unwrap()
            .1;
        let (start, both) = src.split_once("#ifdef BATTLE_HERO").unwrap();
        let (hero, rest) = both.split_once("#else").unwrap();
        let end = rest.split_once("#endif").unwrap().1;
        let [r, g, b] = hero_visual::visual_linear(rgb);
        let wgsl = format!(
            "{QUAD}\nconst tint_and_facing = vec4f({r:?}, {g:?}, {b:?}, 1.);\n{start}{hero}{end}"
        )
        .replace("let t = focus.y;", "let t = mesh.clock;");
        let module = device.create_shader_module(ShaderModuleDescriptor {
            label: Some(name),
            source: ShaderSource::Wgsl(wgsl.into()),
        });
        let pipeline = device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some(name),
            layout: None,
            vertex: VertexState {
                module: &module,
                entry_point: None,
                buffers: &[],
                compilation_options: Default::default(),
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(FragmentState {
                module: &module,
                entry_point: None,
                compilation_options: Default::default(),
                targets: &[Some(format.into())],
            }),
            multiview: None,
            cache: None,
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: Default::default(),
                })],
                ..Default::default()
            });
            pass.set_pipeline(&pipeline);
            for j in 0..3 {
                pass.set_viewport(128. * j as f32, 0., 128., 128., 0., 1.);
                pass.draw(0..3, j..j + 1);
            }
        }
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            TexelCopyBufferInfo {
                buffer: &pixels,
                layout: TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(size.width * 4),
                    rows_per_image: None,
                },
            },
            size,
        );
        queue.submit([encoder.finish()]);
        pixels.slice(..).map_async(MapMode::Read, |r| r.unwrap());
        device.poll(PollType::wait_indefinitely()).unwrap();
        out.write_all(&pixels.slice(..).get_mapped_range()).unwrap();
        pixels.unmap();
    }
}
