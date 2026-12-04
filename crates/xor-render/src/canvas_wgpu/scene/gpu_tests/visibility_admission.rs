//! 实际生产两条可见性路径的上传准入回归；不把旧句柄恒等虚报为Device创建计数。
use super::*;
use crate::canvas_wgpu::{
    scene::{bounds::SceneBounds, mesh::build_scene},
    uploads::FrameUploadPool,
    CanvasRenderError,
};

#[path = "visibility_admission_io.rs"]
mod io;
use io::output;
#[path = "visibility_admission_state.rs"]
mod state;
use state::{bounds, versions};

const CHUNK: u64 = 65536;
const UPLOAD_LIMIT: u64 = CHUNK * 2;
const OBJECTS: usize = 257;

fn fixture() -> CanvasSceneSnapshot {
    CanvasSceneSnapshot {
        objects: (0..OBJECTS)
            .map(|index| {
                let mut object =
                    CanvasSceneObject::new(format!("part-{index}"), CanvasSceneShape::Cube);
                object.position = [
                    (index % 17) as f32 * 0.12 - 0.96,
                    (index / 17) as f32 * 0.12 - 0.9,
                    0.0,
                ];
                object.scale = [0.055; 3];
                object.cast_shadows = false;
                object.material.inline_surface.unlit = true;
                object.material.inline_surface.base_color = [0.15, 0.65, 0.3, 1.0];
                object
            })
            .collect(),
        ..Default::default()
    }
}

