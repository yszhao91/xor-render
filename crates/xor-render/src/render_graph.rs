/// Render Graph 系统
///
/// 提供基于图的渲染管线管理，支持：
/// - 自动资源管理和生命周期
/// - 渲染 Pass 依赖关系
/// - 拓扑排序和执行优化
/// - 资源别名和重用
use std::collections::HashMap;
use xor_base::XorResult;

mod access;
mod model;

pub use model::{AccessMode, PassDesc, PassId, ResourceDesc, ResourceId, ResourceType};

/// 渲染图节点
#[derive(Debug, Clone)]
struct RenderNode {
    /// Pass 描述
    pass: PassDesc,
    /// 依赖的节点
    dependencies: Vec<PassId>,
}

/// Render Graph
pub struct RenderGraph {
    /// 资源描述
    resources: HashMap<ResourceId, ResourceDesc>,
    /// 渲染节点
    nodes: HashMap<PassId, RenderNode>,
    access: access::AccessIndex,
    /// 下一个资源 ID
    next_resource_id: u64,
    /// 下一个 Pass ID
    next_pass_id: u64,
}

impl RenderGraph {
    /// 创建新的 Render Graph
    pub fn new() -> Self {
        Self {
            resources: HashMap::new(),
            nodes: HashMap::new(),
            access: access::AccessIndex::default(),
            next_resource_id: 1,
            next_pass_id: 1,
        }
    }

    /// 创建资源
    pub fn create_resource(&mut self, desc: ResourceDesc) -> ResourceId {
        let id = ResourceId::new(self.next_resource_id);
        self.next_resource_id += 1;

        let mut resource_desc = desc;
        resource_desc.id = id;
        self.access.declare(id);
        self.resources.insert(id, resource_desc);

        id
    }

    /// 添加渲染 Pass
    pub fn add_pass(&mut self, desc: PassDesc) -> PassId {
        let id = PassId::new(self.next_pass_id);
        self.next_pass_id += 1;

        let mut pass_desc = desc;
        pass_desc.id = id;

        let dependencies = self.access.register(&pass_desc);
        let node = RenderNode {
            pass: pass_desc,
            dependencies,
        };

        self.nodes.insert(id, node);

        id
    }

    /// 拓扑排序
    pub fn topological_sort(&self) -> XorResult<Vec<PassId>> {
        self.validate_transient_reads()?;
        // 领域只提供原依赖邻接，保留升序根和邻接插入顺序。
        let mut roots: Vec<_> = self.nodes.keys().map(|id| id.0).collect();
        roots.sort_unstable();
        let result = rcmg_core::directed_graph::depth_first_finish(roots, |id| {
            self.nodes
                .get(&PassId::new(*id))
                .into_iter()
                .flat_map(|node| node.dependencies.iter())
                .map(|id| id.0)
        });
        if result.cyclic {
            return Err(xor_base::XorError::message(
                "Circular dependency detected in render graph",
            ));
        }
        Ok(result.finished.into_iter().map(PassId::new).collect())
    }

    /// 临时资源没有跨帧内容，第一次读取之前必须已有声明顺序更早的写入者。
    fn validate_transient_reads(&self) -> XorResult<()> {
        for (pass_id, node) in &self.nodes {
            for (resource_id, access) in &node.pass.inputs {
                if !matches!(access, AccessMode::Read | AccessMode::ReadWrite)
                    || !self
                        .resources
                        .get(resource_id)
                        .is_some_and(|resource| resource.transient)
                {
                    continue;
                }
                if !self.access.initialized_before(*resource_id, *pass_id) {
                    return Err(xor_base::XorError::message(format!(
                        "Transient resource {} is read before its first writer in pass {}",
                        resource_id.0, node.pass.name
                    )));
                }
            }
        }
        Ok(())
    }

    /// 获取资源描述
    pub fn get_resource(&self, id: ResourceId) -> Option<&ResourceDesc> {
        self.resources.get(&id)
    }

    /// 用同版实际owner补齐旧语义目录；已有容量不得被不同capture改写。
    pub(crate) fn complete_texture_descriptor(
        &mut self,
        id: ResourceId,
        extent: [u32; 2],
        bytes: u64,
    ) -> bool {
        let Some(r) = self.resources.get_mut(&id) else {
            return false;
        };
        if r.width.is_some_and(|w| w != extent[0])
            || r.height.is_some_and(|h| h != extent[1])
            || r.size.is_some_and(|s| s != bytes)
        {
            return false;
        }
        r.width = Some(extent[0]);
        r.height = Some(extent[1]);
        r.size = Some(bytes);
        true
    }
    /// 获取 Pass 描述
    pub fn get_pass(&self, id: PassId) -> Option<&PassDesc> {
        self.nodes.get(&id).map(|node| &node.pass)
    }

    /// 获取所有资源
    pub fn resources(&self) -> impl Iterator<Item = &ResourceDesc> {
        self.resources.values()
    }

    /// 获取所有 Pass
    pub fn passes(&self) -> impl Iterator<Item = &PassDesc> {
        self.nodes.values().map(|node| &node.pass)
    }

    /// 清空图
    pub fn clear(&mut self) {
        self.resources.clear();
        self.nodes.clear();
        self.access.clear();
        self.next_resource_id = 1;
        self.next_pass_id = 1;
    }

    /// 移除资源
    pub fn remove_resource(&mut self, id: ResourceId) -> bool {
        self.resources.remove(&id).is_some()
    }

    /// 移除 Pass
    pub fn remove_pass(&mut self, id: PassId) -> bool {
        let Some(node) = self.nodes.remove(&id) else {
            return false;
        };
        self.access.remove(&node.pass);
        true
    }
}

impl Default for RenderGraph {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
#[path = "render_graph/tests.rs"]
mod tests;

#[cfg(test)]
#[path = "render_graph/migration_tests.rs"]
mod migration_tests;
