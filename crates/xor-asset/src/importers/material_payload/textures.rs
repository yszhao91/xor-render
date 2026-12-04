//! 五槽/涂层/高光/玻璃的依赖及三用途表，仅一个语义权威。
use super::*;
impl MaterialTexturePayload {
    pub fn dependencies(&self) -> impl Iterator<Item = &str> {
        [
            self.base_color.as_deref(),
            self.normal.as_deref(),
            self.metallic_roughness.as_deref(),
            self.occlusion.as_deref(),
            self.emissive.as_deref(),
        ]
        .into_iter()
        .flatten()
        .chain(
            self.clearcoat
                .iter()
                .flat_map(crate::MaterialClearcoatTextures::dependencies),
        )
        .chain(
            self.specular
                .iter()
                .flat_map(crate::MaterialSpecularTextures::dependencies),
        )
        .chain(
            self.transmission
                .iter()
                .flat_map(crate::MaterialTransmissionTextures::dependencies),
        )
        .chain(
            self.volume
                .iter()
                .flat_map(crate::MaterialVolumeTextures::dependencies),
        )
        .chain(
            self.anisotropy
                .iter()
                .flat_map(crate::MaterialAnisotropyTextures::dependencies),
        )
        .chain(
            self.sheen
                .iter()
                .flat_map(crate::MaterialSheenTextures::dependencies),
        )
    }
    /// 所有实际槽的唯一请求配方表；normal的源Y由作者规范options另行解析。
    pub fn role_dependencies(
        &self,
        base_color_recipe: crate::TextureMipRecipe,
    ) -> impl Iterator<Item = (&str, crate::TextureMipRecipe)> {
        use crate::{TextureAlphaFilter as A, TextureMipRecipe as R, TextureNormalY as Y};
        let color = R::Color {
            alpha: A::Independent,
        };
        let normal = R::TangentNormal {
            source_y: Y::Positive,
        };
        [
            (self.base_color.as_deref(), base_color_recipe),
            (self.normal.as_deref(), normal),
            (self.metallic_roughness.as_deref(), R::LinearData),
            (self.occlusion.as_deref(), R::LinearData),
            (self.emissive.as_deref(), color),
        ]
        .into_iter()
        .filter_map(|(k, r)| k.map(|k| (k, r)))
        .chain(self.clearcoat.iter().flat_map(move |c| {
            [
                (c.factor.as_deref(), R::LinearData),
                (c.roughness.as_deref(), R::LinearData),
                (c.normal.as_deref(), normal),
            ]
            .into_iter()
            .filter_map(|(k, r)| k.map(|k| (k, r)))
        }))
        .chain(self.specular.iter().flat_map(move |s| {
            [
                (s.factor.as_deref(), R::LinearData),
                (s.color.as_deref(), color),
            ]
            .into_iter()
            .filter_map(|(k, r)| k.map(|k| (k, r)))
        }))
        .chain(
            self.transmission
                .iter()
                .filter_map(|t| t.factor.as_deref().map(|k| (k, R::LinearData))),
        )
        .chain(
            self.volume
                .iter()
                .filter_map(|v| v.thickness.as_deref().map(|k| (k, R::LinearData))),
        )
        .chain(
            self.anisotropy
                .iter()
                .filter_map(|v| v.texture.as_deref().map(|k| (k, R::LinearData))),
        )
        .chain(self.sheen.iter().flat_map(move |v| {
            [
                (v.color.as_deref(), color),
                (v.roughness.as_deref(), R::LinearData),
            ]
            .into_iter()
            .filter_map(|(k, r)| k.map(|k| (k, r)))
        }))
    }
}
