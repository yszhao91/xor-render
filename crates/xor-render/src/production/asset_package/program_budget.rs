//! 图目录不获得新的 CPU 预算；源、IR 和原独占 typed banks 联合准入。
use super::{
    error::add, graph_source, program_source, RenderAssetPackageError as Error,
    RenderAssetPackageLimits as Limits, RenderAssetPackageStats as Stats,
};
use crate::production::{MaterialProgramOverride, RenderAssetSnapshot};
use xor_asset::CompiledMaterialProgram;

fn programs(assets: &RenderAssetSnapshot) -> impl Iterator<Item = &CompiledMaterialProgram> {
    assets
        .materials
        .iter()
        .filter_map(|m| m.surface_program().map(|p| p.as_ref()))
        .chain(
            assets
                .material_instances
                .iter()
                .filter_map(|m| match &m.overrides.program {
                    Some(MaterialProgramOverride::Program(program)) => Some(program.as_ref()),
                    _ => None,
                }),
        )
}

pub(super) fn payload(
    assets: &RenderAssetSnapshot,
    limits: Limits,
    stats: &mut Stats,
) -> Result<(), Error> {
    for overrides in assets.materials.iter().map(|m| &m.named_parameters).chain(
        assets
            .material_instances
            .iter()
            .map(|m| &m.overrides.named_parameters),
    ) {
        add(
            "命名覆盖解码载荷",
            &mut stats.decoded_unique_payload_bytes,
            overrides.logical_bytes() as u64,
            limits.max_decoded_payload_bytes,
        )?;
    }
    for p in assets
        .materials
        .iter()
        .filter_map(|m| m.program.as_deref())
        .filter_map(|p| p.post_process())
    {
        let bytes = p
            .to_package_bytes()
            .map_err(|e| Error::invalid("ScenePost", "", e))?;
        let remaining = limits
            .max_decoded_payload_bytes
            .saturating_sub(stats.decoded_unique_payload_bytes);
        let working = xor_asset::PostProcessMaterialProgram::compile_working_bytes()
            .checked_add((bytes.len() as u64).saturating_mul(32))
            .ok_or_else(|| Error::invalid("ScenePost", "", "冷工作容量溢出"))?;
        super::error::limit("ScenePost冷工作", working, remaining)?;
        add(
            "ScenePost解码载荷",
            &mut stats.decoded_unique_payload_bytes,
            p.logical_bytes()
                + (std::mem::size_of::<xor_asset::ReadyMaterialProgram>()
                    + 2 * std::mem::size_of::<usize>()) as u64,
            limits.max_decoded_payload_bytes,
        )?;
    }
    for _ in assets.materials.iter().filter_map(|m| m.surface_program()) {
        add(
            "材质用途包装",
            &mut stats.decoded_unique_payload_bytes,
            program_source::ready_wrapper_bytes(),
            limits.max_decoded_payload_bytes,
        )?;
    }
    for program in programs(assets) {
        let remaining = limits
            .max_decoded_payload_bytes
            .saturating_sub(stats.decoded_unique_payload_bytes);
        let source_bytes = program_source::source_bytes(program)?;
        let working = if let Some(graph) = program.as_graph() {
            (graph.author_graph().nodes.len() as u64)
                .checked_mul(1024)
                .ok_or_else(|| Error::invalid("材质图", "", "工作容量溢出"))?
                .max(source_bytes)
        } else {
            xor_xsl::native_wgsl::compile_working_bytes(xor_xsl::native_wgsl::MAX_SOURCE_BYTES)
                .map_err(|e| Error::invalid("原生材质程序", "", e))?
                .checked_add(source_bytes)
                .ok_or_else(|| Error::invalid("原生材质程序", "", "工作容量溢出"))?
        };
        super::error::limit("材质图冷工作", working, remaining)?;
        // 每条 wire 独立保存作者源；同源多条记录不能假计一次解码费用。
        add(
            "解码载荷与材质图",
            &mut stats.decoded_unique_payload_bytes,
            program_source::retained_bytes(program)?,
            limits.max_decoded_payload_bytes,
        )?;
    }
    Ok(())
}

pub(super) fn text(
    assets: &RenderAssetSnapshot,
    limits: Limits,
    total: &mut u64,
) -> Result<(), Error> {
    for overrides in assets.materials.iter().map(|m| &m.named_parameters).chain(
        assets
            .material_instances
            .iter()
            .map(|m| &m.overrides.named_parameters),
    ) {
        if !overrides.is_empty() {
            let bytes =
                serde_json::to_vec(overrides).map_err(|e| Error::invalid("命名覆盖", "", e))?;
            add(
                "全部字符串字节",
                total,
                bytes.len() as u64,
                limits.max_total_string_bytes,
            )?;
        }
    }
    for p in assets
        .materials
        .iter()
        .filter_map(|m| m.program.as_deref())
        .filter_map(|p| p.post_process())
    {
        let bytes = p
            .to_package_bytes()
            .map_err(|e| Error::invalid("ScenePost", "", e))?;
        add(
            "全部字符串字节",
            total,
            bytes.len() as u64,
            limits.max_total_string_bytes,
        )?;
    }
    for program in programs(assets) {
        add(
            "全部字符串字节",
            total,
            program_source::source_bytes(program)?,
            limits.max_total_string_bytes,
        )?;
    }
    Ok(())
}

/// Scene 内联图冷准入；完整声明均验证，未启用不能藏匿非法图。
pub fn validate_render_scene_material_graphs(
    scene: &crate::canvas_scene::CanvasSceneSnapshot,
    limits: Limits,
    decoded_bank_bytes: u64,
) -> Result<(), Error> {
    let mut payload = decoded_bank_bytes;
    let mut text = 0u64;
    for object in &scene.objects {
        if let Some(xor_asset::MaterialGraphOverride::Graph(source)) = &object.material.inline_graph
        {
            let encoded = graph_source::encode(source)?;
            add(
                "场景图源字节",
                &mut text,
                encoded.len() as u64,
                limits.max_total_string_bytes.min(limits.max_metadata_bytes),
            )?;
            let remaining = limits.max_decoded_payload_bytes.saturating_sub(payload);
            let compiled = xor_asset::compile_shared_material_graph(
                source.clone(),
                xor_asset::MaterialGraphLimits {
                    max_working_bytes: remaining,
                    ..Default::default()
                },
            )
            .map_err(|e| Error::invalid("场景材质图", &object.id, e))?;
            add(
                "解码载荷与场景材质图",
                &mut payload,
                graph_source::retained_bytes(&compiled)?,
                limits.max_decoded_payload_bytes,
            )?;
        }
    }
    Ok(())
}
