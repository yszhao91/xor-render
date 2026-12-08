//! 材质实验的作者数据装配；复用原BSDF/纹理/网格，不实现数值或着色算法。
#[path = "material_geometry.rs"]
mod geometry;
#[cfg(test)]
#[path = "material_board_tests.rs"]
mod tests;
use xor_render::{
    canvas_scene::{CanvasSceneObject, CanvasSceneShape, CanvasSceneSnapshot},
    production::{
        RenderAssetSnapshot, RenderMaterialAsset, RenderMaterialSurface, RenderMaterialTextures,
    },
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Board {
    Matrix,
    Normal,
    Coat,
    Transmission,
}
impl Board {
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "material-matrix" => Some(Self::Matrix),
            "material-normal" => Some(Self::Normal),
            "material-coat" => Some(Self::Coat),
            "material-transmission" => Some(Self::Transmission),
            _ => None,
        }
    }
    pub fn center_y(self) -> f32 {
        if self == Self::Matrix { 4.175 } else { 2.25 }
    }
    pub fn bind(
        self,
        disabled: bool,
        scene: &mut CanvasSceneSnapshot,
        assets: &mut RenderAssetSnapshot,
        model: Option<&RenderAssetSnapshot>,
    ) -> Result<(), String> {
        let normal = if self == Self::Normal {
            let source = model.ok_or("法线测试需要原ToyCar载荷，不能以无纹理球冒充")?;
            let material = source
                .materials
                .iter()
                .find(|m| m.textures.normal.is_some())
                .ok_or("来源没有法线槽")?;
            let key = material.textures.normal.as_ref().expect("已核法线槽");
            let texture = source
                .textures
                .iter()
                .find(|t| &t.key == key)
                .ok_or("法线槽没有原纹理")?;
            Some((texture.clone(), material.textures.clone()))
        } else {
            None
        };
        let environments = assets.environments.clone();
        *assets = RenderAssetSnapshot {
            environments,
            meshes: vec![geometry::sphere()],
            ..Default::default()
        };
        if let Some((texture, _)) = &normal {
            assets.textures.push(texture.clone());
        }
        scene.objects.clear();
        let count = if self == Self::Matrix { 36 } else { 6 };
        for index in 0..count {
            let (row, col) = if self == Self::Matrix {
                (index / 6, index % 6)
            } else {
                (index / 3, index % 3)
            };
            let mut surface = RenderMaterialSurface {
                base_color: [0.55, 0.22, 0.065, 1.0],
                roughness: 0.3,
                ..Default::default()
            };
            let mut textures = RenderMaterialTextures::default();
            let label = match self {
                Self::Matrix => {
                    surface.metallic = row as f32 / 5.;
                    surface.roughness = col as f32 / 5.;
                    format!(
                        "金属度{:.1} / 粗糙度{:.1}",
                        surface.metallic, surface.roughness
                    )
                }
                Self::Coat => {
                    surface.roughness = [0.15, 0.45, 0.8][col];
                    surface.clearcoat = Some(xor_asset::ClearcoatParameters {
                        factor: if row == 0 || disabled { 0. } else { 1. },
                        roughness: 0.08,
                        ..Default::default()
                    });
                    format!(
                        "涂层{} / 基底粗糙度{}",
                        surface.clearcoat.expect("已赋涂层").factor,
                        surface.roughness
                    )
                }
                Self::Transmission => {
                    surface.base_color = [0.9, 0.96, 1.0, 1.0];
                    surface.roughness = [0.05, 0.2, 0.45][col];
                    surface.ior = Some(1.5);
                    surface.transmission = Some(xor_asset::TransmissionParameters {
                        factor: if row == 0 || disabled { 0. } else { 1. },
                    });
                    format!(
                        "透射{} / 粗糙度{}",
                        surface.transmission.expect("已赋透射").factor,
                        surface.roughness
                    )
                }
                Self::Normal => {
                    surface.base_color = [0.28, 0.38, 0.52, 1.0];
                    surface.roughness = 0.35;
                    surface.normal_scale = if row == 0 || disabled {
                        0.
                    } else {
                        [0.5, 1.0, 2.0][col]
                    };
                    let (_, source) = normal.as_ref().expect("已核法线源");
                    textures.normal = source.normal.clone();
                    textures.coordinates = source.coordinates;
                    textures.samplers = source.samplers;
                    format!("法线强度{}", surface.normal_scale)
                }
            };
            let key = format!("material-board-{self:?}-{index}");
            assets.materials.push(RenderMaterialAsset {
                key: key.clone(),
                revision: if disabled { 2 } else { 1 },
                label,
                surface,
                textures,
                program: None,
                named_parameters: Default::default(),
            });
            let mut object = CanvasSceneObject::new(key.clone(), CanvasSceneShape::Sphere);
            object.mesh_asset = Some("material-board-sphere".into());
            object.scale = if self == Self::Matrix {
                [0.5; 3]
            } else {
                [0.72; 3]
            };
            object.position = if self == Self::Matrix {
                [(col as f32 - 2.5) * 1.35, 7.55 - row as f32 * 1.35, 0.]
            } else {
                [(col as f32 - 1.) * 2.2, 3.4 - row as f32 * 2.3, 0.]
            };
            object.material.use_inline = false;
            object.material.slots = vec![key];
            scene.objects.push(object);
        }
        let mut floor = CanvasSceneObject::new("generated-floor", CanvasSceneShape::Plane);
        floor.scale = [8., 1., 8.];
        floor.material.inline_surface.base_color = [0.075, 0.085, 0.1, 1.];
        floor.material.inline_surface.roughness = 0.9;
        scene.objects.push(floor);
        // 透射对照保留真实背景几何，不能只靠Alpha混合假装光学透射。
        if self == Self::Transmission {
            for i in 0..9 {
                let mut tile = CanvasSceneObject::new(
                    format!("transmission-background-{i}"),
                    CanvasSceneShape::Cube,
                );
                tile.position = [(i as f32 - 4.) * 1.1, 2.25, -1.6];
                tile.scale = [0.55, 2.5, 0.1];
                tile.material.inline_surface.base_color = if i % 2 == 0 {
                    [0.04, 0.11, 0.28, 1.]
                } else {
                    [0.85, 0.72, 0.24, 1.]
                };
                tile.material.inline_surface.unlit = true;
                scene.objects.push(tile);
            }
        }
        xor_render::production::validate_render_scene_assets(scene, assets)
            .map_err(|e| e.to_string())
    }
}
