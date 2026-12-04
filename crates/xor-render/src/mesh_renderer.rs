use crate::Vertex;
use std::collections::HashMap;
use xor_asset::AssetId;

/// 中文说明：网格数据，包含顶点和索引
#[derive(Debug, Clone)]
pub struct MeshData {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

impl MeshData {
    pub fn new(vertices: Vec<Vertex>, indices: Vec<u32>) -> Self {
        Self { vertices, indices }
    }

    pub fn vertex_count(&self) -> usize {
        self.vertices.len()
    }

    pub fn index_count(&self) -> usize {
        self.indices.len()
    }

    pub fn triangle_count(&self) -> usize {
        self.indices.len() / 3
    }
}

/// 中文说明：可渲染对象，包含网格和材质
#[derive(Debug, Clone)]
pub struct Renderable {
    pub mesh_id: AssetId,
    pub material_instance_id: AssetId,
    pub transform: [[f32; 4]; 4], // 4x4 变换矩阵
}

impl Renderable {
    pub fn new(mesh_id: AssetId, material_instance_id: AssetId) -> Self {
        Self {
            mesh_id,
            material_instance_id,
            transform: Self::identity_matrix(),
        }
    }

    pub fn with_transform(mut self, transform: [[f32; 4]; 4]) -> Self {
        self.transform = transform;
        self
    }

    fn identity_matrix() -> [[f32; 4]; 4] {
        [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ]
    }
}

/// 中文说明：网格渲染器，管理网格资源和渲染队列
pub struct MeshRenderer {
    meshes: HashMap<AssetId, MeshData>,
    renderables: Vec<Renderable>,
}

impl MeshRenderer {
    pub fn new() -> Self {
        Self {
            meshes: HashMap::new(),
            renderables: Vec::new(),
        }
    }

    /// 中文说明：添加网格数据
    pub fn add_mesh(&mut self, mesh_id: AssetId, mesh_data: MeshData) {
        self.meshes.insert(mesh_id, mesh_data);
    }

    /// 中文说明：移除网格数据
    pub fn remove_mesh(&mut self, mesh_id: &AssetId) -> Option<MeshData> {
        self.meshes.remove(mesh_id)
    }

    /// 中文说明：获取网格数据
    pub fn get_mesh(&self, mesh_id: &AssetId) -> Option<&MeshData> {
        self.meshes.get(mesh_id)
    }

    /// 中文说明：添加可渲染对象
    pub fn add_renderable(&mut self, renderable: Renderable) {
        self.renderables.push(renderable);
    }

    /// 中文说明：清空渲染队列
    pub fn clear_renderables(&mut self) {
        self.renderables.clear();
    }

    /// 中文说明：获取所有可渲染对象
    pub fn renderables(&self) -> &[Renderable] {
        &self.renderables
    }

    /// 中文说明：按材质排序渲染队列（减少状态切换）
    pub fn sort_by_material(&mut self) {
        self.renderables
            .sort_by_key(|r| r.material_instance_id.as_u64());
    }

    /// 中文说明：统计信息
    pub fn stats(&self) -> MeshRendererStats {
        MeshRendererStats {
            mesh_count: self.meshes.len(),
            renderable_count: self.renderables.len(),
        }
    }
}

impl Default for MeshRenderer {
    fn default() -> Self {
        Self::new()
    }
}

/// 中文说明：网格渲染器统计信息
#[derive(Debug, Clone, Copy)]
pub struct MeshRendererStats {
    pub mesh_count: usize,
    pub renderable_count: usize,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::MeshBuilder;

    #[test]
    fn test_mesh_data_creation() {
        let (vertices, indices) = MeshBuilder::cube(1.0);
        let mesh_data = MeshData::new(vertices, indices);

        assert_eq!(mesh_data.vertex_count(), 24);
        assert_eq!(mesh_data.index_count(), 36);
        assert_eq!(mesh_data.triangle_count(), 12);
    }

    #[test]
    fn test_mesh_renderer_add_mesh() {
        let mut renderer = MeshRenderer::new();
        let mesh_id = AssetId::from_u64(1);
        let (vertices, indices) = MeshBuilder::cube(1.0);
        let mesh_data = MeshData::new(vertices, indices);

        renderer.add_mesh(mesh_id, mesh_data);

        assert!(renderer.get_mesh(&mesh_id).is_some());
        assert_eq!(renderer.stats().mesh_count, 1);
    }

    #[test]
    fn test_mesh_renderer_remove() {
        let mut renderer = MeshRenderer::new();
        let mesh_id = AssetId::from_u64(1);
        let (vertices, indices) = MeshBuilder::cube(1.0);
        let mesh_data = MeshData::new(vertices, indices);

        renderer.add_mesh(mesh_id, mesh_data);

        let removed = renderer.remove_mesh(&mesh_id);
        assert!(removed.is_some());
        assert!(renderer.get_mesh(&mesh_id).is_none());
    }

    #[test]
    fn test_renderable_creation() {
        let mesh_id = AssetId::from_u64(1);
        let material_id = AssetId::from_u64(2);

        let renderable = Renderable::new(mesh_id, material_id);

        assert_eq!(renderable.mesh_id.as_u64(), 1);
        assert_eq!(renderable.material_instance_id.as_u64(), 2);
    }

    #[test]
    fn test_mesh_renderer_renderables() {
        let mut renderer = MeshRenderer::new();

        let mesh_id = AssetId::from_u64(1);
        let material_id1 = AssetId::from_u64(2);
        let material_id2 = AssetId::from_u64(3);

        renderer.add_renderable(Renderable::new(mesh_id, material_id1));
        renderer.add_renderable(Renderable::new(mesh_id, material_id2));

        assert_eq!(renderer.renderables().len(), 2);
        assert_eq!(renderer.stats().renderable_count, 2);
    }

    #[test]
    fn test_mesh_renderer_clear_renderables() {
        let mut renderer = MeshRenderer::new();

        let mesh_id = AssetId::from_u64(1);
        let material_id = AssetId::from_u64(2);

        renderer.add_renderable(Renderable::new(mesh_id, material_id));
        renderer.add_renderable(Renderable::new(mesh_id, material_id));

        assert_eq!(renderer.renderables().len(), 2);

        renderer.clear_renderables();
        assert_eq!(renderer.renderables().len(), 0);
    }

    #[test]
    fn test_mesh_renderer_sort_by_material() {
        let mut renderer = MeshRenderer::new();

        let mesh_id = AssetId::from_u64(1);
        let material_id1 = AssetId::from_u64(3);
        let material_id2 = AssetId::from_u64(1);
        let material_id3 = AssetId::from_u64(2);

        renderer.add_renderable(Renderable::new(mesh_id, material_id1));
        renderer.add_renderable(Renderable::new(mesh_id, material_id2));
        renderer.add_renderable(Renderable::new(mesh_id, material_id3));

        renderer.sort_by_material();

        let renderables = renderer.renderables();
        assert_eq!(renderables[0].material_instance_id.as_u64(), 1);
        assert_eq!(renderables[1].material_instance_id.as_u64(), 2);
        assert_eq!(renderables[2].material_instance_id.as_u64(), 3);
    }
}
