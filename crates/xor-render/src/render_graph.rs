/// Render Graph 系统
///
/// 提供基于图的渲染管线管理，支持：
/// - 自动资源管理和生命周期
/// - 渲染 Pass 依赖关系
/// - 拓扑排序和执行优化
/// - 资源别名和重用
use std::collections::HashMap;
use xor_base::XorResult;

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
        self.resources.insert(id, resource_desc);

        id
    }

    /// 添加渲染 Pass
    pub fn add_pass(&mut self, desc: PassDesc) -> PassId {
        let id = PassId::new(self.next_pass_id);
        self.next_pass_id += 1;

        let mut pass_desc = desc;
        pass_desc.id = id;

        // 计算依赖关系（传入当前 Pass ID 以排除自己）
        let dependencies = self.compute_dependencies(&pass_desc, id);

        let node = RenderNode {
            pass: pass_desc,
            dependencies,
        };

        self.nodes.insert(id, node);

        id
    }

    /// 计算 Pass 的依赖关系
    fn compute_dependencies(&self, pass: &PassDesc, current_pass_id: PassId) -> Vec<PassId> {
        let mut deps = Vec::new();

        // 查找所有写入当前 Pass 输入资源的 Pass
        for (input_res, _) in &pass.inputs {
            for (pass_id, node) in &self.nodes {
                // 声明顺序定义资源版本。当前 Pass 只能读取此前写入的版本，
                // 后续覆盖同一资源的 Pass 不得反向成为依赖。
                if *pass_id == current_pass_id || pass_id.0 > current_pass_id.0 {
                    continue;
                }

                for (output_res, access) in &node.pass.outputs {
                    if output_res == input_res
                        && matches!(access, AccessMode::Write | AccessMode::ReadWrite)
                        && !deps.contains(pass_id)
                    {
                        deps.push(*pass_id);
                    }
                }
            }
        }

        // 写后写（WAW）与写后读（WAR）危险必须遵循声明顺序；
        // 否则两个写入同一资源的 Pass 会互相依赖并形成伪循环。
        for (output_res, _) in &pass.outputs {
            for (pass_id, node) in &self.nodes {
                if *pass_id == current_pass_id || pass_id.0 > current_pass_id.0 {
                    continue;
                }

                for (node_output_res, access) in &node.pass.outputs {
                    if node_output_res == output_res
                        && matches!(access, AccessMode::Write | AccessMode::ReadWrite)
                        && !deps.contains(pass_id)
                    {
                        deps.push(*pass_id);
                    }
                }
                for (node_input_res, access) in &node.pass.inputs {
                    if node_input_res == output_res
                        && matches!(access, AccessMode::Read | AccessMode::ReadWrite)
                        && !deps.contains(pass_id)
                    {
                        deps.push(*pass_id);
                    }
                }
            }
        }

        deps
    }

    /// 拓扑排序
    pub fn topological_sort(&self) -> XorResult<Vec<PassId>> {
        self.validate_transient_reads()?;
        // 领域只提供原依赖邻接，保留升序根和邻接插入顺序。
        let mut roots: Vec<_> = self.nodes.keys().map(|id| id.0).collect();
        roots.sort_unstable();
        let result = xor_math::graph::depth_first_finish(roots, |id| {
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
                let initialized = self.nodes.iter().any(|(writer_id, writer)| {
                    writer_id.0 < pass_id.0
                        && writer.pass.outputs.iter().any(|(output, output_access)| {
                            output == resource_id
                                && matches!(
                                    output_access,
                                    AccessMode::Write | AccessMode::ReadWrite
                                )
                        })
                });
                if !initialized {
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
        self.next_resource_id = 1;
        self.next_pass_id = 1;
    }

    /// 移除资源
    pub fn remove_resource(&mut self, id: ResourceId) -> bool {
        self.resources.remove(&id).is_some()
    }

    /// 移除 Pass
    pub fn remove_pass(&mut self, id: PassId) -> bool {
        self.nodes.remove(&id).is_some()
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
