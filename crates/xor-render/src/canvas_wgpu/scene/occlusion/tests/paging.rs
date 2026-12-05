//! 纯目录合同不冒充实际GPU选择；页扇出仍须真实设备Args/Depth验收。
use super::super::{catalog::SeedCatalogPlan, input_validation, planning::SeedInputCapacities};
use crate::canvas_wgpu::scene::{
    materials::MaterialBindingKey,
    mesh::{
        GeometryDrawAddress, GeometryPageExtent, GeometryPageSlot, SceneBatch, SceneInstance,
        SceneMesh, ScenePhysicalBin,
    },
    resources::geometry_pages::GeometryPageCapacity,
};
use crate::production::{RenderMaterialSurface, ResolvedRenderMaterial};

fn fragmented(owners: u32, fragments: u32) -> (SceneMesh, Vec<GeometryPageCapacity>) {
    let mut mesh = SceneMesh::default();
    let mut capacities = Vec::new();
    for owner in 0..owners {
        let first = mesh.base_bins.len() as u32;
        let material = ResolvedRenderMaterial::inline(
            format!("owner{owner}"),
            RenderMaterialSurface::default(),
        );
        mesh.batches.push(SceneBatch {
            primitive: Default::default(),
            terrain_patch_bounds: None,
            wind_recipe: None,
            volume_transform: None,
            draw_domain: Default::default(),
            indices: owner * fragments * 3..(owner + 1) * fragments * 3,
            edge_indices: 0..0,
            owner_edge_depth: false,
            instances: owner..owner + 1,
            material_key: MaterialBindingKey::new(&material, true),
            material,
            casts_shadow: true,
            hlod_proxy: false,
            mirrored: false,
            double_sided: false,
            always_shaded: false,
        });
        mesh.instances
            .push(SceneInstance::new(xor_math::Mat4::IDENTITY, [1.0; 4]));
        mesh.instance_objects.push(Some(format!("owner{owner}")));
        for _ in 0..fragments {
            let page = GeometryPageSlot(mesh.page_extents.len() as u32);
            mesh.page_extents.push(GeometryPageExtent {
                vertices: 3,
                indices: 3,
            });
            capacities.push(GeometryPageCapacity {
                // 每实际三角页是3×72B，不拿聚合VB冒充单Buffer。
                vertices: 216,
                indices: 12,
            });
            mesh.base_bins.push(ScenePhysicalBin {
                base_batch: owner,
                geometry: GeometryDrawAddress {
                    page,
                    triangles: 0..3,
                    edges: 3..3,
                },
            });
        }
        mesh.base_fragments.push(first..mesh.base_bins.len() as u32);
    }
    mesh.indices.resize((owners * fragments * 3) as usize, 0);
    (mesh, capacities)
}

#[test]
fn physical_seed_fragments_share_one_canonical_candidate_and_selected_interval() {
    let (mesh, capacities) = fragmented(2, 4);
    let plan = SeedCatalogPlan::new(&wgpu::Limits::default(), &mesh, 9, &capacities).unwrap();
    assert!(plan.has_aliases);
    assert_eq!(plan.candidates.len(), 2);
    assert_eq!(plan.bins.len(), 8);
    assert_eq!(plan.selected_indices, 24);
    assert_eq!([plan.candidates[0].bin, plan.candidates[1].bin], [0, 4]);
    for (index, bin) in plan.bins.iter().enumerate() {
        assert_eq!(bin.reserved, (index / 4 * 4) as u32);
        assert_eq!(bin.output_first, (index / 4) as u32);
        assert_eq!(
            [bin.source_first, bin.source_count],
            [(index / 4) as u32, 1]
        );
        assert_eq!(bin.index_count, 3);
    }
    assert_eq!(plan.bytes[2], 8, "selected只按两个原source，不乘八片段");
}

#[test]
fn seed_bin_limit_admits_complete_logical_geometry_or_skips_its_whole_source() {
    let (mesh, capacities) = fragmented(3, 32);
    let plan = SeedCatalogPlan::new(&wgpu::Limits::default(), &mesh, 1, &capacities).unwrap();
    assert_eq!(plan.bins.len(), 64);
    assert_eq!(
        plan.candidates
            .iter()
            .map(|c| c.draw_ref)
            .collect::<Vec<_>>(),
        [0, 1]
    );
    assert_eq!(plan.selected_indices, 192);
    assert!(plan.bins.iter().all(|b| b.index_count == 3));
    let (mut invalid, caps) = fragmented(1, 4);
    invalid.base_bins[3].geometry.triangles = 0..0;
    assert!(SeedCatalogPlan::new(&wgpu::Limits::default(), &invalid, 1, &caps).is_err());
}

#[test]
fn actual_page_limits_allow_aggregate_overflow_and_reject_one_short_page() {
    let (mesh, capacities) = fragmented(1, 4);
    let limits = wgpu::Limits {
        max_buffer_size: 512,
        ..Default::default()
    };
    let storage = SeedInputCapacities {
        transforms: 112,
        appearances: 16,
        references: 16,
        metadata: 48,
        materials: super::super::super::materials::MaterialParameters::BYTE_SIZE,
    };
    assert!(capacities.iter().map(|p| p.vertices).sum::<u64>() > limits.max_buffer_size);
    assert!(input_validation::validate(storage, &capacities, &limits, &mesh, true).is_ok());
    let mut old_metadata = storage;
    old_metadata.metadata = 32;
    assert!(input_validation::validate(old_metadata, &capacities, &limits, &mesh, true).is_err());
    let mut short = capacities.clone();
    short[2].vertices = 144; // 只容纳2×72B，仍保留原少一个完整顶点的拒绝语义。
    assert!(input_validation::validate(storage, &short, &limits, &mesh, true).is_err());
}
