//! 区分顶点跨距、几何吞吐和提交方式。直接调用 wgpu，仅作单通道对照，不替代产品计时。
use super::super::{device, image::save, visibility::read_buffer};
use wgpu::{util::DeviceExt, *};

mod shared;

const SIZE: Extent3d = Extent3d {
    width: 1920,
    height: 1080,
    depth_or_array_layers: 1,
};
const FRAMES: u32 = 96;

fn target(d: &Device, format: TextureFormat) -> Texture {
    d.create_texture(&TextureDescriptor {
        label: None,
        size: SIZE,
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format,
        usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
        view_formats: &[],
    })
}

fn pipeline(d: &Device, stride: u64, discard: bool) -> RenderPipeline {
    make_pipeline(d, stride, discard, include_str!("vertex_fetch.wgsl"))
}

fn make_pipeline(d: &Device, stride: u64, discard: bool, src: &str) -> RenderPipeline {
    let module = d.create_shader_module(ShaderModuleDescriptor {
        label: None,
        source: ShaderSource::Wgsl(src.into()),
    });
    let mut attributes = vertex_attr_array![0=>Float32x3,1=>Float32x3,3=>Float32x4];
    if stride == 72 {
        attributes[2].offset = 40;
    }
    d.create_render_pipeline(&RenderPipelineDescriptor {
        label: None,
        layout: None,
        vertex: VertexState {
            module: &module,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: &[VertexBufferLayout {
                array_stride: stride,
                step_mode: VertexStepMode::Vertex,
                attributes: &attributes,
            }],
        },
        primitive: PrimitiveState {
            cull_mode: Some(Face::Back),
            ..Default::default()
        },
        depth_stencil: Some(DepthStencilState {
            format: TextureFormat::Depth32Float,
            depth_write_enabled: Some(true),
            depth_compare: Some(CompareFunction::GreaterEqual),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        fragment: Some(FragmentState {
            module: &module,
            entry_point: Some(if discard { "fs_mask" } else { "fs" }),
            compilation_options: Default::default(),
            targets: &[Some(TextureFormat::Rgba16Float.into())],
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// 查询区只包含 HDR 和深度的清屏、绘制、存储。整批一次提交，最后才映射。
struct Run<'a> {
    d: &'a Device,
    q: &'a Queue,
    indices: Buffer,
    count: u32,
    color: Texture,
    depth: Texture,
}
impl Run<'_> {
    fn measure(
        &self,
        v: &Buffer,
        p: &RenderPipeline,
        draws: u32,
        indirect: bool,
    ) -> (Vec<f64>, Vec<u32>) {
        let d = self.d;
        assert_eq!(self.count % (draws * 3), 0);
        let batch = self.count / draws;
        let args: Vec<[u32; 5]> = (0..draws).map(|i| [batch, 1, i * batch, 0, 0]).collect();
        let commands = d.create_buffer_init(&util::BufferInitDescriptor {
            label: None,
            contents: bytemuck::cast_slice(&args),
            usage: BufferUsages::INDIRECT,
        });
        let color = self.color.create_view(&Default::default());
        let depth = self.depth.create_view(&Default::default());
        let query = d.create_query_set(&QuerySetDescriptor {
            label: None,
            ty: QueryType::Timestamp,
            count: FRAMES * 2,
        });
        let output = |size, usage| {
            d.create_buffer(&BufferDescriptor {
                label: None,
                size,
                usage: BufferUsages::COPY_SRC | usage,
                mapped_at_creation: false,
            })
        };
        let times = output(u64::from(FRAMES) * 16, BufferUsages::QUERY_RESOLVE);
        let pixels = output(
            u64::from(SIZE.width * SIZE.height) * 8,
            BufferUsages::COPY_DST,
        );
        let mut encoder = d.create_command_encoder(&Default::default());
        for i in 0..FRAMES {
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: &color,
                    resolve_target: None,
                    depth_slice: None,
                    ops: Operations {
                        load: LoadOp::Clear(Color::TRANSPARENT),
                        store: StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                    view: &depth,
                    depth_ops: Some(Operations {
                        load: LoadOp::Clear(0.0),
                        store: StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: Some(RenderPassTimestampWrites {
                    query_set: &query,
                    beginning_of_pass_write_index: Some(i * 2),
                    end_of_pass_write_index: Some(i * 2 + 1),
                }),
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(p);
            pass.set_vertex_buffer(0, v.slice(..));
            pass.set_index_buffer(self.indices.slice(..), IndexFormat::Uint32);
            for j in 0..draws {
                if indirect {
                    pass.draw_indexed_indirect(&commands, u64::from(j) * 20);
                } else {
                    pass.draw_indexed(j * batch..(j + 1) * batch, 0, 0..1);
                }
            }
        }
        encoder.resolve_query_set(&query, 0..FRAMES * 2, &times, 0);
        encoder.copy_texture_to_buffer(
            self.color.as_image_copy(),
            TexelCopyBufferInfo {
                buffer: &pixels,
                layout: TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(SIZE.width * 8),
                    rows_per_image: None,
                },
            },
            SIZE,
        );
        self.q.submit([encoder.finish()]);
        let raw = read_buffer(d, self.q, &times, 0, times.size());
        let tick = |a: &[u32]| u64::from(a[0]) | (u64::from(a[1]) << 32);
        let samples = raw
            .chunks_exact(4)
            .skip(32)
            .map(|t| {
                let delta = tick(&t[2..]).checked_sub(tick(t)).unwrap();
                assert!(delta > 0);
                delta as f64 * f64::from(self.q.get_timestamp_period()) / 1e6
            })
            .collect();
        (samples, read_buffer(d, self.q, &pixels, 0, pixels.size()))
    }
}

#[test]
#[ignore = "真实 GPU 受控网格，输入为校验过的平板二进制数据"]
fn same_pixels_same_indices() {
    let dir = std::env::var_os("XOR_RENDER_GRID_DIR").expect("需要指定已校验的网格目录");
    let dir = std::path::PathBuf::from(dir);
    let (d, q) = device(true);
    let mut result = Vec::new();
    let cases: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.join("cases.json")).unwrap()).unwrap();
    for name in ["full", "medium", "dense"] {
        let bytes = std::fs::read(dir.join("Assets").join(format!("{name}.glb"))).unwrap();
        let offset = cases[name]["offset"].as_u64().unwrap() as usize;
        let (w, h) = match name {
            "full" => (1, 1),
            "medium" => (512, 288),
            _ => (1024, 576),
        };
        let n = (w + 1) * (h + 1);
        let (attributes, indices) = bytes[offset..].split_at(n * 32);
        assert_eq!(indices.len(), w * h * 24);
        let run = Run {
            d: &d,
            q: &q,
            count: (indices.len() / 4) as u32,
            indices: d.create_buffer_init(&util::BufferInitDescriptor {
                label: None,
                contents: indices,
                usage: BufferUsages::INDEX,
            }),
            color: target(&d, TextureFormat::Rgba16Float),
            depth: target(&d, TextureFormat::Depth32Float),
        };
        let mut reference = None;
        let mut modes = vec![
            (72, 1, false, false),
            (40, 1, false, false),
            (40, 1, true, false),
            (40, 1, false, true),
        ];
        if w > 1 {
            modes.extend([(40, 64, false, false), (40, 64, true, false)]);
        }
        for reverse in [false, true] {
            if reverse {
                modes.reverse();
            }
            for &(stride, draws, indirect, discard) in &modes {
                let mut data = vec![0u8; stride * n];
                for (i, row) in data.chunks_exact_mut(stride).enumerate() {
                    row[..12].copy_from_slice(&attributes[i * 12..][..12]);
                    row[12..24].copy_from_slice(&attributes[(n + i) * 12..][..12]);
                    let offset = if stride == 72 { 40 } else { 24 };
                    row[offset..offset + 16]
                        .copy_from_slice(bytemuck::bytes_of(&[0.15f32, 0.55, 0.8, 1.0]));
                }
                let vertex = d.create_buffer_init(&util::BufferInitDescriptor {
                    label: None,
                    contents: &data,
                    usage: BufferUsages::VERTEX,
                });
                let (samples, pixels) = run.measure(
                    &vertex,
                    &pipeline(&d, stride as u64, discard),
                    draws,
                    indirect,
                );
                if let Some(expected) = &reference {
                    assert!(&pixels == expected, "附件不一致");
                } else {
                    assert_eq!(
                        pixels.chunks_exact(2).filter(|px| px[1] != 0).count(),
                        1679616
                    );
                    reference = Some(pixels);
                }
                result.push(
                    serde_json::json!({"mesh":name,"stride":stride,"draws":draws,
                    "indirect":indirect,"discard":discard,"reverse":reverse,"gpu":samples}),
                );
            }
        }
    }
    save(
        "vertex-fetch",
        "json",
        &serde_json::to_vec(&result).unwrap(),
    );
}
