//! 一次构造的合成10k场景与同payload修订；解析场生成不混入测量的输入时间。
use super::*;
use crate::production::RenderAssetSnapshot;

pub(super) struct Fixture {
    pub width: u32,
    pub scene: CanvasSceneSnapshot,
    pub first: RenderAssetSnapshot,
    pub updated: RenderAssetSnapshot,
    pub preparation_ns: u128,
}

impl Fixture {
    pub fn new(width: u32) -> Self {
        let started = web_time::Instant::now();
        let field = fixtures::Field::Gaussian {
            direction: oracle::unit([-0.35, 0.1, 1.0]),
            sigma: 0.06,
        };
        let first = fixtures::analytic(width, field, 1);
        let updated = fixtures::analytic(width, field, 2);
        assert_eq!(
            first.content_id(),
            updated.content_id(),
            "同payload修订不能冒称像素变化"
        );
        let (mut scene, mut first_assets) = fixtures::scene(&first);
        let object = scene.objects[0].clone();
        scene.objects = (0..10000)
            .map(|index| {
                let mut next = object.clone();
                next.id = format!("e37-perf-object-{index}");
                next.position = [
                    (index % 100) as f32 * 0.018 - 0.891,
                    (index / 100) as f32 * 0.018 - 0.891,
                    0.0,
                ];
                next.scale = [0.008; 3];
                next
            })
            .collect();
        let mut updated_assets = first_assets.clone();
        updated_assets.environments = vec![updated];
        first_assets.environments = vec![first];
        Self {
            width,
            scene,
            first: first_assets,
            updated: updated_assets,
            preparation_ns: started.elapsed().as_nanos(),
        }
    }

    pub fn renderer(
        &self,
        device: &wgpu::Device,
        lanes: u32,
        stages: bool,
    ) -> (WgpuCanvasRenderer, u128) {
        let started = web_time::Instant::now();
        let mut config = support::config();
        config.gpu_visibility = false;
        let mut renderer = WgpuCanvasRenderer::with_config(device, FORMAT, 1, config);
        renderer
            .scene
            .environment
            .test_force_diffuse_workgroup_lanes(lanes)
            .unwrap();
        renderer
            .scene
            .gpu_timer
            .test_set_environment_stage_timing(stages);
        renderer.set_display_style(CanvasDisplayStyle::Shaded);
        (renderer, started.elapsed().as_nanos())
    }

    pub fn inputs(&self, renderer: &mut WgpuCanvasRenderer, updated: bool) -> u128 {
        let started = web_time::Instant::now();
        renderer.set_assets(if updated { &self.updated } else { &self.first });
        renderer.set_scene(&self.scene);
        started.elapsed().as_nanos()
    }
}
