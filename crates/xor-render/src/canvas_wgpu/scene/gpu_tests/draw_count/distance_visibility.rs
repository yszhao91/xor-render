//! E64必要距离能力：逐view真实主图Flat/HISM/LOD→Count，透明子集、独立caster及稳态。
use super::{fixture as f, observation as o, *};
use crate::canvas::CanvasVisibilityDistance;
use crate::canvas_wgpu::CanvasRenderError;

mod fixture;
mod lifecycle;
mod observation;

#[test]
#[ignore = "真实GPU：距离筛选生产Flat/HISM/LOD与Count、透明图像、每view边界、大AABB/未知工具边界及shadow隔离"]
fn production_distance_visibility_keeps_conservative_bounds_and_independent_views() {
    let context = f::context();
    let (scene, assets) = fixture::input();
    for (name, lod, spatial) in [
        ("flat", false, false),
        ("hism", false, true),
        ("lod", true, false),
    ] {
        let mut actual = fixture::renderer(&context, &scene, &assets, lod, spatial, false);
        let mut fixed = fixture::renderer(&context, &scene, &assets, lod, spatial, true);
        let mut owners = None;
        let mut original_shadow = None;
        let mut original_depth = None;
        let mut totals = Vec::new();
        for (stage, distances) in [
            ("disabled", [None, None]),
            ("enabled", [Some(3.5), Some(6.0)]),
            ("tight", [Some(0.25), Some(0.25)]),
        ] {
            let label = format!("e64-distance-{name}-{stage}");
            let views = fixture::views(&scene, distances);
            let image = f::draw(&mut actual, &context, &views);
            let reference = f::draw(&mut fixed, &context, &views);
            f::equal(&label, &image, &reference);
            let sets = observation::verify(&actual, &context, &scene, &views, &label);
            if lod && stage != "disabled" {
                assert!(
                    actual.scene.lod_active_views[..2]
                        .iter()
                        .all(|value| *value),
                    "混色选择Scene的distance表面必须实际经过LOD producer"
                );
            }
            totals.push(sets.each_ref().map(|set| set.len()));
            let shadow = observation::shadow(&actual, &context, &label);
            let depth = super::super::geometry_paging::shadow_probe::read_family_with_coverage(
                &actual,
                &context,
                0,
                &format!("{label}-shadow-depth"),
                true,
            );
            if stage == "disabled" {
                owners = Some(o::Owners::new(&actual));
                original_shadow = Some(shadow);
                original_depth = Some(depth);
            } else {
                owners.as_ref().unwrap().same(&actual);
                assert_eq!(
                    &shadow,
                    original_shadow.as_ref().unwrap(),
                    "相机距离不得删除独立caster"
                );
                assert_eq!(
                    &depth,
                    original_depth.as_ref().unwrap(),
                    "实际Shadow深度不因主图距离变化"
                );
            }
            f::json(
                &format!("{label}-image-contract"),
                serde_json::json!({
                    "rgba_bytes":image.output.len(),"hdr_bytes":image.hdr.len(),"same_count_fixed":true,
                    "transparent_cpu_subset":actual.scene.mesh.transparent.len(),"all_scene_cpu_distance_pass":false,
                    "cad_policy":"Disabled，保持原工具语义","logical_buffer_cost_added":0,"FPS":null
                }),
            );
        }
        assert!(totals[0][0] > totals[1][0] && totals[1][0] > totals[2][0]);
        assert!(totals[0][1] > totals[1][1] && totals[1][1] > totals[2][1]);
        let enabled = fixture::views(&scene, [Some(3.5), Some(6.0)]);
        lifecycle::verify(
            &mut actual,
            &mut fixed,
            &context,
            &scene,
            owners.as_ref().unwrap(),
            name,
        );
        let mut rejected = enabled.clone();
        rejected[1]
            .view_camera
            .as_mut()
            .unwrap()
            .visibility_distance = CanvasVisibilityDistance::MaxDistance(f32::NAN);
        let before = actual.diagnostics().clone();
        assert!(matches!(
            f::encode(&mut actual, &context, &rejected),
            Err(CanvasRenderError::InvalidCanvasView { .. })
        ));
        assert_eq!(
            actual.diagnostics(),
            &before,
            "非法view必须先于场景事务拒绝"
        );
        if name == "flat" {
            malformed_bounds_safety(&mut actual, &context, &scene);
        }
    }
    unsupported_policy(&context, &scene, &assets);
    transparent_policy(&context, &scene, &assets);
}

