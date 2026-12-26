//! 仅诊断feature装配：沿原ProgramShaderPatch精确生成，不复制材质解释器。
use super::*;
use xor_asset::MaterialGraphOperation as Op;
mod lod;
#[cfg(test)]
mod tests;

pub(in crate::canvas_wgpu::scene) fn shader_one(
    program: &xor_asset::CompiledMaterialProgram,
    storage: bool,
    base: String,
) -> Result<String, String> {
    let graph = program
        .as_graph()
        .ok_or("地形诊断只接已证明权重语义的图程序")?;
    let mut patch = generate_one(program, ProgramConsumer::Main, 31).map_err(|e| e.to_string())?;
    lod::instrument(&mut patch.declarations)?;
    let base = ProgramShaderPatch {
        declarations: patch.declarations.clone(),
        prelude: patch.prelude.clone(),
        has_mask: patch.has_mask,
        native: patch.native.clone(),
    }
    .apply(base, ProgramConsumer::Main, storage)
    .and_then(ProgramShaderSource::into_host)
    .map_err(|e| e.to_string())?;
    let mut weights = None;
    let mut micro = None;
    let mut arms = [None; 3];
    for (index, instruction) in graph.instructions().iter().enumerate() {
        let destination = match instruction.operation {
            Op::TerrainWeights { .. } => &mut weights,
            Op::TerrainHeightWeights { .. } => &mut micro,
            Op::TerrainArmSample { layer, .. } if layer < 3 => &mut arms[layer as usize],
            _ => continue,
        };
        if destination.replace(index).is_some() {
            return Err("诊断暂只支持一个权重节点和每层一个ARM节点".into());
        }
    }
    let weights = weights.ok_or("选中图没有TerrainWeights")?;
    let micro = micro.ok_or("选中图没有TerrainHeightWeights")?;
    let arms = arms.map(|v| v.ok_or("选中图缺三层ARM"));
    let [a, b, c] = arms;
    let arms = [a?, b?, c?];
    let prefix = "ag1_n";
    let observation = format!(
        "probe_values[1]=vec4<f32>({prefix}{weights},0.0);probe_values[2]=vec4<f32>({prefix}{micro},0.0);probe_values[3]={prefix}{};probe_values[4]={prefix}{};probe_values[5]={prefix}{};\n",
        arms[0], arms[1], arms[2]
    );
    // 诊断输出直接读取三层的原始值，独立于最终混合权重。
    patch.replace_generated(
        "let ag_observe_layers=false;",
        "let ag_observe_layers=true;",
    );
    patch.prelude.push_str(&observation);
    // 单程序导数一致执行；quad输入由真实屏幕相邻点提供，而非CPU sin权重模拟。
    let fragment = format!(
        r#"
@fragment fn fs_material_probe(@builtin(position) pixel:vec4<f32>)->@location(0) vec4<f32>{{
    let xy=vec2<u32>(pixel.xy);let channel=xy.x/2u;let quad=xy.y/2u;
    let corner=(xy.y%2u)*2u+xy.x%2u;let sample=material_probe_input.corners[quad*4u+corner];
    let input=SceneOutput(pixel,sample.world.xyz,vec3<f32>(0.0,1.0,0.0),sample.uv,
        vec4<f32>(1.0),vec4<f32>(1.0,0.0,0.0,1.0),material_probe_input.header.x,
        vec3<f32>(0.0,0.0,-1.0),vec2<u32>(0u));let front=true;
    let uv_dx=dpdx(input.uv);let uv_dy=dpdy(input.uv);
    var probe_values:array<vec4<f32>,11>;
    {}
    let material=load_material(input);
    let sampled_pbr=textureSampleGrad(metallic_roughness_texture,metallic_roughness_sampler,
        slot_uv(input.uv,2u),slot_gradient(uv_dx,2u)*material_sampling.scale_23.xy,
        slot_gradient(uv_dy,2u)*material_sampling.scale_23.xy);
    let fallback=clamp(material.pbr.y*sampled_pbr.g,0.04,1.0);
    probe_values[0]=vec4<f32>(1.0,f32(author_result.connected),f32(input.material_slot),f32(textureNumLevels(metallic_roughness_texture)));
    probe_values[6]=vec4<f32>(author_result.roughness,fallback,ag_roughness(fallback,author_result),material.pbr.y);
    probe_values[7]=vec4<f32>(author_result.normal,f32(textureDimensions(metallic_roughness_texture).x));
    probe_values[8]=probe_lods[0];probe_values[9]=probe_lods[1];probe_values[10]=probe_lods[2];
    return probe_values[channel];
}}
"#,
        patch.prelude
    );
    Ok(format!(
        "{base}\n{}\n{fragment}",
        include_str!("probe_vertex.wgsl")
    ))
}
