//! 四附件接收面。仅改变最终解码器私有的两路标记，不修改导出的法线粗糙度、ID 或运动。
//! 湿润非金属表面在有连续 AO 或透光时仍有两个自由标量。用原粗糙度和湿度的符号
//! 区分这两类，保留每个数的全部有效位。只有严格正的正常数才能借用符号。
pub(super) fn producer(src: String) -> String {
    let anchor = "if ground_exposure==1.0 && weather_sky_visibility==1.0 && weather_wetness==0.0 {";
    assert_eq!(src.matches(anchor).count(), 1);
    src.replace(anchor, &format!(r#"
            if metallic==0.0 && weather_wetness>=bitcast<f32>(0x00800000u)
               && roughness>0.0 && ground_exposure==1.0 && weather_sky_visibility==1.0
               && (thin_direct_share==0.0 || occlusion==1.0) {{
                let sheet = thin_direct_share!=0.0;
                result.ambient_light.w=-roughness;
                result.surface_color.w=select(weather_wetness,-weather_wetness,sheet);
                result.surface_response=vec4<f32>(incident_normal,select(occlusion,thin_direct_share,sheet));
                return result;
            }}
            {anchor}"#))
}

pub(super) fn receiver(src: String) -> String {
    let anchor = "if response.w>=10.0 {";
    assert_eq!(src.matches(anchor).count(), 1);
    assert_eq!(src.matches("let roughness=n.w;").count(), 1);
    // response.w<0 的前向回退已在读取私有标记之前返回。
    src.replace("let roughness=n.w;", "let roughness=abs(n.w);")
        .replace(anchor, &format!(r#"if n.w<0.0 {{
        metallic=0.0;
        weather_wetness=abs(color.w);
        thin=select(0.0,response.w,color.w<0.0);
        occlusion=select(response.w*ao,ao,color.w<0.0);
        visibility=shadow_visibility(hit.xyz,response.xyz,normalize(-scene.directional_direction.xyz));
    }} else {anchor}"#))
}
