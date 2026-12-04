//! 生产附件角色与持久输入；这里只声明访问合同，不承诺瞬时分配或物理显存。

use crate::{RenderGraph, ResourceDesc, ResourceId, ResourceType};

pub(super) struct Attachments {
    pub(super) shadows: Vec<ResourceId>,
    pub(super) hdr: ResourceId,
    pub(super) hdr_msaa: Option<ResourceId>,
    pub(super) depth: ResourceId,
    pub(super) bloom_a: ResourceId,
    pub(super) bloom_b: ResourceId,
    pub(super) output: ResourceId,
}

/// 开启 Bloom 时两次独立写入；关闭时两个槽只引用同一份持久黑纹理。
#[cfg(test)]
pub(super) fn attachments(
    graph: &mut RenderGraph,
    bloom: bool,
    scene_msaa: crate::production::SceneMsaaMode,
    shadows: Vec<ResourceId>,
) -> Attachments {
    attachments_with_temporal(graph, bloom, scene_msaa, shadows, None)
}

pub(super) fn attachments_with_temporal(
    graph: &mut RenderGraph,
    bloom: bool,
    scene_msaa: crate::production::SceneMsaaMode,
    shadows: Vec<ResourceId>,
    temporal: Option<super::TemporalColorGraphSources>,
) -> Attachments {
    let hdr = match temporal {
        Some(source) => target_resource(
            graph,
            "hdr_scene",
            source.hdr,
            source.extent,
            ResourceType::RenderTarget,
        ),
        None => resource(graph, "hdr_scene", ResourceType::RenderTarget, true),
    };
    // 两张颜色用途不同：MSAA仅主图写入，hdr是本Pass末实际resolve输出。
    let hdr_msaa = (scene_msaa.sample_count() > 1)
        .then(|| resource(graph, "hdr_scene_msaa", ResourceType::RenderTarget, true));
    let depth_name = if hdr_msaa.is_some() {
        "scene_depth_msaa"
    } else {
        "scene_depth"
    };
    let depth = match temporal {
        Some(source) => target_resource(
            graph,
            depth_name,
            source.main_depth,
            source.extent,
            ResourceType::DepthStencil,
        ),
        None => resource(graph, depth_name, ResourceType::DepthStencil, true),
    };
    let (bloom_a, bloom_b) = if bloom {
        (
            resource(graph, "bloom_a", ResourceType::RenderTarget, true),
            resource(graph, "bloom_b", ResourceType::RenderTarget, true),
        )
    } else {
        // 普通 wgpu Texture 在首次实际提交采样前完成透明零初始化；图内无需写入 Pass。
        // 此描述对应同一张1×1 Rgba16Float附件，不将两个绑定槽声明为两份资源。
        let black = graph.create_resource(ResourceDesc {
            id: ResourceId::new(0),
            name: "bloom_disabled_black".into(),
            resource_type: ResourceType::Texture,
            width: Some(1),
            height: Some(1),
            size: None,
            transient: false,
        });
        (black, black)
    };
    // 宿主提供输出和已有 UI 内容；Tonemap 使用 Load 保留未覆盖区域，不能当作待分配瞬时资源。
    let output = resource(graph, "canvas_output", ResourceType::RenderTarget, false);
    Attachments {
        shadows,
        hdr,
        hdr_msaa,
        depth,
        bloom_a,
        bloom_b,
        output,
    }
}

/// transient仅用于现有图的首读验证；实际缓存和预算分配属于后端附件计划。
pub(super) fn resource(
    graph: &mut RenderGraph,
    name: &str,
    resource_type: ResourceType,
    transient: bool,
) -> ResourceId {
    graph.create_resource(ResourceDesc {
        id: ResourceId::new(0),
        name: name.into(),
        resource_type,
        width: None,
        height: None,
        size: None,
        transient,
    })
}

fn target_resource(
    graph: &mut RenderGraph,
    role: &str,
    descriptor: super::AuxiliaryGraphTexture,
    extent: [u32; 2],
    resource_type: ResourceType,
) -> ResourceId {
    graph.create_resource(ResourceDesc {
        id: ResourceId::new(0),
        name: format!("{role}_allocation_{}", descriptor.allocation_id),
        resource_type,
        width: Some(extent[0]),
        height: Some(extent[1]),
        size: Some(descriptor.logical_bytes),
        transient: true,
    })
}
