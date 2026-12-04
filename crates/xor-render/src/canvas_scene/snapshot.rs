//! 可原子替换的渲染快照与变化分类。
use super::{CanvasSceneCamera, CanvasSceneLight, CanvasSceneObject};

/// 可原子替换的 Canvas 场景快照。
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(bound(deserialize = "Coordinate: serde::Deserialize<'de>"))]
pub struct CanvasSceneSnapshot<Coordinate = f32> {
    pub objects: Vec<CanvasSceneObject<Coordinate>>,
    /// 原Actor的heightfield绑定；空目录保持所有旧场景字节。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub terrain_bindings: Vec<super::CanvasTerrainBinding>,
    /// GPU粒子目录；空缺省不建立任何粒子资源。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub particle_emitters: Vec<super::CanvasParticleEmitter<Coordinate>>,
    /// 作者静态代理森林；空目录保持旧场景，代理和原件都由原资产目录驻留。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hlod_groups: Vec<super::CanvasHlodGroup>,
    /// 老场景默认Preview；环境更新有独立增量路径。
    #[serde(default)]
    pub environment: super::CanvasSceneEnvironment,
    /// 指定HDR反射探针；旧场景无目录，关闭声明也须保真。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reflection_probes: Vec<super::CanvasSceneReflectionProbe<Coordinate>>,
    pub lights: Vec<CanvasSceneLight<Coordinate>>,
    pub camera: Option<CanvasSceneCamera<Coordinate>>,
}

/// 两个 Canvas 场景快照之间对 GPU 资源有意义的变化。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CanvasSceneChanges {
    pub mesh: bool,
    pub lighting: bool,
    pub camera: bool,
    pub environment: bool,
}

impl CanvasSceneSnapshot {
    /// 分类场景变化，避免把拾取元数据变化升级为 GPU 网格重建。
    pub fn changes_to(&self, next: &Self) -> CanvasSceneChanges {
        CanvasSceneChanges {
            mesh: self.terrain_bindings != next.terrain_bindings
                || self.hlod_groups != next.hlod_groups
                || self.objects.len() != next.objects.len()
                || self
                    .objects
                    .iter()
                    .zip(&next.objects)
                    .any(|(current, next)| !current.same_render_state(next)),
            lighting: self.lights != next.lights,
            camera: self.camera != next.camera,
            environment: self.environment != next.environment
                || self.reflection_probes != next.reflection_probes,
        }
    }
}

impl CanvasSceneObject {
    fn same_render_state(&self, other: &Self) -> bool {
        self.id == other.id
            && self.layers == other.layers
            && self.lighting_layers == other.lighting_layers
            && self.shape == other.shape
            && self.mesh_asset == other.mesh_asset
            && self.position == other.position
            && self.rotation_degrees == other.rotation_degrees
            && self.scale == other.scale
            && self.material == other.material
            && self.lightmap == other.lightmap
            && self.wind == other.wind
            && self.visible == other.visible
            && self.renderable == other.renderable
            && self.cast_shadows == other.cast_shadows
            && self.shadow_caster_policy == other.shadow_caster_policy
            && self.selected == other.selected
            && self.hovered == other.hovered
    }
}
