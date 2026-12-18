//! 材质变化只在同版本引用内计划；未获准数据与派生图/Lightmap行不得被静默覆盖。
use super::super::{
    materials::MaterialParameters,
    mesh::{PrimitiveMeshes, SceneMesh, build_scene},
};
use super::*;
use crate::production::CompiledMaterialLibrary;

#[test]
fn thin_diffuse_batching_preserves_each_opt_in_and_inline_edits() {
    for storage in [false, true] {
        let mut scene = CanvasSceneSnapshot::default();
        for enabled in [false, true] {
            let mut object =
                CanvasSceneObject::new(format!("sheet-{enabled}"), CanvasSceneShape::Cube);
            object.material.inline_surface.double_sided = true;
            object.material.inline_textures.base_color = Some("pigment".into());
            object.material.thin_diffuse_from_alpha = enabled;
            scene.objects.push(object);
        }
        let mesh = build_scene(
            &scene,
            CanvasGizmoMode::Hidden,
            &PrimitiveMeshes::new(),
            &HashMap::new(),
            &CompiledMaterialLibrary::default(),
            storage,
        );
        assert_eq!(mesh.batches.len(), if storage { 1 } else { 2 });
        let mut switches = mesh
            .instance_materials
            .iter()
            .map(|slot| {
                let row = mesh.material_parameters[*slot as usize];
                row.validate().unwrap();
                assert_eq!(row.flags[3], -1.);
                assert_eq!(row.coverage[0], 0);
                row.coverage[3]
            })
            .collect::<Vec<_>>();
        switches.sort_unstable();
        assert_eq!(switches, [0, 1]);
        let mut cache = PersistentInstances::default();
        cache.capture(&scene, &mesh, CanvasGizmoMode::Hidden);
        scene.objects[1].material.thin_diffuse_from_alpha = false;
        assert!(
            cache
                .plan_delta_with_mesh(&scene, &[1], CanvasGizmoMode::Hidden, storage, &mesh)
                .is_none()
        );
        if storage {
            scene.objects[1].material.thin_diffuse_from_alpha = true;
            scene.objects[1].material.inline_surface.roughness = 0.37;
            let plan = cache
                .plan_delta_with_mesh(&scene, &[1], CanvasGizmoMode::Hidden, true, &mesh)
                .unwrap();
            assert_eq!(plan.materials.len(), 1);
            assert_eq!(plan.materials[0].1.coverage[3], 1);
        }
    }
}

#[test]
fn thin_diffuse_rejects_non_opaque_single_sided_and_missing_sources() {
    use crate::production::RenderAlphaMode;
    let mut binding = crate::canvas_scene::CanvasMaterialBinding {
        thin_diffuse_from_alpha: true,
        ..Default::default()
    };
    binding.inline_surface.double_sided = true;
    assert_eq!(MaterialParameters::from_binding(&binding).coverage[3], 0);
    binding.inline_textures.base_color = Some("pigment".into());
    for (alpha, double_sided, unlit) in [
        (RenderAlphaMode::Opaque, false, false),
        (RenderAlphaMode::Mask, true, false),
        (RenderAlphaMode::Blend, true, false),
        (RenderAlphaMode::Opaque, true, true),
    ] {
        binding.inline_surface.alpha_mode = alpha;
        binding.inline_surface.double_sided = double_sided;
        binding.inline_surface.unlit = unlit;
        let mut row = MaterialParameters::from_binding(&binding);
        assert_eq!(row.coverage[3], 0);
        row.coverage[3] = 1;
        assert!(row.validate().is_err());
    }
}