#[test]
#[ignore = "真实GPU：完整网格/兼容空间重排在CPU计划后上传拒绝，旧版本与CPU缓存不变，完成重试图像一致"]
fn visibility_upload_admission_preserves_both_production_paths_and_recovers_after_completion() {
    let (device, queue) = device(false);
    let config = ProductionRendererConfig {
        gpu_spatial_visibility: true,
        shadow_quality: ShadowQuality::Disabled,
        upload_staging_budget_bytes: UPLOAD_LIMIT,
        ..Default::default()
    };
    for full_mesh in [false, true] {
        let phase = if full_mesh {
            "full-mesh"
        } else {
            "compatible-spatial"
        };
        let base = fixture();
        let mut renderer = WgpuCanvasRenderer::with_config(&device, FORMAT, 1, config);
        renderer.set_scene(&base);
        let before_image = super::image::pixels(
            &render_frame(&mut renderer, &device, &queue),
            &device,
            &queue,
        );
        assert!(renderer.diagnostics().capabilities.gpu_spatial_visibility);
        assert!(
            before_image
                .as_chunks::<4>()
                .0
                .iter()
                .any(|p| p[..3].iter().any(|v| *v != 0)),
            "必须有真实表面图像"
        );
        // 基线已完成；稳定未提交帧恰占64KiB，其余容量不能令新完整计划获准。
        renderer.upload_pool = FrameUploadPool::new(&device, UPLOAD_LIMIT, 8);
        let (pending_texture, pending) =
            super::frame_snapshots::encode(&mut renderer, &device, &queue);
        assert_eq!(renderer.diagnostics().upload_pool_reserved_bytes, CHUNK);
        let before_pending_transfers = renderer.upload_pool.test_pending_transfer_count();
        let before_versions = versions(&renderer);
        let before_bounds = bounds(&renderer);
        let before_bounds_capacity = renderer.scene.bounds.capacity_bytes();
        let before_cache_capacity = renderer.scene.instance_cache.capacity_bytes();
        let before_instances = renderer.scene.mesh.instances.clone();
        let before_owners = renderer.scene.mesh.instance_objects.clone();
        let mut changed = base.clone();
        changed.objects.reverse();
        for object in &mut changed.objects {
            object.position[0] += 0.45;
            if full_mesh {
                object.shape = CanvasSceneShape::Sphere;
            }
        }
        let next_bounds = SceneBounds::build(
            &changed,
            &renderer.scene.primitives,
            &renderer.scene.asset_meshes,
        )
        .unwrap();
        let visibility = renderer.scene.visibility.as_ref().unwrap();
        if full_mesh {
            assert!(renderer
                .scene
                .instance_cache
                .plan(&changed, renderer.gizmo_mode)
                .is_none());
            let mesh = build_scene(
                &changed,
                renderer.gizmo_mode,
                &renderer.scene.primitives,
                &renderer.scene.asset_meshes,
                &renderer.scene.material_library,
                renderer.scene.pipelines.storage_instances,
            );
            let cpu = visibility
                .plan_mesh(&device.limits(), &mesh, &next_bounds)
                .unwrap();
            assert_eq!(cpu.staging_bytes, 0);
        } else {
            let changes = renderer
                .scene
                .instance_cache
                .plan(&changed, renderer.gizmo_mode)
                .unwrap();
            assert_eq!(changes.writes.len(), OBJECTS);
            let cpu = visibility
                .plan_spatial_rebuild(&device.limits(), &renderer.scene.mesh, &next_bounds)
                .unwrap()
                .unwrap();
            assert_eq!(cpu.staging_bytes, 0);
            assert_eq!(cpu.visibility_capacity_bytes, before_versions.1);
        }
        // &Limits及只含CPU字段的计划是无GPU创建的结构证；本测试没有伪造设备分配计数。
        renderer.set_scene(&changed);
        assert!(renderer.scene_dirty);
        let rejected_texture = output(&device);
        let view = rejected_texture.create_view(&Default::default());
        let mut rejected = device.create_command_encoder(&Default::default());
        let result = renderer.render(
            WgpuCanvasTarget {
                device: &device,
                queue: &queue,
                encoder: &mut rejected,
                color_view: &view,
                resolve_target: None,
                format: FORMAT,
                width: 64,
                height: 64,
                sample_count: 1,
            },
            &[RenderCanvasRequest {
                auxiliary_outputs: Default::default(),
                view_camera: None,
                id: "visibility-admission".into(),
                rect: PhysicalCanvasRect::new(0, 0, 64, 64),
                profile: RenderCanvasProfile::Scene3D,
                clear_color: [0.0, 0.0, 0.0, 1.0],
            }],
        );
        let Err(CanvasRenderError::UploadBudgetExceeded {
            requested_bytes,
            reserved_bytes,
            max_bytes,
        }) = result
        else {
            panic!("{phase} 应在业务预留阶段拒绝: {result:?}");
        };
        assert!(
            requested_bytes > CHUNK && requested_bytes <= UPLOAD_LIMIT,
            "完整CPU计划必须在首次prepare被真实上传额度拒绝: {requested_bytes}"
        );
        // 首次prepare先模拟全部需求，拒绝前不分配旧12544B保底对应的额外64KiB。
        assert_eq!(reserved_bytes, CHUNK);
        assert_eq!(max_bytes, UPLOAD_LIMIT);
        io::assert_pure_rejection_pool(
            &mut renderer,
            &device,
            phase,
            requested_bytes,
            before_pending_transfers,
        );
        assert_eq!(
            versions(&renderer),
            before_versions,
            "{phase} 不能交换catalog/visible/args/hierarchy版本"
        );
        assert_eq!(bounds(&renderer), before_bounds);
        assert_eq!(
            renderer.scene.bounds.capacity_bytes(),
            before_bounds_capacity
        );
        assert_eq!(
            renderer.scene.instance_cache.capacity_bytes(),
            before_cache_capacity
        );
        assert_eq!(renderer.scene.mesh.instances, before_instances);
        assert_eq!(renderer.scene.mesh.instance_objects, before_owners);
        assert!(renderer
            .scene
            .instance_cache
            .plan(&base, renderer.gizmo_mode)
            .unwrap()
            .writes
            .is_empty());
        // Delta索引读取原source_records，额外发现兼容重排被提前写入CPU来源映射的错误。
        assert!(renderer
            .scene
            .instance_cache
            .plan_delta_with_mesh(&base, &[0], renderer.gizmo_mode, true, &renderer.scene.mesh)
            .unwrap()
            .writes
            .is_empty());
        // 拒绝早于replay，空拒绝编码器仍可在真实pending之后提交，重试覆盖两入口。
        queue.submit([pending.finish(), rejected.finish()]);
        device
            .poll(wgpu::PollType::Wait {
                submission_index: None,
                timeout: Some(Duration::from_secs(30)),
            })
            .unwrap();
        assert_eq!(
            super::image::pixels(&pending_texture, &device, &queue),
            before_image
        );
        let actual = super::image::pixels(
            &render_frame(&mut renderer, &device, &queue),
            &device,
            &queue,
        );
        let after = versions(&renderer);
        if full_mesh {
            for index in 0..4 {
                assert_ne!(after.0[index], before_versions.0[index]);
            }
            assert!(renderer.diagnostics().scene_mesh_rebuilt);
        } else {
            for index in 0..3 {
                assert_eq!(after.0[index], before_versions.0[index]);
            }
            assert_ne!(after.0[3], before_versions.0[3]);
            assert!(!renderer.diagnostics().scene_mesh_rebuilt);
            assert_eq!(
                renderer.diagnostics().instance_records_updated,
                OBJECTS as u32
            );
        }
        assert!(renderer.diagnostics().spatial.tree_rebuilt);
        assert!(renderer.diagnostics().upload_pool_reserved_bytes <= UPLOAD_LIMIT);
        let mut fresh = WgpuCanvasRenderer::with_config(&device, FORMAT, 1, config);
        fresh.set_scene(&changed);
        let expected =
            super::image::pixels(&render_frame(&mut fresh, &device, &queue), &device, &queue);
        assert_eq!(actual, expected, "{phase} 重试图像必须与独立装配一致");
        assert_ne!(actual, before_image, "重试不能只画上一有效场景");
        super::image::save(
            &format!("visibility-admission-{phase}-before"),
            "rgba",
            &before_image,
        );
        super::image::save(
            &format!("visibility-admission-{phase}-actual"),
            "rgba",
            &actual,
        );
        super::image::save(
            &format!("visibility-admission-{phase}-fresh"),
            "rgba",
            &expected,
        );
    }
}
