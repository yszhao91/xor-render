//! 只读仪表也是真实GPU拥有者；所有实际clone始终配对原allocation凭证。
use super::*;
use crate::canvas_wgpu::resource_budget::ResourceLease;
use crate::canvas_wgpu::scene::environment::EnvironmentTestOutputs;

pub(super) struct Frozen {
    outputs: Option<EnvironmentTestOutputs>,
    group: Option<wgpu::BindGroup>,
    leases: Vec<ResourceLease>,
    used_bytes: u64,
}

impl Frozen {
    pub fn new(renderer: &WgpuCanvasRenderer) -> Self {
        let (group, leases) = renderer.scene.test_lighting_binding_resources();
        Self {
            outputs: renderer.scene.environment.test_outputs(),
            group: Some(group),
            leases,
            used_bytes: renderer.scene.environment.test_budget().used_bytes(),
        }
    }

    pub fn environment_only(renderer: &WgpuCanvasRenderer) -> Self {
        Self {
            outputs: renderer.scene.environment.test_outputs(),
            group: None,
            leases: Vec::new(),
            used_bytes: renderer.scene.environment.test_budget().used_bytes(),
        }
    }

    pub fn assert_unchanged(&self, renderer: &WgpuCanvasRenderer) {
        let other = if self.group.is_some() {
            Self::new(renderer)
        } else {
            Self::environment_only(renderer)
        };
        assert_eq!(self.group, other.group, "纯拒绝不能发布新的group2");
        assert_eq!(
            self.used_bytes, other.used_bytes,
            "准入失败必须退还所有新增环境Reservation"
        );
        assert_eq!(self.leases.len(), other.leases.len());
        for (a, b) in self.leases.iter().zip(&other.leases) {
            assert!(a.same_allocation(b));
        }
        let a = self.outputs.as_ref().unwrap();
        let b = other.outputs.as_ref().unwrap();
        for (a, b) in [
            (&a.diffuse, &b.diffuse),
            (&a.prefilter, &b.prefilter),
            (&a.dfg, &b.dfg),
        ] {
            assert_eq!(a.texture, b.texture);
            assert_eq!(a.view, b.view);
            assert!(a.lease.same_allocation(&b.lease));
        }
        assert_eq!(a.params.buffer, b.params.buffer);
        assert!(a.params.lease.same_allocation(&b.params.lease));
        for (a, b) in [
            (a.panorama.as_ref(), b.panorama.as_ref()),
            (a.source_cube.as_ref(), b.source_cube.as_ref()),
            (
                a.projection_radiance.as_ref(),
                b.projection_radiance.as_ref(),
            ),
            (
                a.projection_directions.as_ref(),
                b.projection_directions.as_ref(),
            ),
        ] {
            assert_eq!(a.is_some(), b.is_some());
            if let (Some(a), Some(b)) = (a, b) {
                assert_eq!(a.texture, b.texture);
                assert_eq!(a.view, b.view);
                assert!(a.lease.same_allocation(&b.lease));
            }
        }
    }
}

pub(super) fn no_render(
    renderer: &mut WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> support::frame::Pending {
    support::frame::encode_requests(renderer, device, queue, [1, 1], [1, 1], &[]).unwrap()
}

pub(super) fn settle(
    renderer: &mut WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) {
    support::frame::wait(device);
    drop(renderer.upload_pool.begin(device).unwrap());
    // 真实空帧触发生产collect，不人工清空scratch或伪置Ready。
    no_render(renderer, device, queue).submit(device, queue);
    drop(renderer.upload_pool.begin(device).unwrap());
}

pub(super) fn fresh(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    scene: &CanvasSceneSnapshot,
    assets: &crate::production::RenderAssetSnapshot,
    config: ProductionRendererConfig,
) -> support::frame::Capture {
    support::frame::encode(
        &mut support::renderer(device, scene, assets, config),
        device,
        queue,
        [64, 64],
    )
    .unwrap()
    .submit(device, queue)
}

/// 不合法HDR能力的旧拒绝专项只验证原降级合同，不宣称实验mode执行。
pub(super) fn fresh_unforced(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    scene: &CanvasSceneSnapshot,
    assets: &crate::production::RenderAssetSnapshot,
    config: ProductionRendererConfig,
) -> support::frame::Capture {
    support::frame::encode(
        &mut support::renderer_unforced(device, scene, assets, config),
        device,
        queue,
        [64, 64],
    )
    .unwrap()
    .submit(device, queue)
}
