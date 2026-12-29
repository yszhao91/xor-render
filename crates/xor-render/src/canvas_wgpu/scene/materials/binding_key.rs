//! GPU 资源绑定的内容身份；不使用对象名或资产标签作为等价证明。

use super::MaterialParameters;
use crate::production::ResolvedRenderMaterial;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(in crate::canvas_wgpu::scene) struct MaterialBindingKey {
    program: Option<[u8; 32]>,
    program_texture_mask: u16,
    normal: Option<super::super::terrain::surface_normals::NormalBindingKey>,
    control: Option<super::super::terrain::control::ControlSourceKey>,
    pub(super) layers: super::surface_layers::SurfaceLayerKey,
    pub(super) layers_active: bool,
    wind: bool,
    pub(super) layers_sheen: bool,
    pub(super) lightmap: Option<super::lightmap::LightmapBindingKey>,
    pub(super) parameters:
        Option<[u32; crate::canvas_wgpu::scene::materials::MaterialParameters::WORDS]>,
    textures: [Option<String>; 5],
    coordinates: [[u32; 6]; 5],
    derivative_normal: bool,
    pub(super) glass: super::glass::GlassBindingKey,
    pub(super) glass_active: bool,
    pub(super) specular: super::specular::SpecBindingKey,
    pub(super) coating: super::coating::CoatBindingKey,
    pub(super) coated: bool,
    pub(super) derivative_coat_normal: bool,
    pub(super) samplers: [xor_asset::TextureSamplerDescriptor; 5],
}

impl MaterialBindingKey {
    /// 只放行无附加光学层、无烘焙光照且当前通道使用的采样槽都取 UV0 的风动着色器。
    pub(in crate::canvas_wgpu::scene) fn wind_uses_primary_uv_only(&self, skip_base: bool) -> bool {
        self.wind
            && self.coordinates[usize::from(skip_base)..]
                .iter()
                .all(|key| key[0] == 0)
            && self.program.is_none()
            && self.normal.is_none()
            && self.control.is_none()
            && self.lightmap.is_none()
            && !self.layers_active
            && !self.glass_active
            && !self.coated
            && !self.specular_textured()
    }

    /// 仅证明五个基础采样槽没有作者资源；不推断同批Storage行的光学/Alpha参数。
    pub(in crate::canvas_wgpu::scene) fn untextured_builtin(&self) -> bool {
        self.textures.iter().all(Option::is_none) && self.cluster_depth_compatible()
    }

    /// 纯基础族的五种贴图只参与片元求值。是否完全不透明及是否存在位移还须由批次验证。
    pub(in crate::canvas_wgpu::scene) fn cluster_depth_compatible(&self) -> bool {
        self.program.is_none()
            && self.normal.is_none()
            && self.control.is_none()
            && !self.wind
            && self.lightmap.is_none()
            && !self.layers_active
            && !self.glass_active
            && !self.coated
            && !self.specular_textured()
    }
    /// 真实程序身份参与Storage和GPU兼容段，不能把不同专用PSO的row合成一个draw。
    pub(in crate::canvas_wgpu::scene) fn program_digest(&self) -> Option<[u8; 32]> {
        self.program
    }
    pub(in crate::canvas_wgpu::scene) fn program_texture_mask(&self) -> u16 {
        self.program_texture_mask
    }
    pub(in crate::canvas_wgpu::scene) fn with_control(
        mut self,
        value: Option<super::super::terrain::control::ControlSourceKey>,
    ) -> Self {
        self.control = value;
        self
    }
    pub(in crate::canvas_wgpu::scene) fn control_key(
        &self,
    ) -> Option<&super::super::terrain::control::ControlSourceKey> {
        self.control.as_ref()
    }
    pub(in crate::canvas_wgpu::scene) fn with_normal(
        mut self,
        key: Option<super::super::terrain::surface_normals::NormalBindingKey>,
    ) -> Self {
        self.normal = key;
        self
    }
    pub(in crate::canvas_wgpu::scene) fn normal_key(
        &self,
    ) -> Option<&super::super::terrain::surface_normals::NormalBindingKey> {
        self.normal.as_ref()
    }
    pub(in crate::canvas_wgpu::scene) fn with_wind(mut self, value: bool) -> Self {
        self.wind = value;
        self
    }
    pub(in crate::canvas_wgpu::scene) fn wind(&self) -> bool {
        self.wind
    }
    /// Attributes签名含真实bank base，防不同实例覆盖误合批。
    pub(in crate::canvas_wgpu::scene) fn with_named_parameters(
        mut self,
        descriptor: [u32; 4],
    ) -> Self {
        if let Some(parameters) = self.parameters.as_mut() {
            parameters[52..56].copy_from_slice(&descriptor);
        }
        self
    }
    pub(super) fn named_descriptor(&self) -> [u32; 4] {
        self.parameters
            .as_ref()
            .map_or([0; 4], |p| p[52..56].try_into().unwrap())
    }

