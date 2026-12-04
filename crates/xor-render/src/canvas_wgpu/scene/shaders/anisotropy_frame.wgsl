// 真实base normal框架导数或作者TBN用于方向；不能把coat normal当base资格。
fn anisotropy_frame(input:SceneOutput,material:MaterialParams,front:bool,n:vec3<f32>,ux0:vec2<f32>,uy0:vec2<f32>,px0:vec3<f32>,py0:vec3<f32>)->mat3x3<f32> {
    var raw_t=input.tangent.xyz;var raw_b=input.bitangent;
    if material.flags.z>0.5 && material_sampling.coordinates[1].normal_frame!=0u {
        let ws=max(max(max(abs(px0.x),abs(px0.y)),abs(px0.z)),max(max(abs(py0.x),abs(py0.y)),abs(py0.z)));
        let us=max(max(abs(ux0.x),abs(ux0.y)),max(abs(uy0.x),abs(uy0.y)));
        if ws>0.0 && us>0.0 {
            let px=px0/ws;let py=py0/ws;let ux=ux0/us;let uy=uy0/us;
            let determinant=ux.x*uy.y-ux.y*uy.x;
            if determinant!=0.0 {
                let s=select(-1.0,1.0,determinant>0.0);
                raw_t=(px*uy.y-py*ux.y)*s;raw_b=(py*ux.x-px*uy.x)*s;
            }
        }
    }
    let projected=raw_t-n*dot(n,raw_t);
    // 动态scale0的退化frame用确定垂直轴；普通作者资格仍冷门禁，不由此放过坏资产。
    let axis=select(vec3(1.0,0.0,0.0),vec3(0.0,1.0,0.0),abs(n.x)>0.9);
    let fallback=stable_normalize(cross(axis,n),vec3(0.0,0.0,1.0));
    let t=stable_normalize(projected,fallback);
    let b=cross(n,t)*select(-1.0,1.0,dot(cross(n,t),raw_b)>=0.0);
    return mat3x3(t,b,n);
}
