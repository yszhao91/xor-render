//! 纹理单独可准入但资产与对象联合超限时，全部生产缓存必须保持旧版本。
use super::texture_uploads::{assets, config, reference, scene};
use super::*;
use crate::{
    canvas_wgpu::{
        scene::{
            bounds::SceneAabb,
            materials::{MaterialBindingKey, MaterialParameters},
            mesh::{SceneInstance, SceneVertex},
        },
        CanvasRenderError,
    },
    production::{
        MaterialLibraryIssue, RenderMaterialAsset, RenderMeshAsset, ResolvedRenderMaterial,
    },
};
use std::{collections::HashMap, ops::Range};

#[test]
#[ignore = "真实GPU：纹理单独可上传而对象联合超预算时缓存不提前提交，重试与fresh蓝纹理逐像素一致"]
fn assets_and_full_scene_admission_reject_atomically_before_cache_commit() {
    let (device, queue) = device(false);
    let mut config = config();
    config.upload_staging_budget_bytes = 128 * 1024;
    config.max_pending_upload_frames = 2; // 一帧held后，失败不能再挂取消日志占满第二个槽。
    let old_assets = assets([180, 30, 20, 255], 1, [37, 19]);
    let mut new_assets = assets([30, 20, 180, 255], 2, [37, 19]);
    new_assets.meshes[0].revision = 2;
    new_assets.materials.push(RenderMaterialAsset {
        named_parameters: Default::default(),
        program: None,
        key: "unused-admission-material".into(),
        revision: 2,
        label: "准入后才提交的材质".into(),
        surface: Default::default(),
        textures: Default::default(),
    });
    let prior_scene = scene();
    let mut renderer = WgpuCanvasRenderer::with_config(&device, FORMAT, 1, config);
    assert!(
        renderer.scene.instance_buffers.storage_buffers().is_some(),
        "本专项必须获准Storage生产路径，不能静默跳过"
    );
    renderer.set_assets(&old_assets);
    renderer.set_scene(&prior_scene);
    let prior = super::image::pixels(
        &render_frame(&mut renderer, &device, &queue),
        &device,
        &queue,
    );
    let (held_target, held) =
        super::local_lighting_support::encode(&mut renderer, &device, &queue).unwrap();
    let mut expanded = prior_scene.clone();
    for index in 1..1001 {
        let mut object = prior_scene.objects[0].clone();
        object.id = format!("asset-admission-{index}");
        expanded.objects.push(object);
    }
    // 同时产生非零灯表预留，确认后期对象拒绝也退款尚未消费的ResourceReservation。
    expanded.lights = super::local_lighting_support::fixture(6).0.lights;
    renderer.set_assets(&new_assets);
    renderer.set_scene(&expanded);
    let before = snapshot(&renderer);
    let gpu_buffers = object_buffers(&renderer);
    let texture = renderer
        .scene
        .materials
        .as_ref()
        .unwrap()
        .test_asset_texture("paint");
    let bindings = material_bindings(&renderer);
    let dirty = (
        renderer.assets_dirty,
        renderer.scene_dirty,
        renderer.lighting_dirty,
    );
    let live = renderer.scene.local_lighting.budget.used_bytes();
    let light_id = renderer.scene.local_lighting.table.lease.id();
    let max_chunk = {
        let frame = renderer.upload_pool.begin(&device).unwrap();
        assert_eq!(frame.reserved(), 65536, "held帧实际占用一块64KiB暂存");
        frame.max_chunk_bytes()
    };
    let asset_plan = renderer
        .scene
        .plan_asset_upload(&new_assets, &device, max_chunk)
        .unwrap();
    let texture_bytes = asset_plan.staging_bytes();
    assert!(
        texture_bytes > 0
            && texture_bytes + crate::canvas_wgpu::uploads::FRAME_UNIFORM_RESERVE < 65536,
        "必须证明纹理单独可上传，不能误测成早期纹理压力拒绝"
    );
    let objects = renderer
        .scene
        .plan_asset_scene_resources(&device, &expanded, renderer.gizmo_mode, &asset_plan)
        .unwrap();
    assert!(
        objects.staging_bytes + texture_bytes + crate::canvas_wgpu::uploads::FRAME_UNIFORM_RESERVE
            > 65536
    );
    drop(objects);
    drop(asset_plan);
    let request = RenderCanvasRequest {
        auxiliary_outputs: Default::default(),
        view_camera: None,
        id: "asset-admission".into(),
        rect: PhysicalCanvasRect::new(0, 0, 64, 64),
        profile: RenderCanvasProfile::Scene3D,
        clear_color: [0.0, 0.0, 0.0, 1.0],
    };
    let lights = renderer
        .scene
        .plan_light_frame(
            &device,
            &expanded,
            &crate::canvas_wgpu::scene::gpu_tests::view_plan::resolve(
                &renderer,
                &[request],
                [64, 64],
            ),
            true,
        )
        .unwrap();
    assert!(renderer.scene.local_lighting.budget.used_bytes() > live);
    drop(lights);
    assert_eq!(renderer.scene.local_lighting.budget.used_bytes(), live);
    assert!(matches!(
        super::local_lighting_support::encode(&mut renderer, &device, &queue),
        Err(CanvasRenderError::UploadBudgetExceeded {
            max_bytes: 131072,
            ..
        })
    ));
    assert_eq!(snapshot(&renderer), before);
    assert_eq!(object_buffers(&renderer), gpu_buffers);
    assert_eq!(material_bindings(&renderer), bindings);
    assert_eq!(
        renderer
            .scene
            .materials
            .as_ref()
            .unwrap()
            .test_asset_texture("paint"),
        texture
    );
    assert_eq!(
        (
            renderer.assets_dirty,
            renderer.scene_dirty,
            renderer.lighting_dirty
        ),
        dirty
    );
    assert!(renderer.assets_dirty, "拒绝不能提前清除权威资产更新请求");
    assert_eq!(renderer.scene.local_lighting.budget.used_bytes(), live);
    assert_eq!(renderer.scene.local_lighting.table.lease.id(), light_id);
    // 旧修订仍匹配缓存、新修订仍需上传；句柄不变之外还检验版本没有提前推进。
    assert_eq!(
        renderer
            .scene
            .plan_asset_upload(&old_assets, &device, max_chunk)
            .unwrap()
            .staging_bytes(),
        0
    );
    assert_eq!(
        renderer
            .scene
            .plan_asset_upload(&new_assets, &device, max_chunk)
            .unwrap()
            .staging_bytes(),
        texture_bytes
    );

    renderer.set_scene(&prior_scene); // 保留蓝rev2资产，仅恢复为可准入的单对象。
    let (retried_target, retried) =
        super::local_lighting_support::encode(&mut renderer, &device, &queue).unwrap();
    queue.submit([held.finish(), retried.finish()]);
    let old = super::image::pixels(&held_target, &device, &queue);
    let actual = super::image::pixels(&retried_target, &device, &queue);
    assert_eq!(old, prior, "失败前已编码的旧红帧必须保持正确");
    assert_eq!(actual, reference(&new_assets, &device, &queue));
    assert_ne!(actual, prior, "蓝纹理必须真实改变Fragment图像");
    assert!(!renderer.assets_dirty);
    assert_ne!(
        renderer
            .scene
            .materials
            .as_ref()
            .unwrap()
            .test_asset_texture("paint"),
        texture
    );
    assert_eq!(renderer.scene.asset_meshes["curved"].revision, 2);
    assert!(renderer
        .scene
        .material_library
        .get("unused-admission-material")
        .is_some());
    super::image::save("asset-admission-held-red", "rgba", &old);
    super::image::save("asset-admission-retried-blue", "rgba", &actual);
}

