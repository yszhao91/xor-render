// 硬遮罩跨视角使用相同浮点运算顺序。未启用 Mask 的材质仍使用负阈值。
fn hard_mask_opacity(vertex_alpha: f32, material_alpha: f32, sampled_alpha: f32) -> f32 {
    return (vertex_alpha * material_alpha) * sampled_alpha;
}

fn hard_mask_discards(alpha: f32, cutoff: f32) -> bool {
    return cutoff >= 0.0 && alpha < cutoff;
}
