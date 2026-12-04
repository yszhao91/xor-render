//! 持久实例来源、变化计划与整数政策的内部数据合同。
use super::{
    CanvasGizmoMode, CanvasMaterialBinding, CanvasSceneObject, CanvasSceneShape, SceneInstance,
};
use crate::canvas_scene::CanvasShadowCasterPolicy;
use std::{collections::HashMap, sync::Arc};

#[derive(Clone, Copy, PartialEq)]
pub(super) struct InstanceState {
    pub(super) position: [f32; 3],
    pub(super) rotation: [f32; 3],
    pub(super) scale: [f32; 3],
    pub(super) gizmo_basis: crate::canvas_scene::CanvasGizmoBasis,
    pub(super) selected: bool,
    pub(super) hovered: bool,
    pub(super) layers: u32,
    pub(super) lighting_layers: u32,
    pub(super) shadow_caster_policy: CanvasShadowCasterPolicy,
}

impl From<&CanvasSceneObject> for InstanceState {
    fn from(object: &CanvasSceneObject) -> Self {
        Self {
            position: object.position,
            rotation: object.rotation_degrees,
            scale: object.scale,
            gizmo_basis: object.gizmo_basis,
            selected: object.selected,
            hovered: object.hovered,
            layers: object.layers.bits(),
            lighting_layers: object.lighting_layers.bits(),
            shadow_caster_policy: object.shadow_caster_policy,
        }
    }
}

pub(super) struct InstanceRecord {
    pub(super) native_inline: bool,
    pub(super) interaction_role: crate::canvas_scene::CanvasInteractionRole,
    pub(super) id: Arc<str>,
    pub(super) shape: CanvasSceneShape,
    pub(super) mesh_asset: Option<String>,
    pub(super) lightmap: Option<crate::canvas_scene::CanvasLightmapBinding>,
    pub(super) wind: Option<crate::canvas_scene::CanvasWindParameters>,
    pub(super) material: CanvasMaterialBinding,
    pub(super) visible: bool,
    pub(super) renderable: bool,
    pub(super) casts_shadow: bool,
    pub(super) state: InstanceState,
    pub(super) slots: Vec<u32>,
    pub(super) gizmo_slots: Vec<u32>,
    pub(super) inline_slots: Vec<u32>,
    pub(super) lod_eligibility_tracked: bool,
}

/// TRS缩放符号奇偶，无乘积溢出；无效数值由原验证层拒绝。
pub(super) fn mirrored_scale(scale: [f32; 3]) -> bool {
    scale
        .into_iter()
        .fold(false, |parity, v| parity ^ (v < 0.0))
}

#[derive(Default)]
pub(in crate::canvas_wgpu::scene) struct PersistentInstances {
    // 只在本结构版本内有效，不序列化，不替代业务/GPU身份。
    pub(super) records: Vec<InstanceRecord>,
    pub(super) identities: HashMap<Arc<str>, usize>,
    pub(super) source_records: Vec<usize>,
    pub(super) cached_capacity_bytes: u64,
    pub(super) shadow_caster_opt_in_count: usize,
    pub(super) gizmo_mode: CanvasGizmoMode,
    pub(super) valid: bool,
}

pub(in crate::canvas_wgpu::scene) struct InstanceChanges {
    pub(super) source_records: Option<Vec<usize>>,
    pub(super) shadow_caster_opt_in_count: usize,
    pub(in crate::canvas_wgpu::scene) metadata: Vec<super::super::gpu_scene::ObjectMetaWrite>,
    pub(in crate::canvas_wgpu::scene) has_pose_changes: bool,
    /// 同次稀疏收集记录表面/照明语义变化；TRS不使全帧颜色历史失效。
    pub(in crate::canvas_wgpu::scene) has_shading_changes: bool,
    pub(in crate::canvas_wgpu::scene) sources_remapped: bool,
    pub(super) states: Vec<(usize, InstanceState)>,
    pub(super) surfaces: Vec<(usize, crate::production::RenderMaterialSurface)>,
    pub(in crate::canvas_wgpu::scene) writes: Vec<(u32, SceneInstance)>,
    pub(in crate::canvas_wgpu::scene) materials:
        Vec<(u32, super::super::materials::MaterialParameters)>,
    /// 来源索引与写记录索引；矩阵只存于writes，不重复复制64B世界变换。
    pub(in crate::canvas_wgpu::scene) transforms: Vec<(usize, usize)>,
}

impl InstanceChanges {
    /// 按来源顺序借用同一计划中的矩阵；排序重排已同步修正写记录索引。
    pub(in crate::canvas_wgpu::scene) fn prepared_transforms(
        &self,
    ) -> impl Iterator<Item = (usize, [[f32; 4]; 4])> + Clone + '_ {
        self.transforms
            .iter()
            .map(|(source, write)| (*source, self.writes[*write].1.model))
    }
}
