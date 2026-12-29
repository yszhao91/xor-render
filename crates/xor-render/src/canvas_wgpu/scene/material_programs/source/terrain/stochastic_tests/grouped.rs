//! 使用逐槽采样的GPU结果作为图像对照，另以带符号方向法线及作者三象限检查实际输出。
use super::super::super::{sampling::slot_info, terrain_group_shader};
use super::super::{function as scalar, gpu_probe};
use crate::canvas_wgpu::scene::gpu_tests::visibility::read_buffer;
use std::fmt::Write;
use wgpu::util::DeviceExt;

type Point = [[f32; 4]; 5];

fn shader(mask: u8) -> String {
    let mut src = super::terrain_prelude();
    src.push_str("@group(0) @binding(0) var<storage,read> points:array<array<vec4f,5>>;\n@group(0) @binding(1) var<storage,read_write> image:array<vec4f>;\n");
    for slot in 0..3 {
        let (_, tex, smp, _) = slot_info(slot);
        writeln!(src,"@group(0) @binding({}) var {tex}:texture_2d<f32>; @group(0) @binding({}) var {smp}:sampler;",slot*2+2,slot*2+3).unwrap();
        src.push_str(&scalar(slot, true));
    }
    src.push_str(&terrain_group_shader::function(mask));
    src.push_str("@compute @workgroup_size(1) fn main(@builtin(global_invocation_id) id:vec3u) {let pt=points[id.x]; let g=normalize(pt[1].xyz);");
    let args = "pt[0].xyz,g,pt[2].xyz,pt[3].xyz,pt[4].xyz,vec3f(1.0,1.3,2.38),0.03125";
    if mask & 8 == 0 {
        writeln!(src, "let fused=ag_terrain_group_{mask}({args});").unwrap();
    } else {
        // 逐层高度组与逐槽投影使用同一组已知权重，独立验证单轴分支和异尺寸回退。
        let inputs = args.replace("pt[4].xyz,", "");
        let shared = if crate::canvas_wgpu::scene::split_light::shared_terrain() {
            writeln!(src, "let basis=ag_static_{mask}(g);").unwrap();
            ",basis"
        } else {
            ""
        };
        writeln!(src,"var fused:AgTerrainGroup{mask};for(var j=0u;j<3u;j++){{let layer=ag_height_{mask}({inputs},j{shared});").unwrap();
        for slot in 0..3 {
            if mask & (1 << slot) != 0 {
                writeln!(src, "fused.s{slot}+=layer.s{slot}*pt[4][j];").unwrap();
            }
        }
        src.push_str("}fused.s1=normalize(fused.s1);");
    }
    for slot in 0..3 {
        writeln!(
            src,
            "let orig{slot}=ag_terrain_{slot}({args}); image[id.x*6u+{}u]=vec4f(orig{slot},1.0);",
            slot * 2
        )
        .unwrap();
        let actual = if mask & (1 << slot) != 0 {
            format!("fused.s{slot}.xyz")
        } else {
            format!("orig{slot}")
        };
        writeln!(src, "image[id.x*6u+{}u]=vec4f({actual},1.0);", slot * 2 + 1).unwrap();
    }
    src.push('}');
    src
}

fn points() -> Vec<Point> {
    let mut pts = Vec::new();
    // 格点双基位置给出独立期望，+Z投影的切基与世界XY一致。
    for x in -3..=3 {
        let [u, v] = super::world(x as f32, 0.0);
        pts.push([
            [u, v, 0., 0.],
            [0., 0., 1., 0.],
            [0.; 4],
            [0.; 4],
            [1., 0., 0., 0.],
        ]);
    }
    for g in [
        [0., 1., 0., 0.],
        [0., -1., 0., 0.],
        [-0.45, -0.8, 0.4, 0.],
        [1., 0., 0., 0.],
    ] {
        for w in [
            [0., 1., 0., 0.],
            [0., 0., 1., 0.],
            [0.25, 0.75, 0., 0.],
            [0.3, 0.2, 0.5, 0.],
        ] {
            for d in [0., 0.02, 0.15, 0.49, 4.0] {
                for pixel in 0..8 {
                    pts.push([
                        [pixel as f32 * 0.27 - 0.9, 0.033, 0.77, 0.],
                        g,
                        [0.61 * d, 0., d, 0.],
                        [0., 0.014 * d, 0., 0.],
                        w,
                    ]);
                }
            }
        }
    }
    pts
}

fn atlas(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    slot: usize,
    [w, h, levels]: [u32; 3],
) -> (wgpu::TextureView, wgpu::Sampler) {
    let mut texels = Vec::new();
    for mip in 0..levels {
        let (mw, mh) = ((w >> mip).max(1), (h >> mip).max(1));
        for y in 0..mh {
            for x in 0..mw {
                let quadrant = u8::from(x >= mw / 2) + 2 * u8::from(y >= mh / 2);
                let stripe = ((x * 19 + y * 37 + mip * 7) % 71) as u8;
                texels.extend_from_slice(&match slot {
                    0 => [10 + quadrant * 55, stripe, 23 + mip as u8 * 11, 255],
                    1 => [204, 102, 230, 255],
                    _ => [stripe + 30, 218 - quadrant * 50, mip as u8 * 27, 255],
                });
            }
        }
    }
    let tex = device.create_texture_with_data(
        queue,
        &wgpu::TextureDescriptor {
            label: Some("地表单通道图像对照"),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: levels,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        },
        wgpu::util::TextureDataOrder::LayerMajor,
        &texels,
    );
    let smp = device.create_sampler(&wgpu::SamplerDescriptor {
        mag_filter: if slot == 2 {
            wgpu::FilterMode::Nearest
        } else {
            wgpu::FilterMode::Linear
        },
        min_filter: if slot == 2 {
            wgpu::FilterMode::Nearest
        } else {
            wgpu::FilterMode::Linear
        },
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        ..Default::default()
    });
    (tex.create_view(&Default::default()), smp)
}

