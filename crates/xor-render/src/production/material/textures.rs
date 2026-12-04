//! 原十二槽后追加各向异性/Sheen三槽；唯一借用目录和独立作者采样合同。
use super::{MaterialTextureCoordinates, MaterialTextureSamplers, RenderMaterialValidationError};

#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RenderMaterialTextures {
    pub base_color: Option<String>,
    pub normal: Option<String>,
    pub metallic_roughness: Option<String>,
    pub occlusion: Option<String>,
    pub emissive: Option<String>,
    #[serde(default, skip_serializing_if = "MaterialTextureSamplers::is_empty")]
    pub samplers: MaterialTextureSamplers,
    /// 每槽独立UV；None继承，Some(default)显式重置。
    #[serde(default, skip_serializing_if = "MaterialTextureCoordinates::is_empty")]
    pub coordinates: MaterialTextureCoordinates,
    /// 三个涂层槽保独立 sampler/UV；None保持旧五槽序列化。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clearcoat: Option<xor_asset::MaterialClearcoatTextures>,
    /// factor.A线性数据、color.RGB sRGB，独立两槽采样与坐标；旧None不增加资源。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub specular: Option<xor_asset::MaterialSpecularTextures>,
    /// R线性透射和G线性厚度保独立UV/sampler，图片身份仍是同一recipe。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transmission: Option<xor_asset::MaterialTransmissionTextures>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub volume: Option<xor_asset::MaterialVolumeTextures>,
    /// 三个新槽追加原十二槽；每槽保持实际独立UV与sampler。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anisotropy: Option<xor_asset::MaterialAnisotropyTextures>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sheen: Option<xor_asset::MaterialSheenTextures>,
}

impl RenderMaterialTextures {
    /// 色彩槽允许零或镜像scale；法线退化由实际Shader明确回到几何N。
    /// 只检查真实有纹理的槽；没有图片的作者变换保留但不构成几何需求。
    pub fn used_uv1(&self) -> bool {
        self.surface_layers_used_uv1()
            || [
                &self.base_color,
                &self.normal,
                &self.metallic_roughness,
                &self.occlusion,
                &self.emissive,
            ]
            .into_iter()
            .zip(self.coordinates.resolved())
            .any(|(name, uv)| name.is_some() && uv.tex_coord == 1)
            || self.clearcoat.as_ref().is_some_and(|c| {
                [&c.factor, &c.roughness, &c.normal]
                    .into_iter()
                    .zip(c.coordinates.resolved())
                    .any(|(name, uv)| name.is_some() && uv.tex_coord == 1)
            })
            || self.specular.as_ref().is_some_and(|s| {
                [&s.factor, &s.color]
                    .into_iter()
                    .zip(s.coordinates.resolved())
                    .any(|(name, uv)| name.is_some() && uv.tex_coord == 1)
            })
            || self
                .transmission
                .as_ref()
                .is_some_and(|t| t.factor.is_some() && t.coordinates.resolved()[0].tex_coord == 1)
            || self.volume.as_ref().is_some_and(|v| {
                v.thickness.is_some() && v.coordinates.resolved()[0].tex_coord == 1
            })
    }
    pub fn validate_coordinates(&self) -> Result<(), RenderMaterialValidationError> {
        self.validate_surface_layer_coordinates()?;
        self.coordinates
            .validate()
            .map_err(|_| RenderMaterialValidationError::InvalidTextureCoordinates)?;
        if let Some(coat) = &self.clearcoat {
            coat.validate()
                .map_err(|_| RenderMaterialValidationError::InvalidClearcoat)?;
        }
        if let Some(specular) = &self.specular {
            specular
                .validate()
                .map_err(|_| RenderMaterialValidationError::InvalidSpecular)?;
        }
        if let Some(t) = &self.transmission {
            t.validate()
                .map_err(|_| RenderMaterialValidationError::InvalidTransmission)?;
        }
        if let Some(v) = &self.volume {
            v.validate()
                .map_err(|_| RenderMaterialValidationError::InvalidVolume)?;
        }
        Ok(())
    }
}

impl RenderMaterialTextures {
    /// 借用真实作者槽名：原十二槽顺序不变，再接各向异性、Sheen色/roughness，不复制字符串。
    pub fn texture_name_slots(&self) -> [Option<&str>; 15] {
        let c = self.clearcoat.as_ref();
        let s = self.specular.as_ref();
        let t = self.transmission.as_ref();
        let v = self.volume.as_ref();
        let a = self.anisotropy.as_ref();
        let h = self.sheen.as_ref();
        [
            self.base_color.as_deref(),
            self.normal.as_deref(),
            self.metallic_roughness.as_deref(),
            self.occlusion.as_deref(),
            self.emissive.as_deref(),
            c.and_then(|c| c.factor.as_deref()),
            c.and_then(|c| c.roughness.as_deref()),
            c.and_then(|c| c.normal.as_deref()),
            s.and_then(|s| s.factor.as_deref()),
            s.and_then(|s| s.color.as_deref()),
            t.and_then(|t| t.factor.as_deref()),
            v.and_then(|v| v.thickness.as_deref()),
            a.and_then(|a| a.texture.as_deref()),
            h.and_then(|h| h.color.as_deref()),
            h.and_then(|h| h.roughness.as_deref()),
        ]
    }
    /// 实际15槽坐标唯一序列；图Sample缺显式UV时仍消费此作者描述。
    pub fn texture_coordinate_slots(&self) -> [xor_asset::TextureUvTransform; 15] {
        let base = self.coordinates.resolved();
        let coat = self
            .clearcoat
            .as_ref()
            .map(|c| c.coordinates.resolved())
            .unwrap_or_default();
        let specular = self
            .specular
            .as_ref()
            .map(|s| s.coordinates.resolved())
            .unwrap_or_default();
        let transmission = self
            .transmission
            .as_ref()
            .map(|t| t.coordinates.resolved()[0])
            .unwrap_or_default();
        let volume = self
            .volume
            .as_ref()
            .map(|v| v.coordinates.resolved()[0])
            .unwrap_or_default();
        let anisotropy = self
            .anisotropy
            .as_ref()
            .map(|a| a.coordinates.resolved()[0])
            .unwrap_or_default();
        let sheen = self
            .sheen
            .as_ref()
            .map(|s| s.coordinates.resolved())
            .unwrap_or_default();
        [
            base[0],
            base[1],
            base[2],
            base[3],
            base[4],
            coat[0],
            coat[1],
            coat[2],
            specular[0],
            specular[1],
            transmission,
            volume,
            anisotropy,
            sheen[0],
            sheen[1],
        ]
    }
    /// 冷依赖、银行与产品闭包复用同一槽目录；不按当前因子丢弃 dormant 作者图。
    pub fn texture_keys(&self) -> impl Iterator<Item = &str> {
        self.texture_name_slots().into_iter().flatten()
    }
}
