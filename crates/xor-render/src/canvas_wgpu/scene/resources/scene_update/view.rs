//! 未来几何与实际 Buffer 容量的借用视图；不克隆实例或持久对象表。
use super::{PlannedSceneCapacityView, SceneUpdatePlan, UpdateKind};
use crate::canvas_wgpu::scene::{mesh::SceneMesh, SceneRenderer};

impl PlannedSceneCapacityView {
    pub(in crate::canvas_wgpu::scene) fn current(scene: &SceneRenderer) -> Self {
        let mut value = Self {
            // 总量只作摘要，实际单页限制与M1/FrameGraph借同版逐页容量。
            vertices: scene.geometry_pages.memory().vertex_capacity_bytes,
            indices: scene.geometry_pages.memory().index_capacity_bytes,
            bounds: scene.instance_buffers.bounds_memory().0,
            lod_rows: scene.instance_buffers.lod_input_rows(),
            ..Default::default()
        };
        if let Some([transforms, appearances, references, metadata]) =
            scene.instance_buffers.storage_buffers()
        {
            value.transforms = transforms.size();
            value.appearances = appearances.size();
            value.references = references.size();
            value.metadata = metadata.size();
            value.materials = scene
                .instance_buffers
                .material_buffer()
                .expect("Storage 参数表")
                .size();
        }
        value
    }

    pub(in crate::canvas_wgpu::scene) fn storage(self) -> [u64; 5] {
        [
            self.transforms,
            self.appearances,
            self.references,
            self.metadata,
            self.materials,
        ]
    }

    pub(in crate::canvas_wgpu::scene) fn with_storage(mut self, sizes: [u64; 5]) -> Self {
        [
            self.transforms,
            self.appearances,
            self.references,
            self.metadata,
            self.materials,
        ] = sizes;
        self
    }
}

