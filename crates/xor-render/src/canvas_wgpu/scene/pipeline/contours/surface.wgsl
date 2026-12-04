// 独立module唯一显示常量；不占材质/层/作者身份的任何保留位。
override AUTHOR_CONTOUR_MASK:u32=0u;

fn author_contour_coverage(input:SceneOutput)->f32 {
    let dx=dpdx(input.author_barycentric);
    let dy=dpdy(input.author_barycentric);
    var nearest=2.0;
    for(var i=0u;i<3u;i+=1u) {
        let scale=max(abs(dx[i]),abs(dy[i]));
        // 尺度化hypot避免细长三角导数平方溢出；无效导数不画假线。
        if (AUTHOR_CONTOUR_MASK&(1u<<i))!=0u && scale>0.0 && scale<=3.4028234e38 {
            let x=dx[i]/scale;
            let y=dy[i]/scale;
            let distance=(max(input.author_barycentric[i],0.0)/scale)/sqrt(x*x+y*y);
            nearest=min(nearest,distance);
        }
    }
    // 与原LineList一致为physical pixel；DPI不会变更作者或几何容差。
    // 半像素实色核心+半像素内侧过渡；这只是覆盖宽度，不改任何深度。
    return 1.0-smoothstep(0.5,1.0,nearest);
}
fn author_contour_color(input:SceneOutput,shaded:vec4<f32>,coverage:f32)->vec4<f32> {
    let contour=edge_color(input);
    // 两色均沿原1/64线性HDR存储单位；alpha/Mask/depth保持原Surface合同。
    return vec4<f32>(mix(shaded.rgb,contour.rgb,coverage),shaded.a);
}

@fragment
fn fs_scene(input: SceneOutput, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let coverage = author_contour_coverage(input);
    return author_contour_color(input, shade_contour_surface(input, front), coverage);
}