    pub(super) fn textures(&self) -> crate::production::RenderMaterialTextures {
        crate::production::RenderMaterialTextures {
            anisotropy: self.layers.anisotropy(),
            sheen: self.layers.sheen(),
            base_color: self.textures[0].clone(),
            normal: self.textures[1].clone(),
            metallic_roughness: self.textures[2].clone(),
            occlusion: self.textures[3].clone(),
            emissive: self.textures[4].clone(),
            samplers: xor_asset::MaterialTextureSamplers::from_slots(self.samplers.map(Some)),
            clearcoat: self.coated.then(|| self.coating.textures()),
            specular: self.specular_textured().then(|| self.specular.textures()),
            transmission: self.glass.transmission(),
            volume: self.glass.volume(),
            coordinates: xor_asset::MaterialTextureCoordinates::from_slots(self.coordinates.map(
                |v| {
                    Some(xor_asset::TextureUvTransform {
                        tex_coord: v[0],
                        offset: [f32::from_bits(v[1]), f32::from_bits(v[2])],
                        rotation: f32::from_bits(v[3]),
                        scale: [f32::from_bits(v[4]), f32::from_bits(v[5])],
                    })
                },
            )),
        }
    }
    /// 实际选中normal集合与作者Mikk来源不同时，绑定键必须保留导数框架模式。
    pub(in crate::canvas_wgpu::scene) fn with_derivative_normal(mut self, value: bool) -> Self {
        self.derivative_normal = value;
        self
    }
    pub(in crate::canvas_wgpu::scene) fn with_coating(
        mut self,
        active: bool,
        derivative: bool,
    ) -> Self {
        self.coated = active || self.program_texture_mask & (7 << 5) != 0;
        self.derivative_coat_normal = derivative;
        self
    }
    pub(in crate::canvas_wgpu::scene) fn with_glass(mut self, active: bool) -> Self {
        self.glass_active = active || self.program_texture_mask & (3 << 10) != 0;
        self
    }
    pub(in crate::canvas_wgpu::scene) fn glass(&self) -> bool {
        self.glass_active
    }
    pub(in crate::canvas_wgpu::scene) fn coated(&self) -> bool {
        self.coated
    }
    pub(in crate::canvas_wgpu::scene) fn specular_textured(&self) -> bool {
        self.specular.textured() || self.program_texture_mask & (3 << 8) != 0
    }
    pub(super) fn derivative_coat_normal(&self) -> bool {
        self.derivative_coat_normal
    }
    pub(super) fn derivative_normal(&self) -> bool {
        self.derivative_normal
    }
    pub(in crate::canvas_wgpu::scene) fn new(
        material: &ResolvedRenderMaterial,
        storage: bool,
    ) -> Self {
        let mask = material.program.as_ref().map_or(0, |p| p.texture_mask());
        Self {
            program: material.program.as_ref().map(|p| p.digest()),
            program_texture_mask: mask & !31,
            normal: None,
            control: None,
            lightmap: None,
            wind: false,
            layers: super::surface_layers::SurfaceLayerKey::new(&material.textures),
            layers_sheen: material.surface.sheen.is_some() || material.textures.sheen.is_some(),
            layers_active: material.surface.anisotropy.is_some()
                || material.surface.sheen.is_some()
                || material.textures.anisotropy.is_some()
                || material.textures.sheen.is_some()
                || mask & (7 << 12) != 0,
            parameters: (!storage).then(|| MaterialParameters::from(material).signature()),
            textures: [
                material.textures.base_color.clone(),
                material.textures.normal.clone(),
                material.textures.metallic_roughness.clone(),
                material.textures.occlusion.clone(),
                material.textures.emissive.clone(),
            ],
            samplers: material.textures.samplers.resolved(),
            coordinates: material
                .textures
                .coordinates
                .resolved()
                .map(|uv| uv.bit_key()),
            derivative_normal: false,
            glass: super::glass::GlassBindingKey::new(&material.textures),
            glass_active: super::super::glass::potentially_transmitting(
                &material.surface,
                &material.textures,
            ) || mask & (3 << 10) != 0,
            specular: super::specular::SpecBindingKey::new(material.textures.specular.as_ref()),
            coating: super::coating::CoatBindingKey::new(material.textures.clearcoat.as_ref()),
            coated: material.surface.clearcoat.is_some_and(|c| c.factor > 0.0)
                || mask & (7 << 5) != 0,
            derivative_coat_normal: false,
        }
    }
}
