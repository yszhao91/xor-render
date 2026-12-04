// 自动基质函数由xor-asset同源规则生成；此叶只处理表面法线。
fn ag_terrain_normal(original:vec3<f32>,a:AuthorSurface,normal_scale:f32,front:bool)->vec3<f32> {
    if (a.connected&32u)!=0u && dot(a.normal,a.normal)>0.00000001 {
        let base=stable_normalize(original,vec3<f32>(0.0,1.0,0.0));
        let authored=select(-normalize(a.normal),normalize(a.normal),front);
        // 世界空间图法线保留沿几何法线的分量，只缩放切向起伏；scale=1保持原作者法线。
        let normal_component=dot(authored,base);
        let tangent_component=authored-base*normal_component;
        let fallback=select(-base,base,normal_component>=0.0);
        return stable_normalize(base*normal_component+tangent_component*normal_scale,fallback);
    }
    return original;
}
fn ag_terrain_whiteout(n:vec3<f32>,g:vec3<f32>,t:vec3<f32>,b:vec3<f32>,axis:vec3<f32>)->vec3<f32> {
    return normalize(t*(n.x+dot(g,t))+b*(n.y+dot(g,b))+axis*(n.z*dot(g,axis)));
}
