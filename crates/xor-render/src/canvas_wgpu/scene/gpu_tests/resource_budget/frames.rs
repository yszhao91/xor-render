//! 生产33→65→129灯完整新旧容量准入、失败原子性与完成后重试。
use super::{super::*, support::*};
use crate::canvas_wgpu::CanvasRenderError;

#[test]
#[ignore = "真实GPU：延迟灯表扩容计入旧+新，拒绝不污染缓存，提交完成可重试并匹配HDR"]
fn local_light_growth_accounts_for_all_versions_and_retries_after_completion() {
    let (device, queue) = device(false);
    // 64²XY：33灯=4096+(32+160)=4288，65灯=8192+(48+160)=8400。
    // 129灯新分配=16384+(80+160)=16624；只允许65当前+129新增，拒绝再保留33旧版本。
    const LIMIT: u64 = 8400 + 16624;
    let (mut scene, assets) = fixture(33);
    let mut renderer = renderer(&device, &scene, &assets, LIMIT);
    encode(&mut renderer, &device, &queue)
        .unwrap()
        .submit(&device, &queue);

    scene.lights[32].color = [0.8, 0.2, 0.1];
    renderer.set_scene(&scene);
    let first_scene = scene.clone();
    let first = encode(&mut renderer, &device, &queue).unwrap();
    assert_eq!(first.lighting.tracked_current_capacity_bytes, 4288);
    assert_eq!(first.lighting.tracked_live_capacity_bytes, 4288);
    scene.lights = fixture(65).0.lights;
    renderer.set_scene(&scene);
    let second_scene = scene.clone();
    let second = encode(&mut renderer, &device, &queue).unwrap();
    assert_eq!(second.lighting.tracked_current_capacity_bytes, 8400);
    assert_eq!(second.lighting.tracked_live_capacity_bytes, 4288 + 8400);
    assert_eq!(second.lighting.tracked_retained_capacity_bytes, 4288);

    scene.lights = fixture(129).0.lights;
    renderer.set_scene(&scene);
    let before = cache(&renderer);
    let instances = renderer.scene.mesh.instances.clone();
    let dirty = (
        renderer.scene_dirty,
        renderer.lighting_dirty,
        renderer.assets_dirty,
    );
    assert!(matches!(
        encode(&mut renderer, &device, &queue),
        Err(CanvasRenderError::GpuResourceBudgetExceeded {
            requested_bytes: 16624,
            reserved_bytes: 12688,
            max_bytes: LIMIT,
            ..
        })
    ));
    assert_eq!(cache(&renderer), before);
    assert_eq!(renderer.scene.mesh.instances, instances);
    assert_eq!(
        (
            renderer.scene_dirty,
            renderer.lighting_dirty,
            renderer.assets_dirty
        ),
        dirty
    );

    let (first_command, first_image) = first.finish();
    let (second_command, second_image) = second.finish();
    queue.submit([first_command, second_command]);
    wait(&device);
    for (label, readback, snapshot) in [
        ("budget-delayed-33", first_image, first_scene),
        ("budget-delayed-65", second_image, second_scene),
    ] {
        let actual = readback.capture(&device, &queue);
        let mut reference = support_renderer(&device, &snapshot, &assets);
        let expected = encode(&mut reference, &device, &queue)
            .unwrap()
            .submit(&device, &queue);
        compare(label, &actual, &expected);
    }

    let retried = encode(&mut renderer, &device, &queue).unwrap();
    assert_eq!(retried.lighting.tracked_budget_bytes, LIMIT);
    assert!(retried.lighting.tracked_live_capacity_bytes <= LIMIT);
    assert_eq!(retried.lighting.source_local_lights, 129);
    let actual = retried.submit(&device, &queue);
    let mut reference = support_renderer(&device, &scene, &assets);
    let expected = encode(&mut reference, &device, &queue)
        .unwrap()
        .submit(&device, &queue);
    compare("budget-growth-retried-129", &actual, &expected);
}

fn support_renderer(
    device: &wgpu::Device,
    scene: &CanvasSceneSnapshot,
    assets: &crate::production::RenderAssetSnapshot,
) -> WgpuCanvasRenderer {
    super::support::renderer(device, scene, assets, 64 * 1024 * 1024)
}

