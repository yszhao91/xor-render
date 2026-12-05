//! 新采样域只借原作者尾；联合冷准入与图描述不伪造统计面或GPU能力。
use super::test_source;
use crate::{
    canvas_wgpu::{
        resource_budget::ResourceBudget,
        scene::{
            materials::{MaterialBindingKey, MaterialBindingPlan, TextureQualityView},
            mesh::SceneBatch,
            textures::{TextureCache, TextureDeviceProfile, TexturePlanMode, TexturePolicies},
        },
        CanvasRenderError,
    },
    production::*,
};
use std::sync::Arc;

fn policies(mode: SpecularAaMode) -> TexturePolicies {
    TexturePolicies {
        residency: MaterialTextureResidencyPolicy::MaxDimension(2),
        encoding: MaterialTextureEncodingPolicy::Rgba8,
        normal_statistics: mode == SpecularAaMode::GeometricAndTexture,
    }
}

fn batch() -> SceneBatch {
    let mut material = ResolvedRenderMaterial::inline("足迹法线", Default::default());
    material.textures.normal = Some("revision-image".into());
    SceneBatch {
        primitive: Default::default(),
        terrain_patch_bounds: None,
        wind_recipe: None,
        volume_transform: None,
        draw_domain: Default::default(),
        indices: 0..3,
        edge_indices: 0..0,
        owner_edge_depth: false,
        instances: 0..1,
        material_key: MaterialBindingKey::new(&material, true),
        material,
        casts_shadow: false,
        hlod_proxy: false,
        mirrored: false,
        double_sided: false,
        always_shaded: false,
    }
}

#[test]
fn footprint_domain_keeps_original_tail_sampling_graph_and_zero_pair_charge() {
    let assets = test_source::assets(1);
    assert_eq!(
        assets.normal_statistics.len(),
        1,
        "真实合法Some不等于GPU必须加载"
    );
    let profile = TextureDeviceProfile::for_test(wgpu::Limits::default(), false);
    let mut comparison = None;
    for mode in [SpecularAaMode::Geometric, SpecularAaMode::TextureFootprint] {
        let (texture_budget, seed) = ResourceBudget::with_initial(288, 0);
        drop(seed);
        let plan = TextureCache::plan(
            None,
            &assets,
            &profile,
            256,
            TexturePlanMode::Normal,
            &texture_budget,
            policies(mode),
        )
        .unwrap();
        assert_eq!(texture_budget.used_bytes(), 288, "268B原bank+20B作者尾");
        assert_eq!(plan.staging_bytes, 1788, "不包含统计plane/bank暂存");
        assert!(!plan.normal_statistics_enabled());
        assert!(plan.normal_statistics_flags().is_empty());
        assert!(plan.normal_statistics_directory().is_empty());
        let tail = &plan.residency_directory()[0];
        assert_eq!(
            (tail.extent, tail.first_source_mip, tail.mip_count),
            ([2, 2], 1, 2)
        );
        assert_eq!(tail.logical_bytes(), Some(20));
        assert_eq!(
            plan.sampling_metadata()["revision-image"].source_mips,
            [4, 4, 3, 1]
        );
        let quality = TextureQualityView {
            textures: plan.residency_directory(),
            sampling_metadata: plan.sampling_metadata(),
            mip_provenances: plan.mip_provenances(),
            normal_statistics_flags: plan.normal_statistics_flags(),
        };
        // 原288B采样与真实16B空named bank一并准入，差1字节必须整体拒绝退款。
        let (denied_budget, seed) = ResourceBudget::with_initial(303, 0);
        drop(seed);
        assert!(MaterialBindingPlan::plan(
            None,
            &[batch()],
            true,
            true,
            &denied_budget,
            Some(quality)
        )
        .is_err());
        assert_eq!(denied_budget.used_bytes(), 0);
        let (table_budget, seed) = ResourceBudget::with_initial(304, 0);
        drop(seed);
        let binding =
            MaterialBindingPlan::plan(None, &[batch()], true, true, &table_budget, Some(quality))
                .unwrap();
        assert_eq!(
            table_budget.used_bytes(),
            304,
            "288B采样与16B空named bank都是同账本真实资源"
        );
        assert_eq!(binding.named_graph().map(|(_, bytes, _)| bytes), Some(16));
        assert_eq!(binding.sampling_layout().len(), 1);
        assert_eq!(binding.sampling_layout()[0][10..12], [0, 0]);
        let layout = Arc::new(MaterialGraphLayout {
            named_parameters: binding.named_graph(),
            textures: plan.residency_directory().clone(),
            sampling: binding.sampling_layout().clone(),
            normal_statistics: plan.normal_statistics_directory().clone(),
            normal_statistics_bank: plan.normal_statistics_enabled(),
            fallback_bank: true,
            ..Default::default()
        });
        let graph = CompiledProductionGraph::compile_with_material_resources(
            ProductionRendererConfig {
                specular_aa: mode,
                ..Default::default()
            },
            EnvironmentGraphState::Legacy,
            None,
            OcclusionGraphState::Disabled,
            MeshLodGraphState::Disabled,
            Arc::from([]),
            Arc::from([]),
            layout,
        )
        .unwrap();
        assert!(graph.material_layout().normal_statistics.is_empty());
        assert!(!graph.material_layout().normal_statistics_bank);
        let signature = (
            plan.staging_bytes,
            graph.material_layout().clone(),
            graph.passes().to_vec(),
        );
        if let Some(prior) = &comparison {
            assert_eq!(prior, &signature);
        }
        comparison = Some(signature);
        drop((binding, plan));
        assert_eq!(
            (texture_budget.used_bytes(), table_budget.used_bytes()),
            (0, 0)
        );
    }
    let (budget, seed) = ResourceBudget::with_initial(287, 0);
    drop(seed);
    assert!(matches!(
        TextureCache::plan(
            None,
            &assets,
            &profile,
            256,
            TexturePlanMode::Normal,
            &budget,
            policies(SpecularAaMode::TextureFootprint),
        ),
        Err(CanvasRenderError::GpuResourceBudgetExceeded {
            requested_bytes: 288,
            max_bytes: 287,
            ..
        })
    ));
    assert_eq!(budget.used_bytes(), 0);
    let mut invalid = assets.clone();
    invalid.normal_statistics[0].texture_revision += 1;
    assert!(
        matches!(
            TextureCache::plan(
                None,
                &invalid,
                &profile,
                256,
                TexturePlanMode::Normal,
                &budget,
                policies(SpecularAaMode::TextureFootprint),
            ),
            Err(CanvasRenderError::InvalidTextureEncoding { .. })
        ),
        "坏Some仍不能伪装Absent"
    );
    assert_eq!(budget.used_bytes(), 0);
}