fn capture() -> (CanvasSceneSnapshot, PersistentInstances, SceneMesh) {
    let scene = CanvasSceneSnapshot {
        objects: (0..2)
            .map(|index| {
                let mut object =
                    CanvasSceneObject::new(format!("material-{index}"), CanvasSceneShape::Cube);
                object.material.inline_surface.base_color[0] = 0.2 + index as f32 * 0.3;
                object
            })
            .collect(),
        ..Default::default()
    };
    let mut mesh = build_scene(
        &scene,
        CanvasGizmoMode::Hidden,
        &PrimitiveMeshes::new(),
        &HashMap::new(),
        &CompiledMaterialLibrary::default(),
        true,
    );
    for (draw, slot) in mesh.instance_materials.iter().enumerate() {
        let parameters = &mut mesh.material_parameters[*slot as usize];
        // ABI10只保0/1 presence；两个draw仍使用不同合法值验证来源保留。
        parameters.optics[2] = f32::from(draw.is_multiple_of(2));
        parameters.optics[3] = 1.0;
        parameters.lightmap_atlas = [0.5, 0.25, draw as f32 * 0.125, 0.0625];
    }
    let mut cache = PersistentInstances::default();
    cache.capture(&scene, &mesh, CanvasGizmoMode::Hidden);
    (scene, cache, mesh)
}

#[test]
fn numeric_material_plan_preserves_derived_fields_per_draw_and_drops_without_mutation() {
    let (mut scene, mut cache, mesh) = capture();
    let previous = mesh.material_parameters.clone();
    let pointer = cache.records.as_ptr();
    let capacity = cache.capacity_bytes();
    for (index, object) in scene.objects.iter_mut().enumerate() {
        object.material.inline_surface.roughness = 0.15 + index as f32 * 0.2;
        object.material.inline_surface.emissive_strength = 0.4 + index as f32 * 0.1;
    }
    let plan = || {
        cache
            .plan_delta_with_mesh(&scene, &[0, 1], CanvasGizmoMode::Hidden, true, &mesh)
            .unwrap()
    };
    let abandoned = plan();
    assert_eq!(abandoned.materials.len(), 2);
    assert!(abandoned.writes.is_empty(), "纯材质变化不重算或重传TRS");
    for (draw, actual) in &abandoned.materials {
        let object = &scene.objects[*draw as usize];
        let old = previous[mesh.instance_materials[*draw as usize] as usize];
        let mut expected = MaterialParameters::from_inline(
            &object.material.inline_surface,
            &object.material.inline_textures,
        );
        expected.optics[2..].copy_from_slice(&old.optics[2..]);
        expected.lightmap_atlas = old.lightmap_atlas;
        assert_eq!(bytemuck::bytes_of(actual), bytemuck::bytes_of(&expected));
    }
    drop(abandoned);
    assert_eq!(mesh.material_parameters, previous);
    assert_ne!(
        cache.records[0].material.inline_surface.roughness,
        scene.objects[0].material.inline_surface.roughness
    );
    let accepted = plan();
    cache.commit(accepted);
    assert!(
        cache
            .plan_delta_with_mesh(&scene, &[0, 1], CanvasGizmoMode::Hidden, true, &mesh)
            .unwrap()
            .materials
            .is_empty()
    );
    assert_eq!(cache.records.as_ptr(), pointer);
    assert_eq!(cache.capacity_bytes(), capacity);
}

#[test]
fn missing_draw_or_parameter_rows_return_full_without_partial_cache_commit() {
    for invalid in 0..3 {
        let (mut scene, cache, mut mesh) = capture();
        scene.objects[0].material.inline_surface.roughness = 0.13;
        scene.objects[1].material.inline_surface.roughness = 0.27;
        match invalid {
            0 => mesh.instance_materials.clear(),
            1 => {
                mesh.instance_materials[1] = u32::MAX;
            }
            _ => mesh.material_parameters.clear(),
        }
        let pointer = cache.records.as_ptr();
        let capacity = cache.capacity_bytes();
        assert!(
            cache
                .plan_delta_with_mesh(&scene, &[0, 1], CanvasGizmoMode::Hidden, true, &mesh)
                .is_none(),
            "缺失的装配引用必须交回原Full而非panic或保留部分Delta：{invalid}"
        );
        for (record, object) in cache.records.iter().zip(&scene.objects) {
            assert_ne!(
                record.material.inline_surface.roughness,
                object.material.inline_surface.roughness
            );
        }
        assert_eq!(cache.records.as_ptr(), pointer);
        assert_eq!(cache.capacity_bytes(), capacity);
    }
}
