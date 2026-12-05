use crate::production::*;
use std::sync::Arc;

pub(super) fn package() -> (RenderAssetSnapshot, RuntimeRenderOptions) {
    let vertices: Arc<[RenderMeshVertex]> = (0..4)
        .map(|i| RenderMeshVertex {
            position: [i as f32, (i % 2) as f32, 0.0],
            normal: [0.0, 0.0, 1.0],
            uv: [-0.0, f32::from_bits(1)],
            tangent: [1.0, 0.0, 0.0, 1.0],
        })
        .collect::<Vec<_>>()
        .into();
    let base = RenderMeshAsset {
        animation: None,
        uv1: None,
        key: "base".into(),
        revision: 41,
        vertices,
        indices: Arc::from([0, 1, 2, 2, 1, 3]),
        submeshes: vec![
            RenderSubmesh {
                primitive: Default::default(),
                volume_transform: None,
                uv1_available: false,

                tangent_tex_coord: 0,
                edge_indices: None,
                index_start: 0,
                index_count: 3,
                material_slot: 0,
                default_material: Some("m".into()),
            },
            RenderSubmesh {
                primitive: Default::default(),
                volume_transform: None,
                uv1_available: false,

                tangent_tex_coord: 0,
                edge_indices: Some(Arc::from([])),
                index_start: 3,
                index_count: 3,
                material_slot: 7,
                default_material: Some("i".into()),
            },
        ],
    };
    let mut alias = base.clone();
    alias.key = "author-lod:stable".into();
    alias.revision = 52;
    let mut other = base.clone();
    other.key = "other".into();
    other.indices = Arc::from([0, 2, 1, 2, 3, 1]);
    other.submeshes[0].default_material = Some(String::new());
    let texture = RenderTextureAsset {
        key: "t".into(),
        revision: 63,
        srgb: true,
        cooked_bc7: None,
        mip_provenance: None,
        mips: vec![
            RenderTextureMip {
                width: 3,
                height: 1,
                rgba8: Arc::from([1u8; 12]),
            },
            RenderTextureMip {
                width: 1,
                height: 1,
                rgba8: Arc::from([2u8; 4]),
            },
        ],
    };
    let mut linear = texture.clone();
    linear.key = "linear".into();
    linear.srgb = false;
    let textures = RenderMaterialTextures {
        anisotropy: None,
        sheen: None,
        transmission: None,
        volume: None,
        clearcoat: None,
        specular: None,
        coordinates: Default::default(),
        samplers: Default::default(),
        base_color: Some("t".into()),
        normal: Some("t".into()),
        metallic_roughness: Some("t".into()),
        occlusion: Some("t".into()),
        emissive: Some("t".into()),
    };
    let surface = RenderMaterialSurface {
        mask_coverage: Default::default(),
        anisotropy: None,
        sheen: None,
        transmission: None,
        volume: None,
        clearcoat: None,
        specular: None,
        ior: None,
        base_color: [-0.0, 0.25, 0.5, 1.0],
        metallic: 0.2,
        roughness: 0.3,
        emissive_color: [0.4, 0.5, 0.6],
        emissive_strength: 3.0,
        normal_scale: 1.2,
        occlusion_strength: 0.7,
        unlit: true,
        double_sided: true,
        alpha_mode: RenderAlphaMode::Mask,
        alpha_cutoff: 0.2,
    };
    let material = RenderMaterialAsset {
        named_parameters: Default::default(),
        program: None,
        key: "m".into(),
        revision: 74,
        label: "作者材质".into(),
        surface,
        textures,
    };
    let instance = RenderMaterialInstanceAsset {
        key: "i".into(),
        revision: 85,
        label: "作者继承".into(),
        parent: "m".into(),
        overrides: RenderMaterialOverrides {
            named_parameters: Default::default(),
            mask_coverage: Default::default(),
            program: None,
            anisotropy: None,
            sheen: None,
            transmission: None,
            volume: None,
            clearcoat: None,
            specular: None,
            ior: None,
            base_color: Some([0.1, 0.2, 0.3, 0.4]),
            metallic: Some(0.6),
            roughness: Some(0.5),
            emissive_color: Some([0.6, 0.7, 0.8]),
            emissive_strength: Some(7.0),
            normal_scale: Some(1.5),
            occlusion_strength: Some(0.8),
            unlit: Some(false),
            double_sided: Some(false),
            alpha_mode: Some(RenderAlphaMode::Blend),
            alpha_cutoff: Some(0.4),
            textures: RenderMaterialTextures {
                base_color: Some("linear".into()),
                metallic_roughness: Some("t".into()),
                occlusion: Some("linear".into()),
                ..RenderMaterialTextures::default()
            },
        },
    };
    let config = ProductionRendererConfig {
        upload_staging_budget_bytes: 123_456,
        max_pending_upload_frames: 13,
        gpu_visibility: false,
        gpu_spatial_visibility: true,
        gpu_mesh_lod: true,
        gpu_multi_draw: true,
        hlod_mode: Default::default(),
        mesh_lod_screen_error_pixels: 2.5,
        gpu_occlusion_producer: false,
        gpu_occlusion_culling: false,
        occlusion_producer_budget_bytes: 17,
        gpu_scatter_uploads: true,
        gpu_local_lights: false,
        gpu_local_light_depth: true,
        gpu_local_light_directory: false,
        gpu_environment_ibl: false,
        environment_budget_bytes: 0,
        environment_max_evaluations: 19,
        environment_update_policy: EnvironmentUpdatePolicy::Bounded,
        local_lighting_budget_bytes: 23,
        target_budget_bytes: 29,
        resident_texture_budget_bytes: 0,
        material_texture_residency: MaterialTextureResidencyPolicy::MaxDimension(1),
        material_texture_streaming: Default::default(),
        material_texture_encoding: MaterialTextureEncodingPolicy::Rgba8,
        geometry_budget_bytes: 0,
        geometry_page_bytes: 192,
        scene_table_budget_bytes: 31,
        mesh_lod_budget_bytes: 37,
        default_directional_light_when_empty: false,
        visibility_budget_bytes: 43,
        shadow_quality: ShadowQuality::High,
        shadow_depth_bias: 7,
        shadow_normal_bias: 0.02,
        exposure_ev: -0.0,
        tonemap: TonemapOperator::Reinhard,
        bloom: BloomConfig {
            enabled: false,
            threshold: 2.0,
            knee: 0.4,
            intensity: 0.3,
        },
        spatial_aa: SpatialAaMode::Fxaa,
        scene_msaa: SceneMsaaMode::Msaa4x,
        directional_shadow_mode: DirectionalShadowMode::Single,
        shadow_cascades: ShadowCascadeSettings::default(),
        scene_optional_pipeline_limit: 64,
        temporal_aa: crate::production::TemporalAaMode::Disabled,
        specular_aa: Default::default(),
        specular_aa_settings: Default::default(),
        screen_ao: Default::default(),
        screen_ao_settings: Default::default(),
        debug_view: Default::default(),
        spatial_maintenance: Default::default(),
        spatial_maintenance_settings: Default::default(),
    };
    let lod = RenderMeshLodChain {
        base_mesh_key: "base".into(),
        base_revision: 41,
        revision: 96,
        levels: vec![RenderMeshLodLevel {
            mesh_key: "author-lod:stable".into(),
            revision: 52,
            geometric_error_local: f32::from_bits(1),
        }],
    };
    (
        RenderAssetSnapshot {
            terrain_grids: Vec::new(),
            terrain_controls: Vec::new(),
            normal_statistics: Vec::new(),
            textures: vec![texture, linear],
            environments: Vec::new(),
            lightmaps: Vec::new(),
            meshes: vec![base, alias, other],
            mesh_lods: vec![lod],
            materials: vec![material],
            material_instances: vec![instance],
        },
        RuntimeRenderOptions::new(config).unwrap(),
    )
}
