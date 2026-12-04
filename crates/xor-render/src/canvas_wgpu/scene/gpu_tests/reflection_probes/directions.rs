//! GPU执行同生产Box/Sphere核；独立f64以原作者射线求表面交点。
use super::*;
use crate::{
    canvas_scene::{CanvasReflectionProbeVolume, CanvasSceneReflectionProbe},
    canvas_wgpu::scene::environment::ProbeRow,
};
use wgpu::util::DeviceExt;
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Case {
    row: ProbeRow,
    position: [f32; 4],
    direction: [f32; 4],
    layers: [u32; 4],
}
fn unit(v: [f64; 3]) -> [f64; 3] {
    let n = v.iter().map(|x| x * x).sum::<f64>().sqrt();
    v.map(|x| x / n)
}
fn reference(p: [f64; 3], d: [f64; 3], sphere: bool) -> [f64; 4] {
    let t = if sphere {
        let a = d.iter().map(|x| x * x).sum::<f64>();
        let b = 2. * p.iter().zip(d).map(|(x, y)| x * y).sum::<f64>();
        let c = p.iter().map(|x| x * x).sum::<f64>() - 16.;
        (-b + (b * b - 4. * a * c).sqrt()) / (2. * a)
    } else {
        (0..3)
            .map(|i| {
                let ext = [2., 3., 4.][i];
                let edge = if d[i] > 0. { ext } else { -ext };
                (edge - p[i]) / d[i]
            })
            .fold(f64::INFINITY, f64::min)
    };
    let n = unit(std::array::from_fn(|i| {
        p[i] + d[i] * t - [0.25, -0.125, 0.5][i]
    }));
    [n[0], n[1], n[2], 1.]
}
pub(super) fn verify(device: &wgpu::Device, queue: &wgpu::Queue) {
    let source = [
        include_str!("../../shaders/reflection_probe_geometry.wgsl"),
        r#"
struct Case { row:ReflectionProbeRow,position:vec4f,direction:vec4f,layers:vec4u }
@group(0) @binding(0) var<storage,read> cases:array<Case>;
@group(0) @binding(1) var<storage,read_write> output:array<vec4f>;
@compute @workgroup_size(1) fn main(@builtin(global_invocation_id) i:vec3u){
 let c=cases[i.x];let r=probe_direction(c.row,c.position.xyz,c.direction.xyz,c.layers.x);
 output[i.x]=vec4f(r.direction,r.confidence);
}"#,
    ]
    .join("\n");
    let mut cases = Vec::new();
    let mut expected = Vec::new();
    for sphere in [false, true] {
        let mut author = CanvasSceneReflectionProbe::assigned_hdr(
            "ray",
            fixture::asset("ray", [1.; 3], 1).asset_key().clone(),
            if sphere {
                CanvasReflectionProbeVolume::Sphere { radius: 4. }
            } else {
                CanvasReflectionProbeVolume::Box {
                    half_extents: [2., 3., 4.],
                }
            },
        )
        .unwrap();
        author.capture_offset = [0.25, -0.125, 0.5];
        author.blend_distance = 0.;
        let p = [0.5, -0.25, 0.125];
        let d = [1., 2., 3.];
        cases.push(Case {
            row: ProbeRow::new(&author, true, 8.).unwrap(),
            position: [p[0], p[1], p[2], 1.],
            direction: [d[0], d[1], d[2], 0.],
            layers: [u32::MAX, 0, 0, 0],
        });
        expected.push(reference(p.map(f64::from), d.map(f64::from), sphere));
    }
    let input = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("Probe独立几何输入"),
        contents: bytemuck::cast_slice(&cases),
        usage: wgpu::BufferUsages::STORAGE,
    });
    let output = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 32,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    });
    let copy = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 32,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: None,
        source: wgpu::ShaderSource::Wgsl(source.into()),
    });
    let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: None,
        layout: None,
        module: &shader,
        entry_point: Some("main"),
        compilation_options: Default::default(),
        cache: None,
    });
    let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: input.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: output.as_entire_binding(),
            },
        ],
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    {
        let mut pass = encoder.begin_compute_pass(&Default::default());
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &bg, &[]);
        pass.dispatch_workgroups(2, 1, 1);
    }
    encoder.copy_buffer_to_buffer(&output, 0, &copy, 0, 32);
    let (tx, rx) = std::sync::mpsc::channel();
    encoder.map_buffer_on_submit(&copy, wgpu::MapMode::Read, .., move |v| tx.send(v).unwrap());
    queue.submit([encoder.finish()]);
    readback::wait(device);
    rx.recv().unwrap().unwrap();
    let bytes = copy.slice(..).get_mapped_range();
    image::save("e93-independent-box-sphere-directions", "f32", &bytes);
    let values = bytemuck::cast_slice::<u8, f32>(&bytes);
    for (i, e) in expected.iter().enumerate() {
        for a in 0..4 {
            assert!(
                (f64::from(values[i * 4 + a]) - e[a]).abs() < 2e-6,
                "ray{i}/axis{a}"
            );
        }
    }
    drop(bytes);
    copy.unmap();
}
