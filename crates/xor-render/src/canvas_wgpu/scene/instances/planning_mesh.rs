//! 实例计划只借当前唯一材质权威；Storage提交后的冷装配数组不再是数据来源。
use super::super::{
    instance_buffers::InstanceBuffers, materials::MaterialParameters, mesh::SceneMesh,
};

#[derive(Clone, Copy)]
pub(in crate::canvas_wgpu::scene) struct PlanningMesh<'a> {
    pub(super) mesh: &'a SceneMesh,
    buffers: Option<&'a InstanceBuffers>,
}

impl PlanningMesh<'_> {
    pub(super) fn material_parameters_for_draw(self, draw: u32) -> Option<MaterialParameters> {
        if let Some(buffers @ InstanceBuffers::SceneTables(_)) = self.buffers {
            // 对象引用与COW参数槽在原GpuSceneTables内一起提交；不能回退到旧装配索引。
            return buffers.material_parameters_for_draw(draw);
        }
        let slot = *self.mesh.instance_materials.get(draw as usize)? as usize;
        self.mesh.material_parameters.get(slot).copied()
    }
}

impl<'a> From<(&'a SceneMesh, &'a InstanceBuffers)> for PlanningMesh<'a> {
    fn from((mesh, buffers): (&'a SceneMesh, &'a InstanceBuffers)) -> Self {
        Self {
            mesh,
            buffers: Some(buffers),
        }
    }
}

/// 冷装配CPU合同没有GPU表；沿实际完整mesh读取，缺行仍交回原Full路径。
impl<'a> From<&'a SceneMesh> for PlanningMesh<'a> {
    fn from(mesh: &'a SceneMesh) -> Self {
        Self {
            mesh,
            buffers: None,
        }
    }
}