/// 故障注入与合法作者生产入口分开；证明真实Flat shader异常载荷保守，不宣称作者接受非法数据。
fn malformed_bounds_safety(
    renderer: &mut WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
) {
    let draw = renderer
        .scene
        .mesh
        .instance_objects
        .iter()
        .position(|id| id.as_deref() == Some("count-object-2"))
        .unwrap();
    let references = f::words(
        context,
        renderer.scene.instance_buffers.storage_buffers().unwrap()[2],
        "e64-distance-fault-references",
    );
    let slot = references[draw * 4] as usize;
    let buffer = renderer
        .scene
        .instance_buffers
        .bounds_buffer()
        .unwrap()
        .clone();
    let source = f::words(context, &buffer, "e64-distance-fault-original-bounds");
    let original: [u32; 8] = source[slot * 8..][..8].try_into().unwrap();
    let views = fixture::views(scene, [Some(0.25), Some(0.25)]);
    for case in 0..3 {
        let mut invalid = original;
        match case {
            0 => invalid[3] = 0,
            1 => invalid[0] = f32::NAN.to_bits(),
            2 => invalid[4] = (-1.0f32).to_bits(),
            _ => unreachable!(),
        }
        context
            .queue()
            .write_buffer(&buffer, slot as u64 * 32, bytemuck::bytes_of(&invalid));
        f::draw(renderer, context, &views);
        let sets = observation::verify(
            renderer,
            context,
            scene,
            &views,
            &format!("e64-distance-flat-fault-{case}"),
        );
        assert!(
            sets[0].contains(&(draw as u32)),
            "未知/NaN/负extent不能产生错误剔除"
        );
    }
    context
        .queue()
        .write_buffer(&buffer, slot as u64 * 32, bytemuck::bytes_of(&original));
    f::json(
        "e64-distance-fault-scope",
        serde_json::json!({
            "cases":["unknown-w0","nan-center","negative-extent"],"producer":"真实Flat cull_scan→Count",
            "injected_after_valid_author_upload":true,"authoring_acceptance":false,
            "hism_unknown_production":"正常3routes真实Gizmo w0独立覆盖，未伪称不一致tree故障注入"
        }),
    );
}

fn transparent_policy(
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
) {
    let mut blend = scene.clone();
    blend.objects.retain(|object| {
        object.material.inline_surface.alpha_mode == crate::production::RenderAlphaMode::Blend
    });
    assert_eq!(blend.objects.len(), 4);
    let mut filtered = blend.clone();
    // 本独立夹具是z=0厚度三角；eye.z=5，明确作者z=0在上限外，z=1.5接触边界。
    filtered.objects.retain(|object| object.position[2] >= 1.5);
    assert_eq!(filtered.objects.len(), 2);
    let mut actual = fixture::renderer(context, &blend, assets, false, false, false);
    let mut reference = fixture::renderer(context, &filtered, assets, false, false, true);
    let mut views = fixture::views(&blend, [None, None]);
    views.truncate(1);
    let all = f::draw(&mut actual, context, &views);
    let reference_image = f::draw(&mut reference, context, &views);
    views[0].view_camera.as_mut().unwrap().visibility_distance =
        CanvasVisibilityDistance::MaxDistance(3.5);
    let culled = f::draw(&mut actual, context, &views);
    f::equal(
        "e64-distance-transparent-independent-subset",
        &culled,
        &reference_image,
    );
    assert_ne!(
        all.hdr, culled.hdr,
        "上限确实移除透明覆盖，不能只改变CPU目录数字"
    );
    f::json(
        "e64-distance-transparent-subset",
        serde_json::json!({
            "actual_source_objects":4,"independent_reference_objects":2,"raw_rgba_equal":true,"raw_hdr_equal":true,
            "scope":"复用必要的透明子集CPU排序，不新增Opaque全场景CPU筛选或生产readback",
            "diagnostics":actual.diagnostics(),"FPS":null
        }),
    );
}

fn unsupported_policy(
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
) {
    let mut config = f::config(false, false);
    config.gpu_visibility = false;
    let mut renderer = f::renderer(context, scene, assets, config, false);
    let views = fixture::views(scene, [Some(3.5), None]);
    assert!(matches!(
        f::encode(&mut renderer, context, &views),
        Err(CanvasRenderError::InvalidCanvasView { .. })
    ));
    assert!(!renderer.diagnostics().scene_mesh_rebuilt);
}
