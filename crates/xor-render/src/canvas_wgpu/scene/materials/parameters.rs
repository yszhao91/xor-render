//! CPU/WGSL共用224B材质数值合同；保留192B前缀，覆盖语义独立追加。

use crate::production::{RenderMaterialSurface, ResolvedRenderMaterial};
use bytemuck::{Pod, Zeroable};

#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Pod, Zeroable)]
pub(in crate::canvas_wgpu::scene) struct MaterialParameters {
    pub base_color: [f32; 4],
    pub emissive: [f32; 4],
    pub pbr: [f32; 4],
    pub flags: [f32; 4],
    /// 追加层标量；Storage仍逐真实material_slot读取，不按参数拆资源批。
    pub coat: [f32; 4],
    /// 基材高光颜色与权重，不重解释原normal presence位。
    pub specular: [f32; 4],
    /// IOR/显式扩展身份/局部作者presence(0内建、1作者)/Lightmap presence(0/1)。
    pub optics: [f32; 4],
    /// 透射/厚度/声明位/实际潜在光学行；最后位只由同源冷分类生成，原112B前缀保持。
    pub transmission: [f32; 4],
    /// 体积颜色和距离；零距离只代表typed Infinite。
    pub attenuation: [f32; 4],
    /// 强度、旋转cos/sin、存在位(bit0各向异性/bit1 Sheen)；旧144B前缀不变。
    pub anisotropy: [f32; 4],
    /// 线性Sheen颜色及roughness；纹理作者存在由上列独立位保留。
    pub sheen: [f32; 4],
    /// ABI7追加atlas affine；只有同源冷资格Ready才将optics.w置1。
    pub lightmap_atlas: [f32; 4],
    /// mode/cutoff原位/factor原位/方向光漫透开关，前三项保留原覆盖率语义。
    pub coverage: [u32; 4],
    /// ABI9追加同次named bank描述：base cell/count/layout token。
    pub named_parameters: [u32; 4],
}

impl From<&ResolvedRenderMaterial> for MaterialParameters {
    fn from(material: &ResolvedRenderMaterial) -> Self {
        let mut row = Self::from_inline(&material.surface, &material.textures)
            .with_thin_diffuse(material.thin_diffuse_from_alpha, &material.textures);
        row.optics[2] = f32::from(material.program.is_some());
        row
    }
}

impl From<&RenderMaterialSurface> for MaterialParameters {
    fn from(surface: &RenderMaterialSurface) -> Self {
        Self {
            base_color: surface.base_color,
            emissive: [
                surface.emissive_color[0],
                surface.emissive_color[1],
                surface.emissive_color[2],
                surface.emissive_strength,
            ],
            pbr: [
                surface.metallic,
                surface.roughness,
                surface.occlusion_strength,
                surface.normal_scale,
            ],
            coat: surface.clearcoat.map_or([0.0, 0.0, 1.0, 0.0], |c| {
                [c.factor, c.roughness, c.normal_scale, 0.0]
            }),
            specular: surface
                .specular
                .map_or([1.0; 4], |s| [s.color[0], s.color[1], s.color[2], s.factor]),
            optics: [
                surface.ior.unwrap_or(1.5),
                f32::from(surface.declares_specular_extension()),
                0.0,
                0.0,
            ],
            transmission: [
                surface.transmission.map_or(0., |v| v.factor),
                surface.volume.map_or(0., |v| v.thickness),
                f32::from(surface.transmission.is_some() || surface.volume.is_some()),
                0.,
            ],
            attenuation: surface.volume.map_or([1., 1., 1., 0.], |v| {
                [
                    v.attenuation_color[0],
                    v.attenuation_color[1],
                    v.attenuation_color[2],
                    match v.attenuation_distance {
                        xor_asset::VolumeAttenuationDistance::Infinite => 0.,
                        xor_asset::VolumeAttenuationDistance::Finite(d) => d,
                    },
                ]
            }),
            anisotropy: surface.anisotropy.map_or(
                [
                    0.,
                    1.,
                    0.,
                    f32::from(u8::from(surface.sheen.is_some()) << 1),
                ],
                |a| {
                    let (sin, cos) = a.rotation.sin_cos();
                    [
                        a.strength,
                        cos,
                        sin,
                        f32::from(1 | (u8::from(surface.sheen.is_some()) << 1)),
                    ]
                },
            ),
            sheen: surface.sheen.map_or([0.; 4], |s| {
                [s.color[0], s.color[1], s.color[2], s.roughness]
            }),
            lightmap_atlas: [1.0, 1.0, 0.0, 0.0],
            named_parameters: [0; 4],
            coverage: if surface.mask_coverage == xor_asset::MaterialMaskCoverage::AreaHash {
                [
                    1,
                    surface.alpha_cutoff.to_bits(),
                    surface.base_color[3].to_bits(),
                    0,
                ]
            } else {
                [0; 4]
            },
            flags: [
                f32::from(surface.unlit),
                f32::from(surface.double_sided),
                0.0,
                match surface.alpha_mode {
                    crate::production::RenderAlphaMode::Opaque => -1.0,
                    crate::production::RenderAlphaMode::Mask => {
                        if surface.alpha_cutoff < 0.0 {
                            -3.0
                        } else {
                            surface.alpha_cutoff
                        }
                    }
                    crate::production::RenderAlphaMode::Blend => -2.0,
                },
            ],
        }
    }
}