impl SceneUpdatePlan {
    fn named_graph(&self, current: &SceneRenderer) -> Option<(u64, u64, bool)> {
        if let Some(plan) = &self.residency_bindings {
            return plan.named_graph();
        }
        match &self.kind {
            UpdateKind::Full(p) => p.named_graph(),
            _ => current.materials.as_ref().and_then(|m| m.named_graph()),
        }
    }
    /// Count引用本帧即将消费的同版Args，合法Delta仍借当前不可变目录。
    pub(in crate::canvas_wgpu::scene) fn draw_count_args_lease<'a>(
        &'a self,
        current: &'a SceneRenderer,
    ) -> Option<&'a crate::canvas_wgpu::resource_budget::ResourceLease> {
        match &self.kind {
            UpdateKind::Full(plan) => plan.draw_count_args_lease(),
            _ => current
                .visibility
                .as_ref()
                .and_then(|v| v.scene.as_ref())
                .map(|v| v.draw_count_args().1),
        }
    }

    /// 非默认政策数取当前或未来增量末值；不为caster每帧重新扫描对象。
    pub(in crate::canvas_wgpu::scene) fn shadow_caster_opt_in_count(
        &self,
        current: &SceneRenderer,
    ) -> usize {
        match &self.kind {
            UpdateKind::Full(plan) => plan.mesh().shadow_caster_opt_in_count,
            UpdateKind::FullInstances(plan) => plan.shadow_caster_opt_in_count(),
            UpdateKind::Delta(plan) => plan.shadow_caster_opt_in_count(),
            UpdateKind::Clean => current.mesh.shadow_caster_opt_in_count,
        }
    }
    /// 将未来同版mesh、采样和纹理目录交给纯图计划，frame层不访问具体场景类型。
    pub(in crate::canvas_wgpu) fn material_graph_layout(
        &self,
        current: &SceneRenderer,
        textures: &std::sync::Arc<[crate::production::MaterialGraphTexture]>,
    ) -> std::sync::Arc<crate::production::MaterialGraphLayout> {
        let result = current.plan_material_graph_layout(
            textures,
            (
                self.material_sampling_layout(current),
                self.material_coating_layout(current),
                self.material_specular_layout(current),
                self.material_surface_sampling_graph(current),
            ),
            self.mesh(current),
        );
        super::super::super::material_graph_plan::with_named(result, self.named_graph(current))
    }
    /// 新纹理和统计来自同次纯计划；不能借旧current填未来统计空缺。
    pub(in crate::canvas_wgpu) fn material_graph_layout_with_statistics(
        &self,
        current: &SceneRenderer,
        textures: &std::sync::Arc<[crate::production::MaterialGraphTexture]>,
        statistics: &std::sync::Arc<[crate::production::MaterialGraphNormalMoment]>,
        enabled: bool,
    ) -> std::sync::Arc<crate::production::MaterialGraphLayout> {
        let result = current.plan_material_graph_layout_with_statistics(
            textures,
            (
                self.material_sampling_layout(current),
                self.material_coating_layout(current),
                self.material_specular_layout(current),
                self.material_surface_sampling_graph(current),
            ),
            self.mesh(current),
            statistics,
            enabled,
        );
        super::super::super::material_graph_plan::with_named(result, self.named_graph(current))
    }
    /// 借未来同版材质绑定目录；Clean稳定帧借已安装目录，不逐帧重建。
    pub(in crate::canvas_wgpu) fn material_sampling_layout<'a>(
        &'a self,
        current: &'a SceneRenderer,
    ) -> &'a std::sync::Arc<[[u32; 72]]> {
        if let Some(plan) = &self.residency_bindings {
            return plan.sampling_layout();
        }
        match &self.kind {
            UpdateKind::Full(plan) => plan.material_sampling_layout(),
            _ => current
                .materials
                .as_ref()
                .expect("已安装材质缓存")
                .sampling_layout(),
        }
    }
    pub(in crate::canvas_wgpu) fn material_coating_layout<'a>(
        &'a self,
        current: &'a SceneRenderer,
    ) -> &'a std::sync::Arc<[[u32; 44]]> {
        if let Some(plan) = &self.residency_bindings {
            return plan.coating_layout();
        }
        match &self.kind {
            UpdateKind::Full(plan) => plan.material_coating_layout(),
            _ => current
                .materials
                .as_ref()
                .expect("已安装材质缓存")
                .coating_layout(),
        }
    }
    pub(in crate::canvas_wgpu) fn material_specular_layout<'a>(
        &'a self,
        current: &'a SceneRenderer,
    ) -> &'a std::sync::Arc<[[u32; 32]]> {
        if let Some(plan) = &self.residency_bindings {
            return plan.specular_layout();
        }
        match &self.kind {
            UpdateKind::Full(plan) => plan.material_specular_layout(),
            _ => current
                .materials
                .as_ref()
                .expect("已安装材质缓存")
                .specular_layout(),
        }
    }
    /// 强共享描述目录让图在稳态O(1)复用；这个Arc不认证裸GPU资源身份。
    pub(in crate::canvas_wgpu) fn geometry_layout<'a>(
        &'a self,
        current: &'a SceneRenderer,
    ) -> &'a std::sync::Arc<[super::super::geometry_pages::GeometryPageCapacity]> {
        match &self.kind {
            UpdateKind::Full(plan) => plan.geometry_layout(),
            _ => current.geometry_pages.layout(),
        }
    }

    /// Full借获准的未来页目录；Clean/Delta仍借当前实际owner，不逐帧clone。
    pub(in crate::canvas_wgpu::scene) fn geometry_capacities<'a>(
        &'a self,
        current: &'a SceneRenderer,
    ) -> &'a [super::super::geometry_pages::GeometryPageCapacity] {
        match &self.kind {
            UpdateKind::Full(plan) => plan.geometry_capacities(),
            _ => current.geometry_pages.capacities(),
        }
    }

    /// 当前帧真正未来的分类；实例路线只消费获准k条写，Clean为O(1)。
    pub(in crate::canvas_wgpu::scene) fn future_edges_share_tone(
        &self,
        current: &SceneRenderer,
    ) -> bool {
        self.future_edge_state(current)[0]
    }

    /// 返回[同色可交换,存在高亮]；Count一次取两判据，不重复扫描k条未来写。
    pub(in crate::canvas_wgpu::scene) fn future_edge_state(
        &self,
        current: &SceneRenderer,
    ) -> [bool; 2] {
        match &self.kind {
            UpdateKind::Full(plan) => [
                plan.mesh().edges_share_tone(),
                plan.mesh().has_highlight_edges(),
            ],
            UpdateKind::FullInstances(plan) => plan.future_edge_state(&current.mesh),
            UpdateKind::Delta(plan) => plan.future_edge_state(&current.mesh),
            UpdateKind::Clean => [
                current.mesh.edges_share_tone(),
                current.mesh.has_highlight_edges(),
            ],
        }
    }

    /// 程序需求借用同一次未来mesh；不把GPU业务目录公开给帧入口。
    pub(in crate::canvas_wgpu) fn needs_transparency(&self, current: &SceneRenderer) -> bool {
        !self.mesh(current).transparent.is_empty()
    }

    pub(in crate::canvas_wgpu) fn specular_demand(
        &self,
        current: &SceneRenderer,
    ) -> super::super::super::pipeline::SpecularDemand {
        self.mesh(current).specular_demand
    }
    pub(in crate::canvas_wgpu) fn needs_coating(&self, current: &SceneRenderer) -> bool {
        self.mesh(current).has_coated_surfaces
    }
    pub(in crate::canvas_wgpu) fn needs_coating_blend(&self, current: &SceneRenderer) -> bool {
        self.mesh(current).has_coated_blend
    }

    /// Full 用获准 next_mesh，其余路线保留当前几何/批次；不公开 M1 的业务类型。
    pub(in crate::canvas_wgpu::scene) fn mesh<'a>(
        &'a self,
        current: &'a SceneRenderer,
    ) -> &'a SceneMesh {
        match &self.kind {
            UpdateKind::Full(plan) => plan.mesh(),
            _ => &current.mesh,
        }
    }

    pub(in crate::canvas_wgpu::scene) fn capacity_view(
        &self,
        current: &SceneRenderer,
    ) -> PlannedSceneCapacityView {
        match &self.kind {
            UpdateKind::Full(plan) => plan.capacity_view(current),
            UpdateKind::Delta(plan) => {
                let mut view = PlannedSceneCapacityView::current(current);
                view.materials = plan.material_capacity(view.materials);
                view
            }
            _ => PlannedSceneCapacityView::current(current),
        }
    }

    /// 兼容规则已经拦截镜像、alpha 分桶、双面及纹理结构改变。
    /// 完整装配保守失效 catalog；合法数值 Delta 不使共享几何目录重新生成。
    pub(in crate::canvas_wgpu) fn catalog_changed(&self) -> bool {
        matches!(&self.kind, UpdateKind::Full(_))
    }
}
