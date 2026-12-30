//! 同一设备、同一套光照公式。改变插值、提交、索引顺序和附件操作，结果不参与产品选路。
use super::*;

fn variants() -> Vec<(&'static str, String)> {
    let light = source(STEPS.iter().find(|(k, _)| *k == "light").unwrap().1);
    let flat = source("vec3f(1)");
    let mut result = vec![
        ("light", light.clone()),
        ("smooth", light.replace("@interpolate(flat) ", "")),
        (
            "constant",
            light.replace(
                "normalize(n),p,row",
                "normalize(n),p,vec4f(0.15,0.55,0.0,0.7)",
            ),
        ),
        ("indirect", light.clone()),
        ("discard_depth", light),
        ("color", flat.clone()),
        ("depth", flat),
    ];
    for key in ["normal", "view", "halfway", "distribution", "smith"] {
        let item = STEPS.iter().find(|(k, _)| *k == key).unwrap();
        result.push((item.0, source(item.1)));
    }
    result
}

#[test]
#[ignore = "后端吞吐量，同版、同场输入，绝对时间不得跨设备相减"]
fn throughput_matrix() {
    let path = |name| std::path::PathBuf::from(std::env::var_os(name).unwrap());
    let base = path("XOR_RENDER_GRID_DIR");
    let out = path("XOR_RENDER_PROBE_OUT");
    let (d, q) =
        crate::canvas_wgpu::scene::gpu_tests::runtime_support::device_with_optional_features(
            true,
            None,
            Features::PIPELINE_STATISTICS_QUERY,
        );
    let mut pipelines = Vec::new();
    for (name, source) in variants() {
        let mask = if name == "depth" {
            ColorWrites::empty()
        } else {
            ColorWrites::ALL
        };
        pipelines.push((name, probe_pipeline(&d, 40, false, &source, mask)));
    }
    let mut results = Vec::new();
    for mesh in ["full", "medium", "dense", "block8", "block16"] {
        let (v, indices, count) = geometry(&d, &base, mesh);
        let run = Run {
            d: &d,
            q: &q,
            indices,
            count,
            color: target(&d, TextureFormat::Rgba16Float),
            depth: target(&d, TextureFormat::Depth32Float),
        };
        let mut reference: Vec<u32> = Vec::new();
        for reverse in [false, true] {
            if reverse {
                pipelines.reverse();
            }
            for &(key, ref pipe) in &pipelines {
                if mesh.starts_with("block") && !matches!(key, "light" | "color" | "indirect") {
                    continue;
                }
                let op = if key == "discard_depth" {
                    StoreOp::Discard
                } else {
                    StoreOp::Store
                };
                let (gpu, data) = run.measure_depth(&v, pipe, 1, key == "indirect", op);
                let coverage = data.chunks_exact(2).filter(|p| p[1] >> 16 != 0).count();
                assert_eq!(coverage, if key == "depth" { 0 } else { 1679616 });
                if reference.is_empty() {
                    assert_eq!(key, "light");
                    reference.clone_from(&data);
                }
                let differences = data
                    .chunks_exact(2)
                    .zip(reference.chunks_exact(2))
                    .filter(|(a, b)| a != b)
                    .count();
                if matches!(key, "light" | "indirect" | "discard_depth") {
                    assert_eq!(differences, 0);
                }
                let counts = if key == "light" {
                    run.invocations(&v, pipe)
                } else {
                    None
                };
                results.push(
                    serde_json::json!({"mesh":mesh,"key":key,"gpu":gpu,"reverse":reverse,
                    "invocations":counts,"pixels_changed":differences,"coverage":coverage,"triangles":count/3}),
                );
            }
        }
        pipelines.reverse();
    }
    std::fs::write(out, serde_json::to_vec(&results).unwrap()).unwrap();
}

impl Run<'_> {
    // 额外发一遍原始直射，不把计数查询或 CPU 读回混进上面 64 个时间戳。
    fn invocations(&self, vertices: &Buffer, pipeline: &RenderPipeline) -> Option<[u64; 4]> {
        if !self
            .d
            .features()
            .contains(Features::PIPELINE_STATISTICS_QUERY)
        {
            return None;
        }
        use PipelineStatisticsTypes as Stat;
        let query = self.d.create_query_set(&QuerySetDescriptor {
            label: None,
            count: 1,
            ty: QueryType::PipelineStatistics(
                Stat::VERTEX_SHADER_INVOCATIONS
                    | Stat::CLIPPER_INVOCATIONS
                    | Stat::CLIPPER_PRIMITIVES_OUT
                    | Stat::FRAGMENT_SHADER_INVOCATIONS,
            ),
        });
        let result = self.d.create_buffer(&BufferDescriptor {
            label: None,
            size: 32,
            usage: BufferUsages::QUERY_RESOLVE | BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let mut encoder = self.d.create_command_encoder(&Default::default());
        let color = self.color.create_view(&Default::default());
        let depth = self.depth.create_view(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("独立计数，原直射"),
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: &color,
                    depth_slice: None,
                    resolve_target: None,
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
                ..Default::default()
            });
            pass.set_pipeline(pipeline);
            pass.set_vertex_buffer(0, vertices.slice(..));
            pass.set_index_buffer(self.indices.slice(..), IndexFormat::Uint32);
            pass.begin_pipeline_statistics_query(&query, 0);
            pass.draw_indexed(0..self.count, 0, 0..1);
            pass.end_pipeline_statistics_query();
        }
        encoder.resolve_query_set(&query, 0..1, &result, 0);
        self.q.submit([encoder.finish()]);
        let words = read_buffer(self.d, self.q, &result, 0, 32);
        Some(std::array::from_fn(|i| {
            u64::from(words[2 * i]) | (u64::from(words[2 * i + 1]) << 32)
        }))
    }
}