impl MaterialParameters {
    /// ABI11使用原coverage.w保留字。行长不变，Uniform批和Storage行签名均含此位。
    pub(in crate::canvas_wgpu::scene) const ABI_VERSION: u32 = 11;
    /// 实际CPU结构即唯一字节预算/偏移来源，禁止另写历史144B或112B。
    pub(in crate::canvas_wgpu::scene) const BYTE_SIZE: u64 = std::mem::size_of::<Self>() as u64;
    pub(in crate::canvas_wgpu::scene) const WORDS: usize = std::mem::size_of::<Self>() / 4;
    /// 声明贴图语义；资源缺失的默认纹理/诊断仍由绑定缓存负责。
    pub(in crate::canvas_wgpu::scene) fn from_inline(
        surface: &RenderMaterialSurface,
        textures: &crate::production::RenderMaterialTextures,
    ) -> Self {
        let mut parameters = Self::from(surface);
        parameters.transmission[2] = f32::from(
            surface.transmission.is_some()
                || surface.volume.is_some()
                || textures.transmission.is_some()
                || textures.volume.is_some(),
        );
        parameters.transmission[3] = f32::from(super::super::glass::potentially_transmitting(
            surface, textures,
        ));
        parameters.anisotropy[3] = f32::from(
            u8::from(surface.anisotropy.is_some() || textures.anisotropy.is_some())
                | (u8::from(surface.sheen.is_some() || textures.sheen.is_some()) << 1),
        );
        parameters.flags[2] = f32::from(textures.normal.is_some());
        parameters.optics[1] =
            f32::from(surface.declares_specular_extension() || textures.specular.is_some());
        parameters.coat[3] = f32::from(
            textures
                .clearcoat
                .as_ref()
                .is_some_and(|c| c.normal.is_some()),
        );
        parameters
    }

    // 材质槽和内联增量共用同一资格。没有原底色贴图时不能把白色占位当作满透。
    fn with_thin_diffuse(
        mut self,
        enabled: bool,
        textures: &crate::production::RenderMaterialTextures,
    ) -> Self {
        self.coverage[3] =
            u32::from(enabled && textures.base_color.is_some() && self.thin_eligible());
        self
    }

    fn thin_eligible(&self) -> bool {
        self.flags[0] == 0.0
            && self.flags[1] == 1.0
            && self.flags[3] == -1.0
            && self.transmission[2] == 0.0
            && self.coverage[0] == 0
    }

