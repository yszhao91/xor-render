//! 一个ImportedMesh同时含Surface和Native槽；像素/真实ID/ReverseZ与删槽空白负控。
use super::*;

fn assert_frame(
    frame: &shared_surface::CapturedFrame,
    samples: u32,
    surface_present: bool,
    line_present: bool,
) {
    assert_eq!(frame.1.len(), 2, "原Game/CAD两个同帧视图");
    assert_eq!(frame.2.len(), 4, "原真实对象ID查询，每视图两个采样");
    for hit in &frame.2 {
        let local_x = hit.pixel[0] - hit.metadata.rect.x;
        let occupied = if local_x < 24 {
            line_present
        } else {
            surface_present || line_present
        };
        assert_eq!(hit.object_id.as_deref(), occupied.then_some("mixed-source"));
    }
    for (metadata, depth, normal, ids) in &frame.1 {
        assert_eq!(metadata.source_sample_count, samples);
        assert!(normal.is_empty());
        let pixel = |x, y| {
            ((metadata.rect.y + y) * shared_surface::EXTENT[0] + metadata.rect.x + x) as usize
        };
        for (x, y) in [(1, 1), (12, 12)] {
            let blank = pixel(x, y);
            assert_eq!(ids[blank], 0, "含Cube占位内部的离线空白，不得造身份");
            assert_eq!(depth[blank], 0.0, "空白仍是ReverseZ远端clear0");
        }
        let mut source_token = None;
        for x in [12, 36] {
            let index = pixel(x, 24);
            let front_surface = x > 24 && surface_present;
            let occupied = front_surface || line_present;
            if !occupied {
                assert_eq!(ids[index], 0, "删Native槽后的左半必须真实空白");
                assert_eq!(depth[index], 0.0);
                continue;
            }
            assert_ne!(ids[index], 0);
            if let Some(token) = source_token {
                assert_eq!(ids[index], token, "两个逻辑图元槽必须仍是同一个作者实体");
            }
            source_token = Some(ids[index]);
            let z = if front_surface { 1.0 } else { 0.0 };
            let expected_depth = (10.0 - (3.0 - z)) / 9.9;
            assert!((depth[index] - expected_depth).abs() < 2e-6);
            let rgba = &frame.0[index * 4..index * 4 + 4];
            if front_surface {
                assert!(
                    u16::from(rgba[2]) > u16::from(rgba[0]) + 20,
                    "右半同资产前景蓝面应遮挡后方红线: {rgba:?}"
                );
            } else if metadata.rect.x == 0 {
                assert!(
                    u16::from(rgba[0]) > u16::from(rgba[2]) + 20,
                    "Game余线必须保红材质色: {rgba:?}"
                );
            } else {
                contrast::assert_cad_idle_color(rgba);
            }
        }
    }
}

#[test]
#[ignore = "真实GPU：一个asset混合Surface/Native槽；原Game/CAD、Storage/Attributes、MSAA1/4与删槽负控"]
fn authored_line_native_mixed_asset_color_identity_depth_and_empty_negative_controls() {
    for attributes in [false, true] {
        let context = shared_surface::fixture::context(attributes);
        for samples in [SceneMsaaMode::Disabled, SceneMsaaMode::Msaa4x] {
            let (mut scene, assets) =
                crate::canvas_wgpu::scene::mesh::test_native_mixed_scene_assets();
            scene.camera = shared_surface::fixture::scene_assets().0.camera;
            assert_eq!((scene.objects.len(), assets.meshes.len()), (1, 1));
            assert_eq!(assets.meshes[0].submeshes.len(), 2);
            let mut renderer = fixture::renderer(&context, samples, &scene, &assets);
            let requests = fixture::requests(&scene);
            let label = format!("native-mixed-a{attributes}-s{}", samples.sample_count());
            let capture = |renderer: &mut WgpuCanvasRenderer, suffix: &str| {
                shared_surface::submit(
                    shared_surface::encode(renderer, &context, shared_surface::EXTENT, &requests)
                        .unwrap(),
                    &context,
                    &format!("{label}-{suffix}"),
                )
            };
            let mixed = capture(&mut renderer, "both");
            assert_native_slot_is_nonzero(&renderer.scene.mesh);
            assert_frame(&mixed, samples.sample_count(), true, true);
            assert_eq!(renderer.scene.mesh.triangle_count(), 2);
            assert_eq!(renderer.scene.mesh.instances.len(), 2);
            assert!(
                renderer.scene.mesh.has_authored_lines && renderer.scene.mesh.has_opaque_surfaces
            );
            assert!(renderer
                .scene
                .mesh
                .instance_objects
                .iter()
                .all(|id| id.as_deref() == Some("mixed-source")));

            // 同一个asset/key/revision后继只去散边槽；保原Surface、对象、命名材质和真实帧管线。
            let mut surface_only = assets.clone();
            let mesh = &mut surface_only.meshes[0];
            mesh.revision += 1;
            mesh.submeshes.retain(|s| s.primitive.is_surface());
            assert_eq!(mesh.validate(), Ok(()));
            renderer.set_assets(&surface_only);
            let surface = capture(&mut renderer, "surface-only");
            assert_frame(&surface, samples.sample_count(), true, false);
            assert!(!renderer.scene.mesh.has_authored_lines);
            assert_ne!(mixed.0, surface.0, "有线与无线主图不能是假同一帧");

            // 再取原混合asset，仅删Surface；三角bank清空，native起点按原连续规则归零。
            let mut line_only = assets.clone();
            let mesh = &mut line_only.meshes[0];
            mesh.revision += 2;
            mesh.submeshes.retain(|s| s.primitive.is_authored_line());
            mesh.submeshes[0].index_start = 0;
            mesh.indices = Vec::<u32>::new().into();
            assert_eq!(mesh.validate(), Ok(()));
            renderer.set_assets(&line_only);
            let line = capture(&mut renderer, "line-only");
            assert_frame(&line, samples.sample_count(), false, true);
            assert_eq!(renderer.scene.mesh.triangle_count(), 0);
            assert!(
                renderer.scene.mesh.has_authored_lines && !renderer.scene.mesh.has_opaque_surfaces
            );
            assert_ne!(mixed.0, line.0, "移除前景面应暴露同资产右半原生红线");

            // 原Surface也必须验证非零first_instance；镜像对象占左半前景、旧对象占右半。
            let mirrored = mirrored_scene(&scene);
            renderer.set_assets(&assets);
            renderer.set_scene(&mirrored);
            let surface_pair = capture(&mut renderer, "mirrored-surface-pair");
            assert_surface_slot_is_nonzero(&renderer.scene.mesh);
            assert_surface_pair_frame(&surface_pair, samples.sample_count());
        }
    }
}

