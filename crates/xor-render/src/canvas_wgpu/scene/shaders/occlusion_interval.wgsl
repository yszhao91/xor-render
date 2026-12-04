// 所有区间运算先拒绝非normal/溢出；端点外向四ULP包含f32除法允许的2.5ULP。
fn occ_finite(v: vec4<f32>) -> bool { return all(abs(v) < vec4<f32>(1e30)); }
fn occ_down(v: f32) -> f32 {
    if abs(v) < 0.000000000000000000000000000000000000011754944 { return -0.000000000000000000000000000000000000011754944; }
    let bits = bitcast<u32>(v);
    return bitcast<f32>(select(bits - 4u, bits + 4u, v < 0.0));
}
fn occ_up(v: f32) -> f32 { return -occ_down(-v); }
fn occ_ratio(lo: f32, hi: f32, wlo: f32, whi: f32) -> vec2<f32> {
    let q = vec4<f32>(lo/wlo, lo/whi, hi/wlo, hi/whi);
    return vec2<f32>(occ_down(min(min(q.x,q.y),min(q.z,q.w))),occ_up(max(max(q.x,q.y),max(q.z,q.w))));
}
