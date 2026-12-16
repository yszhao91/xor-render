//! 12个真实引用和标量bits投影；不重排原五槽。
use super::*;
impl Material {
    pub fn texture_references(&self) -> impl Iterator<Item = &ModelTextureReference> {
        self.textures
            .iter()
            .flatten()
            .chain(
                self.clearcoat
                    .iter()
                    .flat_map(|c| c.textures.iter().flatten()),
            )
            .chain(
                self.specular
                    .iter()
                    .flat_map(|s| s.textures.iter().flatten()),
            )
            .chain(self.transmission.iter().filter_map(|v| v.texture.as_ref()))
            .chain(self.volume.iter().filter_map(|v| v.texture.as_ref()))
            .chain(self.anisotropy.iter().filter_map(|v| v.texture.as_ref()))
            .chain(self.sheen.iter().flat_map(|v| v.textures.iter().flatten()))
    }
    pub fn from_data(m: &MaterialData) -> Self {
        Self {
            name: m.name.clone(),
            anisotropy: m.anisotropy.as_ref().map(Anisotropy::from_data),
            sheen: m.sheen.as_ref().map(Sheen::from_data),
            source_index: m.source_index,
            clearcoat: m.clearcoat.as_ref().map(Clearcoat::from_data),
            ior: m.ior.map(f32::to_bits),
            specular: m.specular.as_ref().map(Specular::from_data),
            transmission: m.transmission.as_ref().map(Transmission::from_data),
            volume: m.volume.as_ref().map(Volume::from_data),
            textures: [
                m.base_color_texture,
                m.metallic_roughness_texture,
                m.normal_texture,
                m.occlusion_texture,
                m.emissive_texture,
            ],
            emissive_strength: m.emissive_strength.map(f32::to_bits),
            factors: [
                m.base_color_factor[0],
                m.base_color_factor[1],
                m.base_color_factor[2],
                m.base_color_factor[3],
                m.metallic_factor,
                m.roughness_factor,
                m.emissive_factor[0],
                m.emissive_factor[1],
                m.emissive_factor[2],
                m.alpha_cutoff,
                m.normal_scale,
                m.occlusion_strength,
            ]
            .map(f32::to_bits),
            double_sided: m.double_sided,
            alpha_mode: m.alpha_mode,
        }
    }
    pub fn into_data(self) -> MaterialData {
        let f = self.factors.map(f32::from_bits);
        MaterialData {
            name: self.name,
            anisotropy: self.anisotropy.map(Anisotropy::into_data),
            sheen: self.sheen.map(Sheen::into_data),
            source_index: self.source_index,
            clearcoat: self.clearcoat.map(Clearcoat::into_data),
            ior: self.ior.map(f32::from_bits),
            specular: self.specular.map(Specular::into_data),
            transmission: self.transmission.map(Transmission::into_data),
            volume: self.volume.map(Volume::into_data),
            base_color_texture: self.textures[0],
            metallic_roughness_texture: self.textures[1],
            normal_texture: self.textures[2],
            occlusion_texture: self.textures[3],
            emissive_texture: self.textures[4],
            base_color_factor: [f[0], f[1], f[2], f[3]],
            metallic_factor: f[4],
            roughness_factor: f[5],
            emissive_strength: self.emissive_strength.map(f32::from_bits),
            emissive_factor: [f[6], f[7], f[8]],
            alpha_cutoff: f[9],
            normal_scale: f[10],
            occlusion_strength: f[11],
            double_sided: self.double_sided,
            alpha_mode: self.alpha_mode,
        }
    }
}