/// Surface先占真实实例0，Native必须沿同实体的非零实例1读取；不能换成全0夹具。
fn assert_native_slot_is_nonzero(mesh: &crate::canvas_wgpu::scene::mesh::SceneMesh) {
    assert_eq!(mesh.instance_objects.len(), 2);
    assert!(mesh
        .instance_objects
        .iter()
        .all(|id| id.as_deref() == Some("mixed-source")));
    let draws = mesh.authored_line_draws().collect::<Vec<_>>();
    assert_eq!(draws.len(), 1);
    let (_, geometry, instances) = &draws[0];
    assert_eq!(
        instances.clone(),
        1..2,
        "原native AOV必须覆盖非零first_instance"
    );
    assert!(geometry.triangles.is_empty());
    assert_eq!(geometry.edges.end - geometry.edges.start, 2);
}

#[test]
fn native_mixed_fixture_places_surface_then_line_in_nonzero_instance_slot_on_both_layouts() {
    use crate::canvas_wgpu::scene::mesh::{build_scene, PrimitiveMeshes};
    use crate::production::CompiledMaterialLibrary;
    use std::collections::HashMap;
    let (scene, assets) = crate::canvas_wgpu::scene::mesh::test_native_mixed_scene_assets();
    let materials = CompiledMaterialLibrary::compile(&assets);
    assert!(materials.issues().is_empty());
    let meshes = assets
        .meshes
        .iter()
        .map(|asset| (asset.key.clone(), asset.clone()))
        .collect::<HashMap<_, _>>();
    for storage in [false, true] {
        let mesh = build_scene(
            &scene,
            crate::canvas_scene::CanvasGizmoMode::Hidden,
            &PrimitiveMeshes::new(),
            &meshes,
            &materials,
            storage,
        );
        assert_native_slot_is_nonzero(&mesh);
        assert_eq!(mesh.triangle_count(), 2, "原右半两三角，Native不能变成假面");
        let mirrored = mirrored_scene(&scene);
        let mesh = build_scene(
            &mirrored,
            crate::canvas_scene::CanvasGizmoMode::Hidden,
            &PrimitiveMeshes::new(),
            &meshes,
            &materials,
            storage,
        );
        assert_surface_slot_is_nonzero(&mesh);
        assert_eq!(mesh.triangle_count(), 4);
    }
}

fn mirrored_scene(scene: &CanvasSceneSnapshot) -> CanvasSceneSnapshot {
    let mut mirrored = scene.clone();
    let mut object = scene.objects[0].clone();
    object.id = "mixed-mirrored".into();
    object.scale = [-1., 1., 1.];
    mirrored.objects.push(object);
    mirrored
}

fn assert_surface_slot_is_nonzero(mesh: &crate::canvas_wgpu::scene::mesh::SceneMesh) {
    let batch = mesh
        .batches
        .iter()
        .find(|batch| {
            batch.primitive.is_surface()
                && batch.instances.clone().any(|at| {
                    mesh.instance_objects[at as usize].as_deref() == Some("mixed-mirrored")
                })
        })
        .expect("必须有独立镜像Surface批次");
    assert!(batch.mirrored);
    assert!(
        batch.instances.start > 0,
        "必须真实覆盖非零Surface first_instance"
    );
    assert_eq!(batch.instances.end - batch.instances.start, 1);
}

fn assert_surface_pair_frame(frame: &shared_surface::CapturedFrame, samples: u32) {
    assert_eq!((frame.1.len(), frame.2.len()), (2, 4));
    for hit in &frame.2 {
        let local_x = hit.pixel[0] - hit.metadata.rect.x;
        assert_eq!(
            hit.object_id.as_deref(),
            Some(if local_x < 24 {
                "mixed-mirrored"
            } else {
                "mixed-source"
            })
        );
    }
    for (metadata, depth, normal, ids) in &frame.1 {
        assert_eq!(metadata.source_sample_count, samples);
        assert!(normal.is_empty());
        let pixel =
            |x| ((metadata.rect.y + 24) * shared_surface::EXTENT[0] + metadata.rect.x + x) as usize;
        assert_ne!(ids[pixel(12)], 0);
        assert_ne!(ids[pixel(36)], 0);
        assert_ne!(ids[pixel(12)], ids[pixel(36)], "两个Surface作者不能串ID");
        for x in [12, 36] {
            let at = pixel(x);
            let expected_depth = (10.0 - (3.0 - 1.0)) / 9.9;
            assert!((depth[at] - expected_depth).abs() < 2e-6);
            let rgba = &frame.0[at * 4..at * 4 + 4];
            assert!(
                u16::from(rgba[2]) > u16::from(rgba[0]) + 20,
                "两侧前景蓝面必须保持真实颜色: {rgba:?}"
            );
        }
    }
}
