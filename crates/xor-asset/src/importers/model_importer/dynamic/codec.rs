//! Runtime复用Model9同一动态bank，不建立第二动画Serde/codec权威。
use super::*;
/// 大键值保持借用预检后的目录容量摘要；不是RSS或分配器峰值。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModelDynamicSceneProbe {
    pub node_count: u32,
    pub skin_count: u32,
    pub clip_count: u32,
    pub decoded_bytes: u64,
}
/// 验证indexed图、所有三插值的原keys及有限数值。
pub fn validate_model_dynamic_scene(
    scene: &ModelDynamicScene,
    limits: ModelImportLimits,
) -> XorResult<()> {
    validation::validate(scene, limits)
}
/// 精确wire长度与同源准入；不分配大型动画副本。
pub fn encoded_model_dynamic_scene_byte_len(
    scene: &ModelDynamicScene,
    limits: ModelImportLimits,
) -> XorResult<u64> {
    validation::validate(scene, limits)?;
    let bytes = wire::byte_len(scene)?;
    let peak = bytes
        .checked_add(validation::working_bytes(scene)?)
        .ok_or_else(source::budget_error)?;
    if bytes > limits.max_output_bytes
        || peak.max(wire::preflight_capacity(
            bytes,
            scene.nodes.len() as u64,
            scene.skins.len() as u64,
        )?) > limits.max_working_bytes
    {
        return Err(source::budget_error());
    }
    Ok(bytes)
}
pub fn encode_model_dynamic_scene(
    scene: &ModelDynamicScene,
    limits: ModelImportLimits,
) -> XorResult<Vec<u8>> {
    let bytes = encoded_model_dynamic_scene_byte_len(scene, limits)?;
    let mut out = Vec::new();
    out.try_reserve_exact(usize::try_from(bytes).map_err(source::io_error)?)
        .map_err(source::io_error)?;
    wire::append(scene, &mut out)?;
    Ok(out)
}
pub fn probe_model_dynamic_scene(
    bytes: &[u8],
    limits: ModelImportLimits,
) -> XorResult<ModelDynamicSceneProbe> {
    Ok(plan_model_dynamic_scene(bytes, limits)?.probe())
}
pub fn decode_model_dynamic_scene(
    bytes: &[u8],
    limits: ModelImportLimits,
) -> XorResult<ModelDynamicScene> {
    plan_model_dynamic_scene(bytes, limits)?.into_scene()
}
/// 行/支持bounds验证不复制weight数组，所有零权重joint也须合法。
pub fn validate_model_skin_binding(
    binding: &ModelSkinBinding,
    scene: &ModelDynamicScene,
    positions: &[[f32; 3]],
) -> XorResult<()> {
    validate_model_skin_binding_positions(binding, scene, positions.len(), |i| positions[i])
}
/// 直接借交错Render顶点，不复制positions；所有行与正权重joint支持盒同一验证。
pub fn validate_model_skin_binding_positions(
    binding: &ModelSkinBinding,
    scene: &ModelDynamicScene,
    vertex_count: usize,
    position: impl FnMut(usize) -> [f32; 3],
) -> XorResult<()> {
    let skin = scene
        .skins
        .get(binding.skin as usize)
        .ok_or_else(|| XorError::message("skin目录越界"))?;
    let actual = weights::joint_bounds_positions(
        &binding.vertices,
        vertex_count,
        position,
        skin.joints.len(),
    )?;
    if actual != binding.joint_bounds {
        return Err(XorError::message("skin bounds/归一权重不符"));
    }
    Ok(())
}
pub fn model_skin_binding_logical_bytes(binding: &ModelSkinBinding) -> XorResult<u64> {
    (binding.vertices.len() as u64)
        .checked_mul(48)
        .and_then(|n| {
            (binding.joint_bounds.len() as u64)
                .checked_mul(std::mem::size_of::<Option<ModelJointBounds>>() as u64)
                .and_then(|b| n.checked_add(b))
        })
        .ok_or_else(source::budget_error)
}

/// 当前共享typed来源的逻辑容量；evaluator新工作数组需由消费者另行准入。
pub fn model_dynamic_scene_working_bytes(scene: &ModelDynamicScene) -> XorResult<u64> {
    validation::working_bytes(scene)
}
