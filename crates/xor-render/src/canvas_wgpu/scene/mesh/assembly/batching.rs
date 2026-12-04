//! 场景装配阶段的批次身份与实例收集。

use std::ops::Range;

use crate::production::ResolvedRenderMaterial;

use super::GeometryKey;
use crate::canvas_wgpu::scene::mesh::SceneInstance;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct MaterialSignature {
    named: Option<super::super::super::materials::named::BindingKey>,
    parameters: [u32; crate::canvas_wgpu::scene::materials::MaterialParameters::WORDS],
    alpha_mode: crate::production::RenderAlphaMode,
    textures: [Option<String>; 15],
    flags: [bool; 2],
    samplers: [xor_asset::TextureSamplerDescriptor; 15],
    coordinates: [[u32; 6]; 15],
    // Attrs和Storage都保实际图身份，防同值不同程序被合成一批。
    graph: Option<[u8; 32]>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct BatchKey {
    pub(super) draw_domain: crate::canvas_wgpu::scene::mesh::SceneDrawDomain,
    pub(super) primitive: crate::production::RenderPrimitiveBinding,
    pub(super) control: Option<crate::canvas_wgpu::scene::terrain::control::ControlSourceKey>,
    pub(super) normal:
        Option<crate::canvas_wgpu::scene::terrain::surface_normals::NormalBindingKey>,
    pub(super) lightmap: Option<crate::canvas_wgpu::scene::materials::lightmap::LightmapBindingKey>,
    pub(super) geometry: GeometryKey,
    pub(super) wind: Option<[u32; 7]>,
    pub(super) submesh: usize,
    pub(super) material: MaterialSignature,
    pub(super) casts_shadow: bool,
    pub(super) hlod_proxy: bool,
    /// 决定正面绕序，与几何共享身份分离。
    pub(super) mirrored: bool,
    pub(super) owner_edge_depth: bool,
}

pub(super) struct BatchGroup {
    pub(super) draw_domain: crate::canvas_wgpu::scene::mesh::SceneDrawDomain,
    pub(super) primitive: crate::production::RenderPrimitiveBinding,
    pub(super) terrain_patch_bounds: Option<crate::canvas_wgpu::scene::bounds::SceneAabb>,
    pub(super) control: Option<crate::canvas_wgpu::scene::terrain::control::ControlSourceKey>,
    pub(super) normal:
        Option<crate::canvas_wgpu::scene::terrain::surface_normals::NormalBindingKey>,
    pub(super) wind_recipe: Option<u32>,
    pub(super) lightmap: Option<crate::canvas_wgpu::scene::materials::lightmap::LightmapBindingKey>,
    pub(super) indices: Range<u32>,
    pub(super) edge_indices: Range<u32>,
    pub(super) material: ResolvedRenderMaterial,
    pub(super) derivative_normal: bool,
    pub(super) derivative_coat_normal: bool,
    /// 批成员中任一实际正factor触发涂层；不能由批首值决定混合参数表。
    pub(super) coated: bool,
    pub(super) glass: bool,
    pub(super) surface_layers: bool,
    pub(super) sheen: bool,
    pub(super) volume_transform: Option<xor_asset::ModelVolumeTransform>,
    pub(super) casts_shadow: bool,
    pub(super) hlod_proxy: bool,
    /// 决定正面绕序，与几何共享身份分离。
    pub(super) mirrored: bool,
    pub(super) owner_edge_depth: bool,
    pub(super) instances: Vec<(SceneInstance, String, u32, usize, bool)>,
}

impl MaterialSignature {
    /// 数值交给 Fragment 参数表；纹理与光栅状态仍必须一致。
    pub(super) fn for_entry(material: &ResolvedRenderMaterial, storage: bool) -> Self {
        let mut signature = Self::from(material);
        if storage {
            signature.named = None;
            signature.parameters =
                [0; crate::canvas_wgpu::scene::materials::MaterialParameters::WORDS];
            signature.flags[0] = false;
        }
        signature
    }
}

impl From<&ResolvedRenderMaterial> for MaterialSignature {
    fn from(material: &ResolvedRenderMaterial) -> Self {
        let surface = &material.surface;
        let spec_samplers = material
            .textures
            .specular
            .as_ref()
            .map(|s| s.samplers.resolved())
            .unwrap_or_default();
        let spec_uv = material
            .textures
            .specular
            .as_ref()
            .map(|s| s.coordinates.resolved())
            .unwrap_or([xor_asset::TextureUvTransform::default(); 2]);
        let (layer_samplers, layer_uv) = super::surface_layers::slots(&material.textures);
        let samplers = material.textures.samplers.resolved();
        let coat_samplers: [xor_asset::TextureSamplerDescriptor; 3] = material
            .textures
            .clearcoat
            .as_ref()
            .map(|c| c.samplers.resolved())
            .unwrap_or_default();
        let uv = material.textures.coordinates.resolved();
        let coat_uv: [xor_asset::TextureUvTransform; 3] = material
            .textures
            .clearcoat
            .as_ref()
            .map(|c| c.coordinates.resolved())
            .unwrap_or_default();
        let glass_samplers = [
            material
                .textures
                .transmission
                .as_ref()
                .map(|s| s.samplers.resolved()[0])
                .unwrap_or_default(),
            material
                .textures
                .volume
                .as_ref()
                .map(|s| s.samplers.resolved()[0])
                .unwrap_or_default(),
        ];
        let glass_uv = [
            material
                .textures
                .transmission
                .as_ref()
                .map(|s| s.coordinates.resolved()[0])
                .unwrap_or_default(),
            material
                .textures
                .volume
                .as_ref()
                .map(|s| s.coordinates.resolved()[0])
                .unwrap_or_default(),
        ];
        Self {
            named: Some(super::super::super::materials::named::key(
                &material.named_parameters,
            )),
            parameters: crate::canvas_wgpu::scene::materials::MaterialParameters::from(material)
                .signature(),
            alpha_mode: surface.alpha_mode,
            graph: material.program.as_ref().map(|graph| graph.digest()),
            textures: material
                .textures
                .texture_name_slots()
                .map(|key| key.map(str::to_owned)),
            flags: [surface.unlit, surface.double_sided],
            samplers: std::array::from_fn(|i| {
                if i < 5 {
                    samplers[i]
                } else if i < 8 {
                    coat_samplers[i - 5]
                } else if i < 10 {
                    spec_samplers[i - 8]
                } else if i < 12 {
                    glass_samplers[i - 10]
                } else {
                    layer_samplers[i - 12]
                }
            }),
            coordinates: std::array::from_fn(|i| {
                if i < 5 {
                    uv[i].bit_key()
                } else if i < 8 {
                    coat_uv[i - 5].bit_key()
                } else if i < 10 {
                    spec_uv[i - 8].bit_key()
                } else if i < 12 {
                    glass_uv[i - 10].bit_key()
                } else {
                    layer_uv[i - 12].bit_key()
                }
            }),
        }
    }
}
