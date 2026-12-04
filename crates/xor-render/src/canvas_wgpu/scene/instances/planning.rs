//! 变化对象验证和脏绘制记录计划；不修改持久状态。
#[cfg(test)]
use super::super::mesh::SceneMesh;
use super::*;

impl PersistentInstances {
    /// 当前快照兼容入口仍扫描 O(N) 元数据，但仅为脏对象计算矩阵与产生上传。
    /// 后续宿主迁移到显式 Delta 时，可直接用对象 ID 查找槽位。
    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene) fn plan(
        &self,
        scene: &CanvasSceneSnapshot,
        gizmo_mode: CanvasGizmoMode,
    ) -> Option<InstanceChanges> {
        self.plan_full_impl(scene, gizmo_mode, None)
    }
    /// 兼容完整快照复用当前实例，层-only不重算TRS或法线逆矩阵。
    pub(in crate::canvas_wgpu::scene) fn plan_with_mesh<'a>(
        &self,
        scene: &CanvasSceneSnapshot,
        gizmo_mode: CanvasGizmoMode,
        mesh: impl Into<PlanningMesh<'a>>,
    ) -> Option<InstanceChanges> {
        self.plan_full_impl(scene, gizmo_mode, Some(mesh.into()))
    }
    fn plan_full_impl(
        &self,
        scene: &CanvasSceneSnapshot,
        gizmo_mode: CanvasGizmoMode,
        mesh: Option<PlanningMesh<'_>>,
    ) -> Option<InstanceChanges> {
        if !self.valid || self.gizmo_mode != gizmo_mode || self.records.len() != scene.objects.len()
        {
            return None;
        }
        let mut seen = HashSet::with_capacity(scene.objects.len());
        if scene
            .objects
            .iter()
            .any(|object| !seen.insert(object.id.as_str()))
        {
            return None;
        }
        self.collect_changes::<false>(
            scene
                .objects
                .iter()
                .enumerate()
                .map(|(index, object)| (index, Some(object))),
            gizmo_mode,
            false,
            true,
            mesh,
        )
    }

    /// Delta 已由宿主原子验证且按对象索引去重；这里只处理 k 个对象。
    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene) fn plan_delta(
        &self,
        scene: &CanvasSceneSnapshot,
        indices: &[usize],
        gizmo_mode: CanvasGizmoMode,
        numeric_material: bool,
    ) -> Option<InstanceChanges> {
        self.plan_delta_impl::<true>(scene, indices, gizmo_mode, numeric_material, None)
    }

    /// 复用同一版本的绘制实例，平移/交互不重新计算旋转和法线逆矩阵。
    pub(in crate::canvas_wgpu::scene) fn plan_delta_with_mesh<'a>(
        &self,
        scene: &CanvasSceneSnapshot,
        indices: &[usize],
        gizmo_mode: CanvasGizmoMode,
        numeric_material: bool,
        mesh: impl Into<PlanningMesh<'a>>,
    ) -> Option<InstanceChanges> {
        self.plan_delta_impl::<true>(
            scene,
            indices,
            gizmo_mode,
            numeric_material,
            Some(mesh.into()),
        )
    }

    /// 仅测试消融k预留；产品入口固定采用生产实现，不增加配置或公共API。
    #[cfg(test)]
    pub(super) fn plan_delta_unreserved(
        &self,
        scene: &CanvasSceneSnapshot,
        indices: &[usize],
        mesh: &SceneMesh,
    ) -> Option<InstanceChanges> {
        self.plan_delta_impl::<false>(
            scene,
            indices,
            CanvasGizmoMode::Hidden,
            true,
            Some(mesh.into()),
        )
    }

    fn plan_delta_impl<const RESERVE_DELTA: bool>(
        &self,
        scene: &CanvasSceneSnapshot,
        indices: &[usize],
        gizmo_mode: CanvasGizmoMode,
        numeric_material: bool,
        mesh: Option<PlanningMesh<'_>>,
    ) -> Option<InstanceChanges> {
        if !self.valid || self.gizmo_mode != gizmo_mode {
            return None;
        }
        self.collect_changes::<RESERVE_DELTA>(
            indices
                .iter()
                .map(|&index| (index, scene.objects.get(index))),
            gizmo_mode,
            numeric_material,
            false,
            mesh,
        )
    }
}
