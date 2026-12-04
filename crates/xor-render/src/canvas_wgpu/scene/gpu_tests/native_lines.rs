//! 原默认CAD/Game中2V1E0F的真实Main/ID/depth，不借debug draw或CPU填色。
use super::*;
use crate::{
    canvas::{CanvasAuxiliaryOutputs, RenderViewCamera},
    production::{RenderAssetSnapshot, SceneMsaaMode},
};
mod contrast;
mod delta;
mod fixture;
mod mixed;
mod picking;

#[test]
#[ignore = "真实GPU：原生线默认CAD/Game、颜色/ID/ReverseZ、1/4×与Storage/Attributes"]
fn authored_line_native_shaded_default_profiles_match_color_id_depth_and_shared_instances() {
    for attributes in [false, true] {
        let context = shared_surface::fixture::context(attributes);
        for samples in [SceneMsaaMode::Disabled, SceneMsaaMode::Msaa4x] {
            let (scene, assets) = fixture::scene();
            let mut renderer = fixture::renderer(&context, samples, &scene, &assets);
            let requests = fixture::requests(&scene);
            let (rgba, copies, hits) = shared_surface::submit(
                shared_surface::encode(&mut renderer, &context, shared_surface::EXTENT, &requests)
                    .unwrap(),
                &context,
                &format!("native-line-a{attributes}-s{}", samples.sample_count()),
            );
            assert_eq!(renderer.scene.mesh.triangle_count(), 0);
            assert_eq!(
                (
                    renderer.scene.mesh.vertices.len(),
                    renderer.scene.mesh.indices.len(),
                    renderer.scene.mesh.instances.len()
                ),
                (2, 2, 2)
            );
            assert_eq!(
                renderer.scene.mesh.shadow_casters, 0,
                "默认cast_shadows不能让无面线变成表面caster"
            );
            assert_eq!(hits.len(), 4);
            assert!(
                hits.iter()
                    .all(|h| h.object_id.as_deref() == Some("near-source")),
                "远线故意最后提交，仍应由真实ReverseZ保前线"
            );
            for (metadata, depth, normal, ids) in copies {
                assert_eq!(metadata.source_sample_count, samples.sample_count());
                assert!(normal.is_empty());
                for dx in [12, 36] {
                    let pixel = 24 * 96 + metadata.rect.x + dx;
                    assert_ne!(ids[pixel as usize], 0);
                    assert!((depth[pixel as usize] - (10.0 - 3.0) / 9.9).abs() < 2e-6);
                    let color = &rgba[pixel as usize * 4..pixel as usize * 4 + 4];
                    if metadata.rect.x == 0 {
                        assert!(
                            u16::from(color[0]) > u16::from(color[1]) + 20,
                            "Game前红线必须保材质色: {color:?}"
                        );
                    } else {
                        contrast::assert_cad_idle_color(color);
                    }
                }
            }
        }
    }
}

#[test]
#[ignore = "真实GPU：原生线与前景表面相互遮挡，辅助ID不能改变原主图"]
fn authored_line_native_surface_occlusion_and_auxiliary_toggle_keep_original_image() {
    let context = shared_surface::fixture::context(false);
    let (mut scene, mut assets) = fixture::scene();
    fixture::add_occluder(&mut scene, &mut assets);
    let mut renderer = fixture::renderer(&context, SceneMsaaMode::Msaa4x, &scene, &assets);
    let requests = fixture::requests(&scene);
    let baseline_requests = requests
        .iter()
        .cloned()
        .map(|mut r| {
            r.auxiliary_outputs = CanvasAuxiliaryOutputs::NONE;
            r
        })
        .collect::<Vec<_>>();
    let baseline = shared_surface::submit(
        shared_surface::encode(
            &mut renderer,
            &context,
            shared_surface::EXTENT,
            &baseline_requests,
        )
        .unwrap(),
        &context,
        "native-line-occlusion-no-aov",
    );
    let (rgba, copies, hits) = shared_surface::submit(
        shared_surface::encode(&mut renderer, &context, shared_surface::EXTENT, &requests).unwrap(),
        &context,
        "native-line-occlusion-aov",
    );
    assert_eq!(rgba, baseline.0, "原ID/depth producer不能改变主颜色");
    for hit in hits {
        let local_x = hit.pixel[0] - hit.metadata.rect.x;
        assert_eq!(
            hit.object_id.as_deref(),
            Some(if local_x < 24 {
                "near-source"
            } else {
                "front-surface"
            })
        );
    }
    for (metadata, depth, _, _) in copies {
        for (dx, z) in [(12, 0.0), (36, 1.0)] {
            let pixel = (24 * 96 + metadata.rect.x + dx) as usize;
            assert!((depth[pixel] - (10.0 - (3.0 - z)) / 9.9).abs() < 2e-6);
            let color = &rgba[pixel * 4..pixel * 4 + 4];
            if dx < 24 {
                if metadata.rect.x == 0 {
                    assert!(color[0] > color[2]);
                } else {
                    contrast::assert_cad_idle_color(color);
                }
            } else {
                assert!(color[2] > color[0]);
            }
        }
    }
}

