//! 公共数据容器只转换位置；其余局部几何、材质与显示语义逐字段保留。
use crate::canvas_scene::{CanvasSceneCamera, CanvasSceneLight, CanvasSceneObject};

impl<C> CanvasSceneObject<C> {
    /// 提供新的权威位置与世界拾取轨迹；旧 position/pick_path 不再并存为第二套坐标。
    pub fn with_coordinates<N>(
        self,
        position: [N; 3],
        pick_path: Vec<[N; 3]>,
    ) -> CanvasSceneObject<N> {
        CanvasSceneObject {
            id: self.id,
            layers: self.layers,
            lighting_layers: self.lighting_layers,
            shape: self.shape,
            mesh_asset: self.mesh_asset,
            pick_path,
            pick_triangles: self.pick_triangles,
            selectable: self.selectable,
            interaction_role: self.interaction_role,
            gizmo_basis: self.gizmo_basis,
            position,
            rotation_degrees: self.rotation_degrees,
            scale: self.scale,
            material: self.material,
            lightmap: self.lightmap,
            wind: self.wind,
            visible: self.visible,
            renderable: self.renderable,
            cast_shadows: self.cast_shadows,
            shadow_caster_policy: self.shadow_caster_policy,
            selected: self.selected,
            hovered: self.hovered,
        }
    }
}

impl<C> CanvasSceneLight<C> {
    /// 灯的位置是点，方向/range 保持原有局部向量与长度语义。
    pub fn with_position<N>(self, position: [N; 3]) -> CanvasSceneLight<N> {
        CanvasSceneLight {
            id: self.id,
            local_shadow: self.local_shadow,
            illumination_mask: self.illumination_mask,
            shadow_caster_mask: self.shadow_caster_mask,
            kind: self.kind,
            position,
            direction: self.direction,
            color: self.color,
            intensity: self.intensity,
            range: self.range,
            spot_outer_angle_degrees: self.spot_outer_angle_degrees,
            headlight: self.headlight,
            enabled: self.enabled,
        }
    }
}

impl<C> CanvasSceneCamera<C> {
    /// 相机 eye/target 同为点；up、旋转和投影不是世界位置。
    pub fn with_coordinates<N>(
        self,
        position: [N; 3],
        target: Option<[N; 3]>,
    ) -> CanvasSceneCamera<N> {
        CanvasSceneCamera {
            position,
            target,
            cull_mask: self.cull_mask,
            rotation_degrees: self.rotation_degrees,
            up: self.up,
            projection: self.projection,
        }
    }
}
