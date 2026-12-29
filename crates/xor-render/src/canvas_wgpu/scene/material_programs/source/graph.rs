//! 原图可达节点的唯一发射；固定局部前缀不携带目录ordinal。
use super::super::directory::error;
use super::{expression, fields, reachability, sampling, ProgramConsumer};
use crate::canvas_wgpu::CanvasRenderError;
use xor_asset::{CompiledMaterialGraph, MaterialGraphOperation as Op};

pub(super) struct Emitted {
    pub body: String,
    pub slots: u16,
    pub terrain_slots: u16,
    pub arm_layers: u8,
    /// 位 i 表示需要第 i 种槽组合，i 自身是三个 PBR 槽的掩码。
    pub terrain_groups: u16,
}

pub(super) fn emit(
    graph: &CompiledMaterialGraph,
    consumer: ProgramConsumer,
    available_texture_mask: u16,
    prelude: &mut String,
) -> Result<Emitted, CanvasRenderError> {
    let reachable = reachability::reachable(graph, consumer);
    let groups = super::terrain_groups::plan(graph, &reachable);
    let gates = super::terrain_usage::gates(graph, &reachable, consumer);
    let height = super::height_group::plan(graph, &reachable, &gates);
    let scheduled = height.is_some() && super::terrain_schedule::layers();
    let prefix = "ag1";
    let mut result = Emitted {
        body: String::new(),
        slots: 0,
        terrain_slots: 0,
        arm_layers: 0,
        terrain_groups: 0,
    };
    if gates.iter().any(Option::is_some) {
        result.body.push_str("let ag_observe_layers=false;\n");
    }
    for (node, instruction) in graph.instructions().iter().enumerate() {
        if !reachable[node] {
            continue;
        }
        if let Op::Sample { slot, uv } = &instruction.operation {
            let slot = slot.ordinal();
            if available_texture_mask & (1 << slot) == 0 {
                return Err(error("作者图实际可达Sample使用了本GPU族未绑定的扩展槽"));
            }
            result.slots |= 1 << slot;
            let uv_name = format!("{prefix}_uv{node}");
            if let Some(input) = uv {
                prelude.push_str(&reachability::uv_prelude(graph, *input, &uv_name)?);
                prelude.push_str(&format!(
                    "let {uv_name}_dx=dpdx({uv_name});let {uv_name}_dy=dpdy({uv_name});\n"
                ));
            } else {
                prelude.push_str(&sampling::original_uv(slot, &uv_name));
            }
            result.body.push_str(&format!("let {prefix}_s{node}=ag_sample_{slot}({uv_name},{uv_name}_dx,{uv_name}_dy,{});\nlet {prefix}_n{node}={prefix}_s{node}.value;\n", u32::from(uv.is_some())));
        } else {
            let group = groups.get(node).copied().flatten();
            if let Some(slot) = instruction.operation.terrain_texture_slot() {
                if available_texture_mask & (1 << slot.ordinal()) == 0 {
                    return Err(error("地表图采样缺原PBR槽绑定"));
                }
                if let Op::TerrainArmSample { layer, .. } = instruction.operation {
                    result.arm_layers |= 1 << layer;
                } else if group.is_none() {
                    result.terrain_slots |= 1 << slot.ordinal();
                }
            }
            if let Some(value) = height.as_ref().and_then(|h| h.combine(node)) {
                result
                    .body
                    .push_str(&format!("let {prefix}_n{node}={value};\n"));
            } else if let Some(group) = group {
                let slot = instruction
                    .operation
                    .terrain_texture_slot()
                    .expect("组内已验证TerrainSample")
                    .ordinal();
                if group.first == node {
                    let args = expression::terrain_sample_arguments(
                        &instruction.operation,
                        &format!("{prefix}_n"),
                    );
                    result.terrain_groups |= 1 << group.slots;
                    result.body.push_str(&format!(
                        "let {prefix}_group{node}=ag_terrain_group_{}({args});\n",
                        group.slots
                    ));
                }
                result.body.push_str(&format!(
                    "let {prefix}_n{node}={prefix}_group{}.s{slot};\n",
                    group.first
                ));
            } else if let Some((weight, channel)) = gates[node] {
                // 正常权重域内，零项乘高度和颜色都严格为零。全零时保留原第一层回退。
                // 仅 ARM 的显式 LOD 采样进分支，屏幕导数和诊断用的全部层仍有效。
                let value =
                    expression::expression(graph, node, &format!("{prefix}_n"), "author_material")?;
                let guard=format!("if ag_observe_layers || {prefix}_n{weight}[{channel}]!=0.0 || !any({prefix}_n{weight}>vec3<f32>(0.0))");
                if let Some(h) = height.as_ref().filter(|h| h.layer(node).is_some()) {
                    let mask = h.mask;
                    result.terrain_groups |= 1 << mask;
                    let args =
                        expression::arm_arguments(&instruction.operation, &format!("{prefix}_n"));
                    if scheduled {
                        if h.first(node) {
                            super::terrain_schedule::append(&mut result.body, mask, weight, &args);
                        }
                        // 原始 ARM 探针仍逐层覆写，避免改变探针的层号与观察顺序。
                        result.body.push_str(&format!("if ag_observe_layers {{ag_layer{channel}.s2={value};}}let {prefix}_n{node}=ag_layer{channel}.s2;\n"));
                        continue;
                    }
                    let shared = crate::canvas_wgpu::scene::split_light::shared_terrain();
                    if shared && h.first(node) {
                        result.body.push_str(&format!(
                            "let ag_static=ag_static_{mask}(normalize(terrain_frame.base));\n"
                        ));
                    }
                    let extra = if shared { ",ag_static" } else { "" };
                    // GPU 探针仍从独立取样入口观察各轴 LOD，零权重全零回退也保留原值。
                    result.body.push_str(&format!("var ag_layer{channel}:AgTerrainGroup{mask};{guard} {{ag_layer{channel}=ag_height_{mask}({args},{channel}u{extra});if ag_observe_layers {{ag_layer{channel}.s2={value};}}}}let {prefix}_n{node}=ag_layer{channel}.s2;\n"));
                } else {
                    result.body.push_str(&format!("var {prefix}_n{node}=vec4<f32>(0.0);{guard} {{{prefix}_n{node}={value};}}\n"));
                }
            } else {
                result.body.push_str(&format!(
                    "let {prefix}_n{node}={};\n",
                    expression::expression(graph, node, &format!("{prefix}_n"), "author_material")?
                ));
            }
        }
        super::generate::check_capacity(result.body.len(), prelude.len())?;
    }
    result
        .body
        .push_str(&fields::graph_outputs(graph, consumer, prefix));
    Ok(result)
}
