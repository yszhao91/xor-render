//! 一个真实父Pass内依次执行Select/Count/Scan/Scatter/Args；不伪造额外GPU提交。
use super::{
    assembly, resources, MeshLodGraphState, OcclusionGraphState, ProductionGraphError,
    ProductionPass, ProductionRendererConfig,
};
use crate::{AccessMode, PassId, RenderGraph, ResourceId, ResourceType};

pub(super) fn validate(
    config: ProductionRendererConfig,
    occlusion: OcclusionGraphState,
    lod: MeshLodGraphState,
) -> Result<(), ProductionGraphError> {
    if lod == MeshLodGraphState::Render {
        if !config.gpu_visibility {
            return Err(ProductionGraphError::InvalidGraph(
                "实际LOD必须启用GPU可见性与间接绘制合同".into(),
            ));
        }
        if occlusion != OcclusionGraphState::Disabled && !config.gpu_occlusion_culling {
            return Err(ProductionGraphError::InvalidGraph(
                "首切片LOD与遮挡producer互斥，不能以base几何替代实际LOD遮挡物".into(),
            ));
        }
    }
    Ok(())
}

pub(super) fn attach(
    graph: &mut RenderGraph,
    mapped: &mut Vec<(PassId, ProductionPass)>,
    visible: ResourceId,
    indirect: ResourceId,
) -> ResourceId {
    let mut inputs = [
        "object_transforms",
        "world_object_bounds",
        "draw_object_refs",
        "object_identity_meta",
        "mesh_lod_sources",
        "mesh_lod_errors",
        "mesh_lod_route_catalog",
        "mesh_lod_view_parameters",
        "mesh_lod_scan_parameters",
    ]
    .map(|name| {
        (
            resources::resource(graph, name, ResourceType::Buffer, false),
            AccessMode::Read,
        )
    })
    .to_vec();
    let mut outputs = vec![(visible, AccessMode::Write), (indirect, AccessMode::Write)];
    // GPU历史跨帧持久，Select实际读取并写入；不是上传Copy日志。
    let history = resources::resource(graph, "mesh_lod_history", ResourceType::Buffer, false);
    inputs.push((history, AccessMode::Read));
    outputs.push((history, AccessMode::ReadWrite));
    outputs.extend(
        [
            "mesh_lod_selected_levels",
            "mesh_lod_candidate_prefix_and_counters",
        ]
        .map(|name| {
            (
                resources::resource(graph, name, ResourceType::Buffer, true),
                AccessMode::Write,
            )
        }),
    );
    // 父Pass的输出读写形成主图拓扑依赖；各内部阶段的真实usage scope由原编码器保证。
    assembly::add_pass(graph, mapped, ProductionPass::GpuMeshLod, inputs, outputs);
    // 原mapped常量16B offset表只由主图VS读取；Compute没有写它。
    resources::resource(
        graph,
        "mesh_lod_visible_draw_bases",
        ResourceType::Buffer,
        false,
    )
}