#[test]
#[ignore = "真实GPU：无native零新增管线，未实现normal组合拒绝且不发布native程序"]
fn authored_line_native_programs_are_lazy_and_unsupported_outputs_are_atomic() {
    let context = shared_surface::fixture::context(false);
    let (scene, assets) = fixture::scene();
    let mut renderer = fixture::renderer(&context, SceneMsaaMode::Disabled, &scene, &assets);
    assert!(renderer.scene.pipelines.authored_lines.is_none());
    let surface_only = CanvasSceneSnapshot {
        camera: scene.camera,
        objects: vec![CanvasSceneObject::new(
            "ordinary-surface",
            CanvasSceneShape::Cube,
        )],
        ..Default::default()
    };
    renderer.set_scene(&surface_only);
    let plain = fixture::requests(&surface_only);
    let _ = shared_surface::submit(
        shared_surface::encode(&mut renderer, &context, shared_surface::EXTENT, &plain).unwrap(),
        &context,
        "native-unused-asset-ordinary-surface",
    );
    assert!(
        renderer.scene.pipelines.authored_lines.is_none(),
        "未使用native的资产不能触发native PSO"
    );
    assert!(!renderer.scene.mesh.has_authored_lines);
    renderer.set_scene(&scene);
    let mut requests = fixture::requests(&scene);
    for r in &mut requests {
        r.auxiliary_outputs.normal_roughness = true;
    }
    assert!(matches!(
        shared_surface::encode(&mut renderer, &context, shared_surface::EXTENT, &requests),
        Err(crate::canvas_wgpu::CanvasRenderError::UnsupportedNativePrimitive { .. })
    ));
    assert!(
        renderer.scene.pipelines.authored_lines.is_none(),
        "未获准帧不能发布native程序"
    );
    assert_eq!(
        renderer.scene.mesh.instance_objects,
        [Some("ordinary-surface".to_owned())],
        "未获准原生组合必须保最后安装源，不能让共同帧空白或丢槽"
    );
    requests = fixture::requests(&scene);
    let _ = shared_surface::submit(
        shared_surface::encode(&mut renderer, &context, shared_surface::EXTENT, &requests).unwrap(),
        &context,
        "native-line-after-rejected-normal",
    );
    assert!(renderer.scene.pipelines.authored_lines.is_some());
    let installed = renderer.scene.mesh.instance_objects.clone();
    let mut bad = scene.clone();
    bad.objects[0].material.inline_surface.alpha_mode = crate::production::RenderAlphaMode::Blend;
    renderer.set_scene(&bad);
    assert!(matches!(
        shared_surface::encode(&mut renderer, &context, shared_surface::EXTENT, &requests),
        Err(crate::canvas_wgpu::CanvasRenderError::UnsupportedNativePrimitive { .. })
    ));
    assert_eq!(
        renderer.scene.mesh.instance_objects, installed,
        "不支持Blend必须在原admit失败，保最后安装的线实例/租约"
    );
}