#[test]
#[ignore = "真实GPU：三槽和G1颜色/法线双槽，共享与独立驻留尺寸/级数下的逐像素PBR"]
fn grouped_stochastic_terrain_gpu_matches_independent_maps_and_oriented_normals() {
    let (device, queue) = gpu_probe::device();
    let pts = points();
    let input = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("地形采样位置"),
        contents: bytemuck::cast_slice(&pts),
        usage: wgpu::BufferUsages::STORAGE,
    });
    let bytes = pts.len() as u64 * 6 * 16;
    let output = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("地形对照图"),
        size: bytes,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    });
    for mask in [3, 7, 14, 15] {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("逐槽和融合地形采样"),
            source: wgpu::ShaderSource::Wgsl(shader(mask).into()),
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: None,
            layout: None,
            module: &module,
            entry_point: Some("main"),
            compilation_options: Default::default(),
            cache: None,
        });
        for sizes in [
            [[64, 64, 7]; 3],
            [[64, 64, 7], [32, 64, 6], [64, 32, 5]],
            [[64, 64, 6], [64, 64, 3], [64, 64, 4]],
            [[64, 64, 7], [32, 64, 6], [64, 64, 7]],
            [[32, 32, 5], [64, 64, 7], [64, 64, 7]],
            [[64, 64, 7], [64, 64, 7], [64, 64, 4]],
            [[2, 2, 1]; 3],
        ] {
            let resources: Vec<_> = sizes
                .into_iter()
                .enumerate()
                .map(|(i, size)| atlas(&device, &queue, i, size))
                .collect();
            let mut entries = vec![
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: input.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: output.as_entire_binding(),
                },
            ];
            for (i, (view, smp)) in resources.iter().enumerate() {
                entries.push(wgpu::BindGroupEntry {
                    binding: i as u32 * 2 + 2,
                    resource: wgpu::BindingResource::TextureView(view),
                });
                entries.push(wgpu::BindGroupEntry {
                    binding: i as u32 * 2 + 3,
                    resource: wgpu::BindingResource::Sampler(smp),
                });
            }
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &pipeline.get_bind_group_layout(0),
                entries: &entries,
            });
            let mut encoder = device.create_command_encoder(&Default::default());
            {
                let mut pass = encoder.begin_compute_pass(&Default::default());
                pass.set_pipeline(&pipeline);
                pass.set_bind_group(0, &group, &[]);
                pass.dispatch_workgroups(pts.len() as u32, 1, 1);
            }
            queue.submit([encoder.finish()]);
            let raw = read_buffer(&device, &queue, &output, 0, bytes);
            let rgba: &[f32] = bytemuck::cast_slice(&raw);
            let mut maximum_error = [0.0_f32; 3];
            let (pixels, remainder) = rgba.as_chunks::<24>();
            assert!(remainder.is_empty());
            assert_eq!(pixels.len(), pts.len());
            for (i, pixel) in pixels.iter().enumerate() {
                for (slot, pair) in pixel.as_chunks::<8>().0.iter().enumerate() {
                    for (&a, &b) in pair[..3].iter().zip(&pair[4..7]) {
                        maximum_error[slot] = maximum_error[slot].max((a - b).abs());
                        assert!(
                            (a - b).abs() < 0.0001,
                            "mask={mask} sizes={sizes:?} pixel={i} slot={slot}: scalar={a}, fused={b}"
                        );
                    }
                }
                if i < 7 {
                    let [x, y] = super::rotated_normal(i as i32 - 3, 0);
                    let expected = if sizes[1][0] == 2 {
                        [0., 0., 1.]
                    } else {
                        let z = 230. / 127.5 - 1.;
                        let n = (x * x + y * y + z * z).sqrt();
                        [x / n, y / n, z / n]
                    };
                    for (axis, n) in expected.into_iter().enumerate() {
                        assert!(
                            (pixel[12 + axis] - n).abs() < 0.001,
                            "signed normal pixel {i}"
                        );
                    }
                }
                // 源图每象限红色恒定；零层/混合层的值独立于GPU参考实现。
                let [a, b, c, _] = pts[i][4];
                let expected = (10. * a + 65. * b + 120. * c) / 255.;
                assert!(
                    (pixel[4] - expected).abs() < 0.001,
                    "active quadrants pixel {i}, sizes={sizes:?}"
                );
            }
            eprintln!(
                "terrain_group mask={mask}, atlas={sizes:?}, pixels={}, max_abs_rgb_normal_arm={maximum_error:?}",
                pts.len()
            );
        }
    }
}
