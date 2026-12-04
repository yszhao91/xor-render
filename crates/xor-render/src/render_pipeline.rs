/// 渲染管线集成
///
/// 整合 RenderGraph、MaterialSystem、MeshRenderer、Camera、Light 等组件
use crate::{
    Camera, Light, MaterialSystem, MeshRenderer, PassId, RenderGraph, Renderable, ResourceDesc,
    ResourceId, ResourceType,
};
use std::collections::HashMap;
use xor_base::{XorError, XorResult};

/// 渲染管线
pub struct RenderPipeline {
    /// 渲染图
    render_graph: RenderGraph,
    /// 材质系统
    material_system: MaterialSystem,
    /// 网格渲染器
    mesh_renderer: MeshRenderer,
    /// 主相机
    camera: Option<Camera>,
    /// 光源列表
    lights: Vec<Light>,
    /// 渲染目标资源
    render_targets: HashMap<String, ResourceId>,
}

impl RenderPipeline {
    /// 创建渲染管线
    pub fn new() -> Self {
        Self {
            render_graph: RenderGraph::new(),
            material_system: MaterialSystem::new(),
            mesh_renderer: MeshRenderer::new(),
            camera: None,
            lights: Vec::new(),
            render_targets: HashMap::new(),
        }
    }

    /// 设置主相机
    pub fn set_camera(&mut self, camera: Camera) {
        self.camera = Some(camera);
    }

    /// 获取主相机
    pub fn camera(&self) -> Option<&Camera> {
        self.camera.as_ref()
    }

    /// 获取主相机（可变）
    pub fn camera_mut(&mut self) -> Option<&mut Camera> {
        self.camera.as_mut()
    }

    /// 添加光源
    pub fn add_light(&mut self, light: Light) {
        self.lights.push(light);
    }

    /// 移除光源
    pub fn remove_light(&mut self, index: usize) -> Option<Light> {
        if index < self.lights.len() {
            Some(self.lights.remove(index))
        } else {
            None
        }
    }

    /// 获取所有光源
    pub fn lights(&self) -> &[Light] {
        &self.lights
    }

    /// 清空所有光源
    pub fn clear_lights(&mut self) {
        self.lights.clear();
    }

    /// 获取渲染图
    pub fn render_graph(&self) -> &RenderGraph {
        &self.render_graph
    }

    /// 获取渲染图（可变）
    pub fn render_graph_mut(&mut self) -> &mut RenderGraph {
        &mut self.render_graph
    }

    /// 获取材质系统
    pub fn material_system(&self) -> &MaterialSystem {
        &self.material_system
    }

    /// 获取材质系统（可变）
    pub fn material_system_mut(&mut self) -> &mut MaterialSystem {
        &mut self.material_system
    }

    /// 获取网格渲染器
    pub fn mesh_renderer(&self) -> &MeshRenderer {
        &self.mesh_renderer
    }

    /// 获取网格渲染器（可变）
    pub fn mesh_renderer_mut(&mut self) -> &mut MeshRenderer {
        &mut self.mesh_renderer
    }

    /// 添加渲染目标
    pub fn add_render_target(&mut self, name: String, width: u32, height: u32) -> ResourceId {
        let resource_id = self.render_graph.create_resource(ResourceDesc {
            id: ResourceId(0), // 临时 ID，create_resource 会分配真实 ID
            name: name.clone(),
            resource_type: ResourceType::Texture,
            width: Some(width),
            height: Some(height),
            size: None,
            transient: false,
        });
        self.render_targets.insert(name, resource_id);
        resource_id
    }

    /// 获取渲染目标
    pub fn get_render_target(&self, name: &str) -> Option<ResourceId> {
        self.render_targets.get(name).copied()
    }

    /// 提交可渲染对象
    pub fn submit_renderable(&mut self, renderable: Renderable) {
        self.mesh_renderer.add_renderable(renderable);
    }

    /// 生成后端无关、已验证且顺序稳定的一帧执行计划。
    ///
    /// 真正的 GPU 编码由 wgpu 后端消费该计划；本类型不再伪装成已经提交
    /// RenderPass 的设备对象。
    pub fn prepare_frame(&mut self) -> XorResult<RenderFramePlan> {
        if self.camera.is_none() {
            return Err(XorError::message("No camera set"));
        }
        let pass_order = self.render_graph.topological_sort()?;
        self.mesh_renderer.sort_by_material();
        Ok(RenderFramePlan {
            pass_order,
            renderable_count: self.mesh_renderer.renderables().len(),
            light_count: self.lights.len(),
        })
    }

    /// 清空渲染队列
    pub fn clear_renderables(&mut self) {
        self.mesh_renderer.clear_renderables();
    }

    /// 获取渲染统计信息
    pub fn stats(&self) -> RenderPipelineStats {
        RenderPipelineStats {
            num_passes: self.render_graph.passes().count(),
            num_resources: self.render_graph.resources().count(),
            num_renderables: self.mesh_renderer.renderables().len(),
            num_lights: self.lights.len(),
            mesh_stats: self.mesh_renderer.stats(),
        }
    }
}

/// 渲染图和场景队列经过验证后交给具体图形后端的帧计划。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderFramePlan {
    pub pass_order: Vec<PassId>,
    pub renderable_count: usize,
    pub light_count: usize,
}

impl Default for RenderPipeline {
    fn default() -> Self {
        Self::new()
    }
}

/// 渲染管线统计信息
#[derive(Debug, Clone)]
pub struct RenderPipelineStats {
    /// Pass 数量
    pub num_passes: usize,
    /// 资源数量
    pub num_resources: usize,
    /// 可渲染对象数量
    pub num_renderables: usize,
    /// 光源数量
    pub num_lights: usize,
    /// 网格渲染器统计
    pub mesh_stats: crate::MeshRendererStats,
}

#[cfg(test)]
mod tests;
