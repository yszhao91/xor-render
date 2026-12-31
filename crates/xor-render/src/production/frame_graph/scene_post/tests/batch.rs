//! 联合更新和原逐域入口的结果应完全相同，含取消后的下次重试。
use super::*;

fn fixture(config: ProductionRendererConfig) -> (CompiledProductionGraph, FinalGraphResources) {
    let base = CompiledProductionGraph::compile(config)
        .unwrap()
        .with_auxiliary_outputs(config, auxiliary())
        .unwrap();
    let resources = FinalGraphResources {
        scene_post: with_post(config).scene_post_layout().clone(),
        particles: Arc::new(
            ParticleGraphLayout::new(vec![ParticleGraphEmitter {
                capacity: 1,
                view_stride: 320,
                buffers: std::array::from_fn(|i| ParticleGraphBuffer {
                    allocation_id: 100 + i as u64,
                    logical_bytes: [64, 64, 4, 16, 96, 5120][i],
                }),
            }])
            .unwrap(),
        ),
        texture_streaming: Arc::new(
            TextureStreamingGraphLayout::new(vec![TextureStreamingGraphTexture {
                allocation_id: 701,
                logical_bytes: 64,
                extent: [4, 4],
                mip_count: 1,
                format: MaterialGraphTextureFormat::Rgba8Unorm,
            }])
            .unwrap(),
        ),
        wind: Some(WindGraphBuffer {
            allocation_id: 77,
            logical_bytes: 64,
            stride: 64,
            recipes: 1,
        }),
        cloud_volume: Some(78),
        ..Default::default()
    };
    (base, resources)
}

// 对照与生产入口在同一二进制内运行。旧路径不计各目录之间额外的克隆。
fn separate(
    base: CompiledProductionGraph,
    config: ProductionRendererConfig,
    r: FinalGraphResources,
) -> CompiledProductionGraph {
    base.with_texture_streaming_resources(config, r.texture_streaming)
        .unwrap()
        .with_wind_resources(config, r.wind)
        .unwrap()
        .with_weather_buffers(config, r.cloud_volume, r.shelter)
        .unwrap()
        .with_particle_resources(config, r.particles)
        .unwrap()
        .with_scene_post_resources(config, r.scene_post)
        .unwrap()
}

#[test]
fn batch_preserves_layouts_order_and_rejection_before_publication() {
    let config = ProductionRendererConfig::default();
    let (base, resources) = fixture(config);
    let expected = separate(base.clone(), config, resources.clone());
    let mut bad = resources.clone();
    bad.wind.as_mut().unwrap().logical_bytes -= 1;
    assert!(base.clone().with_final_resources(config, bad).is_err());
    let missing_depth = CompiledProductionGraph::compile(config).unwrap();
    assert!(missing_depth
        .with_final_resources(config, resources.clone())
        .is_err());
    let changed = ProductionRendererConfig {
        scene_msaa: crate::production::SceneMsaaMode::Msaa4x,
        ..config
    };
    assert!(base
        .clone()
        .with_final_resources(changed, resources.clone())
        .is_err());
    for _ in 0..2 {
        let candidate = base
            .clone()
            .with_final_resources(config, resources.clone())
            .unwrap();
        assert_eq!(candidate, expected);
        assert_eq!(candidate.final_resources(), &resources);
        assert_eq!(
            candidate
                .with_final_resources(config, Default::default())
                .unwrap(),
            base
        );
    }
}

#[test]
#[ignore = "显式测量同一帧五个资源目录变化的 CPU 成本，单位 ns"]
fn measure_combined_graph() {
    use std::hint::black_box;
    let config = ProductionRendererConfig::default();
    let (base, resources) = fixture(config);
    let expected = separate(base.clone(), config, resources.clone());
    for round in 0..12 {
        for batch in [round % 2 == 1, round % 2 == 0] {
            let start = std::time::Instant::now();
            for _ in 0..256 {
                let graph = if batch {
                    base.clone()
                        .with_final_resources(config, resources.clone())
                        .unwrap()
                } else {
                    separate(base.clone(), config, resources.clone())
                };
                assert_eq!(black_box(&graph), &expected);
            }
            println!(
                "joint round={round} batch={batch} ns={}",
                start.elapsed().as_nanos() / 256
            );
        }
    }
}
