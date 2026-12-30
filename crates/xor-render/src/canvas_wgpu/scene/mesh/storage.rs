//! 冷SceneMesh唯一存储；不持另一个场景或作者。
use super::*;
use std::ops::Range;
#[derive(Default)]
pub(in crate::canvas_wgpu::scene) struct SceneMesh {
    /// 静态资产参考BVH与原几何同候选/同提交/同退役；源顶点仍共享原Arc。
    pub(in crate::canvas_wgpu::scene) reference_meshes:
        super::super::reference_meshes::ReferenceMeshes,
    pub(in crate::canvas_wgpu::scene) has_authored_lines: bool,
    pub(in crate::canvas_wgpu::scene) wind_recipes: Vec<super::super::wind::recipe::WindRecipe>,
    /// 借本帧候选同phase Arc；只供原透明中心/距裁，非第二时间权威。
    pub(in crate::canvas_wgpu::scene) wind_phases: std::sync::Arc<[([u32; 7], f32)]>,
    pub(in crate::canvas_wgpu::scene) weather_wind: bool,
    pub(in crate::canvas_wgpu::scene) terrain: super::super::terrain::catalog::TerrainCatalog,
    pub(in crate::canvas_wgpu::scene) hlod:
        std::sync::Arc<super::super::hlod::membership::HlodMembership>,
    /// CPU纯描述；GPU资源创建与整帧预算由Root/visibility域共同准入。
    pub(in crate::canvas_wgpu::scene) lod: SceneLodPayload,
    pub(in crate::canvas_wgpu::scene) dynamic_draw_bounds:
        std::collections::HashMap<usize, super::super::bounds::SceneAabb>,
    pub(in crate::canvas_wgpu::scene) skinning:
        std::sync::Arc<super::super::skinning::SkinningSources>,
    pub(in crate::canvas_wgpu::scene) vertices: Vec<SceneVertex>,
    pub(in crate::canvas_wgpu::scene) indices: Vec<u32>,
    pub(in crate::canvas_wgpu::scene) terrain_grids:
        Vec<super::super::terrain::geometry::shared::SharedTerrainGrid>,
    /// 冷计划一次打包；透明中心仍读取上面的完整CPU全局拓扑。
    pub(in crate::canvas_wgpu::scene) geometry_pages: Vec<GeometryCpuPage>,
    /// 冷计划缓存页Vec的真实CPU容量，稳态诊断不遍历所有页。
    pub(in crate::canvas_wgpu::scene) geometry_page_cpu_capacity_bytes: u64,
    /// 本次冷分页准备纳秒；仅成功Full提交时进入原CPU分域诊断，不是GPU耗时。
    pub(in crate::canvas_wgpu::scene) geometry_paging_cpu_ns: u64,
    pub(in crate::canvas_wgpu::scene) page_extents: Vec<GeometryPageExtent>,
    pub(in crate::canvas_wgpu::scene) base_bins: Vec<ScenePhysicalBin>,
    /// 每逻辑batch的相邻物理片段范围，不复制实例/材质语义。
    pub(in crate::canvas_wgpu::scene) base_fragments: Vec<Range<u32>>,
    pub(in crate::canvas_wgpu::scene) instances: Vec<SceneInstance>,
    /// 每个绘制项的 CPU 参数索引；GPU 计划转换成持久参数槽位。
    pub(in crate::canvas_wgpu::scene) instance_materials: Vec<u32>,
    pub(in crate::canvas_wgpu::scene) material_parameters:
        Vec<super::super::materials::MaterialParameters>,
    /// 同一次冷参数目录的GPU程序需求；热帧只借Arc和固定族位图。
    pub(in crate::canvas_wgpu::scene) author_programs:
        Option<std::sync::Arc<super::super::material_programs::AuthorMeshPrograms>>,
    /// 与参数槽严格对齐；仅共享同Ready IR，不形成第二作者权威。
    pub(in crate::canvas_wgpu::scene) material_named_bindings:
        Vec<xor_xsl::MaterialParameterBindings>,
    /// 同次冷布局，GPU Owner只消费这份不可变cell银行。
    pub(in crate::canvas_wgpu::scene) named_parameter_cells: std::sync::Arc<[[u32; 4]]>,
    pub(in crate::canvas_wgpu::scene) material_programs:
        Vec<Option<std::sync::Arc<xor_asset::CompiledMaterialProgram>>>,
    /// 解析后实际采用内联表面的绘制项；命名/网格默认材质不受内联 Delta 覆盖。
    pub(in crate::canvas_wgpu::scene) inline_parameters: Vec<bool>,
    /// 边线分类只缓存 Shader 的悬停谓词，数值 Delta 不建立第二份参数槽位表。
    /// 批次重排后的对象归属；Gizmo 几何使用 None，不属于对象实例流。
    pub(in crate::canvas_wgpu::scene) instance_objects: Vec<Option<String>>,
    /// 世界轴向工具的实例槽位与锚定对象；不与对象旋转/缩放共用矩阵。
    pub(in crate::canvas_wgpu::scene) gizmo_instances: Vec<(u32, String)>,
    pub(in crate::canvas_wgpu::scene) batches: Vec<SceneBatch>,
    /// 冷Mask基色访问上界；热层/TRS变化不扫描材质，帧图以同版Arc作O(1)复用。
    pub(in crate::canvas_wgpu::scene) material_graph_mask_sources: std::sync::Arc<[Option<String>]>,
    /// 显式多绘制冷计划才建立；默认空目录不产生堆分配，也不持GPU资源身份。
    pub(in crate::canvas_wgpu::scene) indirect_runs: IndirectBatchRuns,
    /// 冷装配的透明子网格实例目录；稳态不遍历全部不透明实例来找Blend。
    pub(in crate::canvas_wgpu::scene) transparent: Vec<transparent::TransparentDraw>,
    /// 光学透射与Blend覆盖分开；此有界目录只在几何/材质重组时构造。
    pub(in crate::canvas_wgpu::scene) glass: Vec<transparent::TransparentDraw>,
    pub(in crate::canvas_wgpu::scene) glass_demand: super::super::pipeline::glass::GlassDemand,
    /// 冷装配维护消费者资格；避免纯透明稳态帧生成无人消费的不透明列表。
    pub(in crate::canvas_wgpu::scene) has_opaque_surfaces: bool,
    pub(in crate::canvas_wgpu::scene) has_always_shaded: bool,
    /// 冷批目录的实际涂层消费者；稳态不扫描对象或材质。
    pub(in crate::canvas_wgpu::scene) has_coated_surfaces: bool,
    pub(in crate::canvas_wgpu::scene) has_coated_blend: bool,
    pub(in crate::canvas_wgpu::scene) specular_demand: super::super::pipeline::SpecularDemand,
    /// 冷建有限材质族需求：0含编辑器覆盖，1仅Game；稳态不扫描批次。
    pub(in crate::canvas_wgpu::scene) main_layer_demands:
        [super::super::pipeline::MainLayerDemand; 2],
    pub(in crate::canvas_wgpu::scene) edge_batches: Vec<SceneEdgeBatch>,
    /// 普通/悬停/选中边线的实例计数；Delta 只更新变化绘制项。
    pub(in crate::canvas_wgpu::scene) edge_tones: [u32; 3],
    /// 冷几何证明与实例增量分开。任何未知或非白输入均保留颜色。
    pub(in crate::canvas_wgpu::scene) white_vertices: bool,
    pub(in crate::canvas_wgpu::scene) tinted_instances: usize,
    pub(in crate::canvas_wgpu::scene) visible_objects: u32,
    pub(in crate::canvas_wgpu::scene) shadow_casters: u32,
    /// 实际保留对象的非默认投影政策数；冷装配/热Delta维护，稳态O(1)。
    pub(in crate::canvas_wgpu::scene) shadow_caster_opt_in_count: usize,
}

impl SceneMesh {
    #[cfg(test)]
    pub(in crate::canvas_wgpu::scene) fn triangle_count(&self) -> u64 {
        self.batches
            .iter()
            .map(|batch| {
                u64::from(batch.indices.end - batch.indices.start) / 3
                    * u64::from(batch.instances.end - batch.instances.start)
            })
            .sum()
    }
}