    pub(in crate::canvas_wgpu::scene) fn from_binding(
        binding: &crate::canvas_scene::CanvasMaterialBinding,
    ) -> Self {
        Self::from_inline(&binding.inline_surface, &binding.inline_textures)
            .with_thin_diffuse(binding.thin_diffuse_from_alpha, &binding.inline_textures)
    }

    /// 完整/稀疏上传共用预检；Blend使用独立排序/混合PSO，仍拒绝非法阈值。
    pub(in crate::canvas_wgpu::scene) fn validate(self) -> Result<(), &'static str> {
        if self.named_parameters[1] > 32
            || (self.named_parameters[1] == 0 && self.named_parameters != [0; 4])
        {
            return Err("命名参数descriptor count或空描述非法");
        }
        if self.coverage[0] > 1
            || self.coverage[3] > 1
            || (self.coverage[3] != 0 && !self.thin_eligible())
        {
            return Err("覆盖模式或双面不透明漫透标志与材质不符");
        }
        if self.coverage[0] == 1
            && (self.flags[3] < 0.0
                || self.coverage[1] != self.flags[3].to_bits()
                || self.coverage[2] != self.base_color[3].to_bits()
                || xor_asset::TextureAlphaFilter::mask_area_probability(
                    self.flags[3],
                    self.base_color[3],
                )
                .is_err())
        {
            return Err("面积覆盖只能用于同原cutoff/factor的Mask材质");
        }
        if !self.is_finite() {
            return Err("材质参数必须是有限数值");
        }
        if self.optics[2] != 0.0 && self.optics[2] != 1.0
            || (self.optics[3] != 0.0 && self.optics[3] != 1.0)
        {
            return Err("作者presence须为0/1且Lightmap presence为0/1");
        }
        if self.flags[3] < 0.0 && self.flags[3] != -1.0 && self.flags[3] != -2.0 {
            return Err("Mask alpha_cutoff必须非负");
        }
        if !(0.0..=1.0).contains(&self.coat[0]) || !(0.0..=1.0).contains(&self.coat[1]) {
            return Err("涂层factor/roughness必须在[0,1]");
        }
        if !(0.0..=1.0).contains(&self.specular[3]) || self.specular[..3].iter().any(|v| *v < 0.0) {
            return Err("高光factor须在[0,1]且color非负");
        }
        if xor_asset::validate_material_ior(self.optics[0]).is_err() {
            return Err("材质IOR必须有限且为0或至少1");
        }
        if self.flags[0] > 0.5 && self.optics[1] != 0.0 {
            return Err("unlit不能同时声明高光或IOR扩展");
        }
        if !(0.0..=1.0).contains(&self.transmission[0])
            || self.transmission[1] < 0.
            || self.attenuation[3] < 0.
            || self.attenuation[..3]
                .iter()
                .any(|v| !(0.0..=1.0).contains(v))
        {
            return Err("透射factor、厚度或体积衰减参数不合法");
        }
        if self.flags[0] > 0.5 && self.transmission[2] != 0. {
            return Err("unlit不能同时声明透射或体积");
        }
        if self.optics[3] == 1.0
            && (self.lightmap_atlas[..2].iter().any(|v| *v <= 0.0)
                || (0..2).any(|i| {
                    self.lightmap_atlas[i + 2] < 0.0
                        || self.lightmap_atlas[i] + self.lightmap_atlas[i + 2] > 1.0
                }))
        {
            return Err("Lightmap atlas须为原manifest的正尺度有界rect");
        }
        self.validate_surface_layers()?;
        Ok(())
    }

    pub(in crate::canvas_wgpu::scene) fn signature(self) -> [u32; Self::WORDS] {
        bytemuck::cast::<Self, [u32; Self::WORDS]>(self)
    }

    pub(in crate::canvas_wgpu::scene) fn is_finite(self) -> bool {
        bytemuck::cast::<Self, [f32; Self::WORDS]>(self)[..48]
            .iter()
            .all(|value| value.is_finite())
    }
}

#[cfg(test)]
#[path = "parameters/surface_layer_tests.rs"]
mod surface_layer_tests;
#[path = "parameters/surface_layers.rs"]
mod surface_layers;
