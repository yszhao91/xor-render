//! 单采样不透明地形图在当前像素的有序传递。保持原浮点精度、采样梯度和材质覆盖。
use super::ScenePipelines;
use crate::canvas::CanvasAuxiliaryOutputs;

/// 进程启动时显式选择实测路径，避免按设备能力默认为普通场景增加大块驻留。
/// 同一进程的后台管线准备和渲染线程必须看到完全一致的资源布局。
pub(super) fn supported(l: &wgpu::Limits) -> bool {
    static REQUESTED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *REQUESTED.get_or_init(|| std::env::var_os("XOR_RENDER_TERRAIN_MEMO").is_some_and(|v| v == "1"))
        && capable(l)
}

pub(super) fn capable(l: &wgpu::Limits) -> bool {
    super::cloud_volume::solar_supported(l)
        && l.max_bindings_per_bind_group >= 19
        && l.max_color_attachments >= 7
        && l.max_color_attachment_bytes_per_sample >= 72
}

pub(super) fn active(p: &ScenePipelines, o: CanvasAuxiliaryOutputs, taa: bool) -> bool {
    p.surface_memo
        && p.storage_instances
        && p.scene_msaa.sample_count() == 1
        && taa
        && o.normal_roughness
        && o.motion_vectors
        && o.object_id
}

/// 只接原三层高度核，无额外作者纹理、隐式导数和光学层。避免扩张表面程序资源合同。
pub(super) fn eligible(p: &xor_asset::CompiledMaterialProgram) -> bool {
    use xor_asset::MaterialGraphOperation as Op;
    p.as_graph().is_some_and(|g| {
        g.instructions()
            .iter()
            .any(|n| matches!(n.operation, Op::TerrainHeightWeights { .. }))
            && !g
                .instructions()
                .iter()
                .any(|n| matches!(n.operation, Op::Sample { .. }))
            && xor_xsl::material_fields()
                .iter()
                .filter_map(|d| d.surface)
                .all(|d| d.connected_bit() & 55 != 0 || g.outputs().node(d.field).is_none())
    })
}

/// 作者图在链接前已经按可达节点展开。仅包围显式 LOD 的求值，所有屏幕导数留在原控制流。
pub(super) fn receiver(source: String, l: &wgpu::Limits) -> String {
    if supported(l) {
        link_receiver(source, l)
    } else {
        source
    }
}
pub(super) fn link_receiver(mut source: String, l: &wgpu::Limits) -> String {
    if !capable(l)
        || !source.contains("// XOR_SUN_GRID")
        || !source.contains("ag_height_15(")
        || !source.contains("let ag_observe_layers=false;")
        || !source.contains("arrayLength(&material_parameters)")
    {
        return source;
    }
    let Some((_, body)) = source.split_once("var author_result=AuthorSurface();\n") else {
        return source;
    };
    let Some((graph, _)) = body.split_once("var material = load_material(input);") else {
        return source;
    };
    if !graph.contains("ag_height_15(")
        || graph.contains("dpdx")
        || graph.contains("dpdy")
        || graph.contains("textureSample(")
    {
        return source;
    }
    let start = source.len() - body.len();
    let end = start + graph.len();
    source.insert_str(end, "}\n");
    source.insert_str(start, include_str!("memo_read.wgsl"));
    source.push_str("\n@group(2) @binding(16) var memo_albedo:texture_2d<f32>;\n@group(2) @binding(17) var memo_normal:texture_2d<f32>;\n@group(2) @binding(18) var memo_tag:texture_2d<f32>;\n");
    source
}

pub(super) fn producer(source: String) -> String {
    source.replace("struct SurfaceValues {", "struct SurfaceValues { @location(4) albedo_metal:vec4<f32>, @location(5) direction_rough:vec4<f32>, @location(6) memo_key:vec4<f32>,")
}
