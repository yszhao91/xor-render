//! 实际Auto迁移保同source域；候选未完成/取消/硬额度阻塞都不得冒充新tail。
use super::*;
use crate::production::MaterialTextureStreamingSettings;
const SOURCE:&str="def material():\n    c = texture_lod(\"base_color\", 0.0)\n    item = texture_load_checked(\"base_color\", ivec2(0), 0)\n    s = texture_size(\"base_color\")\n    count = texture_levels(\"base_color\")\n    bonus = 0.125 if item.valid else 0.0\n    source_ready = s.x == u32(8) and s.y == u32(4) and count == u32(4)\n    color = c.rgb + vec3(bonus)\n    if not source_ready:\n        color = vec3(float(s.x) / 16.0 + 0.125, float(s.y) / 16.0 + 0.125, float(count) / 8.0 + 0.125)\n    r = 0.25 if source_ready else 0.75\n    return surface(emissive=color, roughness=r)\n";
fn renderer(
    context: &Arc<xor_gpu::GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
) -> WgpuCanvasRenderer {
    let config = ProductionRendererConfig {
        material_texture_residency: MaterialTextureResidencyPolicy::Auto,
        material_texture_streaming: MaterialTextureStreamingSettings {
            soft_budget_bytes: 2048,
            max_upload_bytes_per_frame: 512,
            texels_per_pixel: 0.5,
            downshift_delay_frames: 2,
        },
        resident_texture_budget_bytes: 4096,
        scene_msaa: SceneMsaaMode::Disabled,
        gpu_visibility: false,
        gpu_mesh_lod: false,
        gpu_multi_draw: false,
        gpu_environment_ibl: false,
        gpu_local_lights: false,
        default_directional_light_when_empty: false,
        shadow_quality: ShadowQuality::Disabled,
        bloom: crate::production::BloomConfig {
            enabled: false,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut renderer = WgpuCanvasRenderer::try_with_context(context, FORMAT, 1, config).unwrap();
    renderer.set_display_style(CanvasDisplayStyle::Shaded);
    renderer.set_gizmo_mode(CanvasGizmoMode::Hidden);
    renderer.set_assets(assets);
    renderer.set_scene(scene);
    renderer
}
fn reference(
    context: &Arc<xor_gpu::GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    first: u32,
    label: &str,
) -> capture::Capture {
    let mut scene = scene.clone();
    let mut color = fixture::COLORS[first as usize][..3]
        .iter()
        .map(|x| f32::from(*x) / 255.0)
        .collect::<Vec<_>>();
    if first == 0 {
        for component in &mut color {
            *component += 0.125;
        }
    }
    fixture::oracle(&mut scene.objects[0], color.try_into().unwrap(), 0.25);
    super::super::fixture::reference(context, &scene, assets, SceneMsaaMode::Disabled, label)
}
fn converge(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<xor_gpu::GpuContext>,
    scene: &CanvasSceneSnapshot,
    fine: bool,
    label: &str,
) -> capture::Capture {
    let mut steps = Vec::new();
    for step in 0..64 {
        let image =
            super::super::fixture::draw(renderer, context, scene, &format!("{label}-step{step}"));
        let first = fixture::optional_first(renderer, "mip-source-0");
        let fallback = first.is_none().then(|| {
            let (texture, _) = renderer
                .scene
                .materials
                .as_ref()
                .unwrap()
                .test_asset_texture_with_resource("mip-source-0");
            [texture.width(), texture.height(), texture.mip_level_count()]
        });
        let stats = renderer.scene.texture_streaming_stats();
        steps.push(serde_json::json!({"step":step,"first":first,"fallback_dimensions":fallback,"streaming":stats}));
        let ready = first == Some(if fine { 0 } else { 1 });
        if ready
            && stats.pending_candidates == 0
            && stats.queued_sources == 0
            && stats.ready_candidates == 0
        {
            fact(&format!("{label}-steps"), serde_json::json!(steps));
            return image;
        }
    }
    fact(&format!("{label}-steps"), serde_json::json!(steps));
    panic!("64实际帧内未收敛到期望Auto tail")
}
#[test]
#[ignore = "真实GPU：source mip在Auto晋升/取消/旧帧/真实硬预算阻塞恢复及最终退款仍正确"]
fn typed_python_gpu_explicit_mips_survive_auto_promotion_cancel_and_budget_recovery() {
    // 独立固定夹具：最小UV密度2 texel/local；固定正交64×32、vertical=2.8的投影上界。
    let pixels_per_local = 2.0f64 * (32.0 / 2.8);
    let demand = |scale: f64, ratio: f64| {
        (2.0 / (scale * pixels_per_local * ratio))
            .log2()
            .floor()
            .max(0.0) as u32
    };
    assert_eq!(
        (demand(0.06, 1.0), demand(0.06, 0.5), demand(0.65, 0.5)),
        (0, 1, 0)
    );
    fact(
        "typed-python-explicit-mips-auto-demand",
        serde_json::json!({
            "local_texel_density":2.0,"projection_pixels_per_local_bound":pixels_per_local,
            "small_scale":0.06,"large_scale":0.65,"ratio_before":1.0,"public_ratio":0.5,
            "predicted_mips":[0,1,0],"original_measured_small_bbox":[31,15,32,16],"original_small_pixels":4
        }),
    );
    let context = base::context(false);
    let (mut actual, mut assets) = fixture::input();
    actual.objects[0].scale = [0.06; 3];
    let mut texture = fixture::texture(0);
    for (level, mip) in texture.mips.iter_mut().enumerate() {
        mip.rgba8 = (0..mip.width * mip.height)
            .flat_map(|_| fixture::COLORS[level])
            .collect::<Vec<_>>()
            .into();
    }
    assets.textures.push(texture);
    fixture::add_material(&mut assets, "mip-auto-material", 0, SOURCE);
    support::bind(&mut actual.objects[0], "mip-auto-material");
    let mut renderer = renderer(&context, &actual, &assets);
    let coarse = converge(
        &mut renderer,
        &context,
        &actual,
        false,
        "typed-python-explicit-mips-auto-coarse",
    );
    let first = fixture::first(&renderer, "mip-source-0");
    assert_eq!(
        first, 1,
        "公开ratio=.5与固定2×2像素必须得到可证明的first1，不把中间tail当收敛"
    );
    let expected = reference(
        &context,
        &actual,
        &assets,
        first,
        "typed-python-explicit-mips-auto-coarse-builtin",
    );
    capture::equal_surface(&coarse, &expected);
    support::visible(&coarse, 1);
    let visible_pixels = coarse.raw[2]
        .as_chunks::<4>()
        .0
        .iter()
        .enumerate()
        .filter_map(|(index, id)| (u32::from_le_bytes(*id) != 0).then_some(index))
        .collect::<Vec<_>>();
    assert_eq!(
        visible_pixels,
        vec![15 * 64 + 31, 15 * 64 + 32, 16 * 64 + 31, 16 * 64 + 32],
        "当前真实GPU仍须2×2可见，不能靠subpixel丢物体得到低mip"
    );
    fact(
        "typed-python-explicit-mips-auto-coarse-pixels",
        serde_json::json!({"pixel_indices":visible_pixels,"bbox":[31,15,32,16],"count":4,"first":first}),
    );
    let old_owner = renderer
        .scene
        .materials
        .as_ref()
        .unwrap()
        .test_asset_texture_with_resource("mip-source-0");
    let ledger = renderer.scene.resident_texture_budget.clone();
    let old = capture::encode(
        &mut renderer,
        &context,
        &super::super::fixture::requests(&actual),
    )
    .unwrap();
    let reservation = ledger
        .reserve(ledger.limit_bytes() - ledger.used_bytes())
        .unwrap();
    actual.objects[0].scale = [0.65; 3];
    renderer.set_scene(&actual);
    // 同一参与者按claim顺序提交；这里只编码，旧帧不能被较新的阻塞帧抢先提交。
    let blocked = capture::encode(
        &mut renderer,
        &context,
        &super::super::fixture::requests(&actual),
    )
    .unwrap();
    let stats = renderer.scene.texture_streaming_stats();
    fact(
        "typed-python-explicit-mips-auto-budget-attempt",
        serde_json::json!({"stats":stats,"limit":ledger.limit_bytes(),"used":ledger.used_bytes(),"first":fixture::first(&renderer,"mip-source-0")}),
    );
    assert!(
        stats.hard_budget_blocked,
        "Auto必须明确记录真实硬额度阻塞：{stats:?}"
    );
    assert_eq!(fixture::first(&renderer, "mip-source-0"), first);
    let expected = reference(
        &context,
        &actual,
        &assets,
        first,
        "typed-python-explicit-mips-auto-blocked-builtin",
    );
    drop(reservation);
    let canceled = capture::encode(
        &mut renderer,
        &context,
        &super::super::fixture::requests(&actual),
    )
    .unwrap();
    let cancelled_stats = renderer.scene.texture_streaming_stats();
    fact(
        "typed-python-explicit-mips-auto-cancel-attempt",
        serde_json::json!({
            "first":fixture::optional_first(&renderer,"mip-source-0"),"streaming":cancelled_stats
        }),
    );
    assert!(cancelled_stats.new_padded_copy_bytes > 0);
    assert_eq!(fixture::first(&renderer, "mip-source-0"), first);
    drop(canceled);
    capture::equal_surface(
        &capture::submit(old, &context, "typed-python-explicit-mips-auto-old-reader"),
        &coarse,
    );
    capture::equal_surface(
        &capture::submit(
            blocked,
            &context,
            "typed-python-explicit-mips-auto-budget-blocked",
        ),
        &expected,
    );
    let fine = converge(
        &mut renderer,
        &context,
        &actual,
        true,
        "typed-python-explicit-mips-auto-fine",
    );
    let expected = reference(
        &context,
        &actual,
        &assets,
        0,
        "typed-python-explicit-mips-auto-fine-builtin",
    );
    capture::equal_surface(&fine, &expected);
    let owner = renderer
        .scene
        .materials
        .as_ref()
        .unwrap()
        .test_asset_texture_with_resource("mip-source-0");
    assert_ne!(owner.0, old_owner.0);
    assert!(!owner.1.same_allocation(&old_owner.1));
    fact(
        "typed-python-explicit-mips-auto-facts",
        serde_json::json!({"policy":"Auto","initial_first":first,"final_first":0,
        "hard_budget_blocked":stats.hard_budget_blocked,"cancelled_actual_upload":true,"old_reader_exact":true,
        "old_texture_bytes":old_owner.1.bytes(),"new_texture_bytes":owner.1.bytes(),"diagnostics":renderer.diagnostics()}),
    );
    drop(owner);
    drop(old_owner);
    let last = capture::encode(
        &mut renderer,
        &context,
        &super::super::fixture::requests(&actual),
    )
    .unwrap();
    drop(renderer);
    assert!(ledger.used_bytes() > 0);
    let last = capture::submit(
        last,
        &context,
        "typed-python-explicit-mips-auto-renderer-drop",
    );
    capture::equal_surface(&last, &expected);
    assert_eq!(ledger.used_bytes(), 0);
    fact(
        "typed-python-explicit-mips-auto-final-refund",
        serde_json::json!({"resident_texture_bytes":ledger.used_bytes()}),
    );
}