#[test]
#[ignore = "真实GPU：灯计划已准入而对象暂存不足时自动退款，旧灯/对象GPU缓存完整保留"]
fn object_upload_rejection_rolls_back_unconsumed_light_plan_reservation() {
    let (device, queue) = device(false);
    let (mut scene, assets) = fixture(33);
    let mut config = super::super::local_lighting_support::config();
    config.upload_staging_budget_bytes = 128 * 1024;
    // 丢弃旧pending后进入权威恢复；新65灯计划还需同域64B初始化种子。
    // 正常计划仍是8400B，本用例的对象暂存拒绝条件不由灯额度替代。
    config.local_lighting_budget_bytes = 4288 + 64 + 8400;
    let mut renderer = WgpuCanvasRenderer::with_config(&device, FORMAT, 1, config);
    renderer.set_display_style(CanvasDisplayStyle::Shaded);
    renderer.set_assets(&assets);
    renderer.set_scene(&scene);
    encode(&mut renderer, &device, &queue)
        .unwrap()
        .submit(&device, &queue);
    let pending = encode(&mut renderer, &device, &queue).unwrap();
    let object = scene.objects[0].clone();
    let prior_objects = scene.objects.clone();
    for index in 1..1001 {
        let mut added = object.clone();
        added.id = format!("staging-budget-object-{index}");
        scene.objects.push(added);
    }
    scene.lights = fixture(65).0.lights;
    renderer.set_scene(&scene);
    let before = cache(&renderer);
    let gpu_buffers = object_buffers(&renderer);
    let instances = renderer.scene.mesh.instances.clone();
    // 先证明同一输入的灯计划能准入且持有8400B；未提交计划Drop完整退回。
    let request = RenderCanvasRequest {
        auxiliary_outputs: Default::default(),
        view_camera: None,
        id: "resource-budget-contract".into(),
        rect: PhysicalCanvasRect::new(0, 0, 64, 64),
        profile: RenderCanvasProfile::Scene3D,
        clear_color: [0.0, 0.0, 0.0, 1.0],
    };
    let planned = renderer
        .scene
        .plan_light_frame(
            &device,
            &scene,
            &crate::canvas_wgpu::scene::gpu_tests::view_plan::resolve(
                &renderer,
                &[request],
                [64, 64],
            ),
            true,
        )
        .unwrap();
    assert_eq!(
        renderer.scene.local_lighting.budget.used_bytes(),
        4288 + 8400
    );
    drop(planned);
    assert_eq!(cache(&renderer), before);
    assert!(matches!(
        encode(&mut renderer, &device, &queue),
        Err(CanvasRenderError::UploadBudgetExceeded {
            max_bytes: 131072,
            ..
        })
    ));
    assert_eq!(
        cache(&renderer),
        before,
        "真实对象prepare拒绝也要退款灯计划"
    );
    assert_eq!(object_buffers(&renderer), gpu_buffers);
    assert_eq!(renderer.scene.mesh.instances, instances);

    drop(pending);
    scene.objects = prior_objects;
    renderer.set_scene(&scene);
    let retried = encode(&mut renderer, &device, &queue).unwrap();
    assert_eq!(retried.lighting.source_local_lights, 65);
    assert!(retried.lighting.tracked_live_capacity_bytes <= config.local_lighting_budget_bytes);
    let actual = retried.submit(&device, &queue);
    let mut reference = support_renderer(&device, &scene, &assets);
    let expected = encode(&mut reference, &device, &queue)
        .unwrap()
        .submit(&device, &queue);
    compare("budget-object-staging-retried-65", &actual, &expected);
}

fn object_buffers(renderer: &WgpuCanvasRenderer) -> Vec<wgpu::Buffer> {
    let scene = &renderer.scene;
    let mut buffers: Vec<_> = scene
        .geometry_pages
        .test_pages()
        .into_iter()
        .flatten()
        .map(|(buffer, _lease)| buffer)
        .collect();
    if let Some(storage) = scene.instance_buffers.storage_buffers() {
        buffers.extend(storage.into_iter().cloned());
    }
    if let Some(attributes) = scene.instance_buffers.attribute_buffer() {
        buffers.push(attributes.clone());
    }
    if let Some(material) = scene.instance_buffers.material_buffer() {
        buffers.push(material.clone());
    }
    buffers
}