type Batch = (MaterialBindingKey, Range<u32>, Range<u32>, Range<u32>);
#[derive(Debug, PartialEq)]
pub(super) struct Snapshot {
    vertices: Vec<SceneVertex>,
    indices: Vec<u32>,
    instances: Vec<SceneInstance>,
    owners: Vec<Option<String>>,
    parameters: Vec<MaterialParameters>,
    material_indices: Vec<u32>,
    batches: Vec<Batch>,
    bounds: Vec<(usize, String, Option<SceneAabb>)>,
    bound_root: Option<SceneAabb>,
    materials: HashMap<String, ResolvedRenderMaterial>,
    material_issues: Vec<MaterialLibraryIssue>,
    meshes: HashMap<String, RenderMeshAsset>,
}

pub(super) fn snapshot(renderer: &WgpuCanvasRenderer) -> Snapshot {
    let scene = &renderer.scene;
    let mesh = &scene.mesh;
    Snapshot {
        vertices: mesh.vertices.clone(),
        indices: mesh.indices.clone(),
        instances: mesh.instances.clone(),
        owners: mesh.instance_objects.clone(),
        parameters: mesh.material_parameters.clone(),
        material_indices: mesh.instance_materials.clone(),
        batches: mesh
            .batches
            .iter()
            .map(|batch| {
                (
                    batch.material_key.clone(),
                    batch.indices.clone(),
                    batch.edge_indices.clone(),
                    batch.instances.clone(),
                )
            })
            .collect(),
        bounds: scene
            .bounds
            .world_records()
            .map(|(index, id, bounds)| (index, id.to_owned(), bounds))
            .collect(),
        bound_root: scene.bounds.root(),
        materials: scene
            .material_library
            .iter()
            .map(|(key, material)| (key.clone(), material.clone()))
            .collect(),
        material_issues: scene.material_library.issues().to_vec(),
        meshes: scene.asset_meshes.clone(),
    }
}

pub(super) fn material_bindings(renderer: &WgpuCanvasRenderer) -> Vec<wgpu::BindGroup> {
    let materials = renderer.scene.materials.as_ref().unwrap();
    renderer
        .scene
        .mesh
        .batches
        .iter()
        .map(|batch| materials.bind_group(&batch.material_key).clone())
        .collect()
}

pub(super) fn object_buffers(renderer: &WgpuCanvasRenderer) -> Vec<wgpu::Buffer> {
    let scene = &renderer.scene;
    let mut buffers: Vec<_> = scene
        .geometry_pages
        .test_pages()
        .into_iter()
        .flatten()
        .map(|(buffer, _lease)| buffer)
        .collect();
    buffers.extend(
        scene
            .instance_buffers
            .storage_buffers()
            .unwrap()
            .into_iter()
            .cloned(),
    );
    if let Some(material) = scene.instance_buffers.material_buffer() {
        buffers.push(material.clone());
    }
    buffers
}
