//! 合并依据真实绑定/光栅状态，而非几何身份、材质资产标签或每实例数值。
use super::*;
use crate::production::RenderAlphaMode;

#[test]
fn shared_binding_cannot_merge_distinct_optical_program_classes() {
    let first = batch("shared", true);
    let mut second = first.clone();
    second.material.surface.ior = Some(1.5);
    second.material_key = MaterialBindingKey::new(&second.material, true);
    assert_eq!(first.material_key, second.material_key);
    assert!(!super::super::key::compatible(&first, &second));
    let mut third = second.clone();
    third.material.surface.ior = Some(2.2);
    assert!(super::super::key::compatible(&second, &third));
}

#[test]
fn shared_binding_merges_different_geometry_and_storage_numeric_parameters() {
    let first = batch("same-texture", true);
    let mut second = first.clone();
    second.indices = 3..9;
    second.edge_indices = 2..10;
    second.instances = 1..4;
    second.material.key = "different-asset-label".to_owned();
    second.material.surface.roughness = 0.17;
    second.material.surface.unlit = true;
    second.material_key = MaterialBindingKey::new(&second.material, true);
    let input = mesh(vec![first, second]);
    assert_eq!(input.indirect_runs.visible.surface.capacity(), 0);
    assert_eq!(input.indirect_runs.lod.edges.capacity(), 0);
    let runs = IndirectBatchRuns::build(&input).unwrap();
    assert_eq!(ranges(&runs.visible.surface), [(0..2, 0)]);
    assert_eq!(ranges(&runs.visible.edges), [(0..2, 0)]);
    assert!(runs.visible.wireframe_surface.is_empty());
    assert!(runs.lod.surface.is_empty());
}

#[test]
fn binding_raster_alpha_and_always_shaded_changes_split_runs() {
    let original = batch("same-texture", true);
    for change in 0..6 {
        let mut changed = original.clone();
        match change {
            0 => {
                changed.material.textures.base_color = Some("other-texture".to_owned());
                changed.material_key = MaterialBindingKey::new(&changed.material, true);
            }
            1 => changed.mirrored = true,
            2 => changed.double_sided = true,
            3 => changed.material.surface.alpha_mode = RenderAlphaMode::Mask,
            4 => changed.always_shaded = true,
            5 => {
                changed.draw_domain =
                    crate::canvas_wgpu::scene::mesh::SceneDrawDomain::EditorOverlay
            }
            _ => unreachable!(),
        }
        let runs = IndirectBatchRuns::build(&mesh(vec![original.clone(), changed])).unwrap();
        assert_eq!(ranges(&runs.visible.surface), [(0..1, 0), (1..2, 1)]);
        assert_eq!(ranges(&runs.visible.edges), [(0..1, 0), (1..2, 1)]);
        if change == 4 {
            assert_eq!(ranges(&runs.visible.wireframe_surface), [(1..2, 1)]);
        }
    }
    // Attributes降级没有参数表寻址；数值变化属于真实Uniform绑定键，不能合并。
    let fallback = batch("same-texture", false);
    let mut other = fallback.clone();
    other.material.surface.roughness = 0.17;
    other.material_key = MaterialBindingKey::new(&other.material, false);
    let runs = IndirectBatchRuns::build(&mesh(vec![fallback, other])).unwrap();
    assert_eq!(ranges(&runs.visible.surface), [(0..1, 0), (1..2, 1)]);
}

#[test]
fn e79_dynamic_bases_keep_separate_indirect_raster_state() {
    let first = batch("same-texture", true);
    let mut second = first.clone();
    second.indices = 3..9;
    second.edge_indices = 2..10;
    second.instances = 1..2;
    let mut input = mesh(vec![first, second]);
    std::sync::Arc::get_mut(&mut input.skinning)
        .unwrap()
        .batches = vec![vec![(0, 0), (1, 1)]];
    let runs = IndirectBatchRuns::build(&input).unwrap();
    assert_eq!(ranges(&runs.visible.surface), [(0..1, 0), (1..2, 1)]);
    assert_eq!(ranges(&runs.visible.edges), [(0..1, 0), (1..2, 1)]);
}

#[test]
fn all_author_program_identities_split_storage_runs_before_shader_selection() {
    for derivative in [false, true] {
        let mut batches = Vec::new();
        for (index, value) in [0.1, 0.2, 0.1].into_iter().enumerate() {
            let expression = if derivative {
                "dpdx(i.uv0).x"
            } else {
                "i.uv0.x"
            };
            let source=format!("fn material(i:XorSurfaceInput,p:XorMaterialParameters)->XorSurface{{var r=XorSurface();r.roughness={expression}+{value};r.connected=4u;return r;}}");
            let native =
                xor_xsl::native_wgsl::compile(&source, "draw.wgsl", &Default::default()).unwrap();
            let mut batch = batch("same-texture", true);
            batch.instances = index as u32..index as u32 + 1;
            batch.material.program = Some(std::sync::Arc::new(
                xor_asset::CompiledMaterialProgram::Wgsl(native),
            ));
            batch.material_key = MaterialBindingKey::new(&batch.material, true);
            assert!(batch.material_key.program_digest().is_some());
            batches.push(batch);
        }
        let runs = IndirectBatchRuns::build(&mesh(batches)).unwrap();
        assert_eq!(runs.visible.surface.len(), 3);
        assert_eq!(runs.visible.edges.len(), 3);
    }
}
