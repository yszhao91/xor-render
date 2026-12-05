//! 高光有效值的共同覆盖；原纹理只合成一次，IOR同时进入局部玻璃材质。
use super::fields;
use crate::canvas_wgpu::CanvasRenderError;
use xor_xsl::MaterialSurfaceField as F;

pub(super) fn source() -> String {
    let factor = F::SpecularFactor.descriptor();
    let color = F::SpecularColor.descriptor();
    let ior = F::Ior.descriptor();
    let (f, c, i) = (
        fields::member(factor),
        fields::member(color),
        fields::member(ior),
    );
    let fb = factor.surface.unwrap().connected_bit();
    let cb = color.surface.unwrap().connected_bit();
    let ib = ior.surface.unwrap().connected_bit();
    format!(
        r#"
fn ag_valid_specular_factor(v:f32)->bool {{return ag_finite(v)&&v>=0.0&&v<=1.0;}}
fn ag_valid_specular_color(v:vec3<f32>)->bool {{return ag_finite3(v)&&all(v>=vec3<f32>(0.0));}}
fn ag_valid_ior(v:f32)->bool {{return ag_finite(v)&&(v==0.0||v>=1.0);}}
// 连接位只由共同域检查发射；未连字段逐个保留原有效值和None身份。
fn ag_specular_values(original:SpecularValues,a:AuthorSurface)->SpecularValues {{
 var result=original;
 if (a.connected&{fb}u)!=0u {{result.factor=a.{f};result.enabled=true;}}
 if (a.connected&{cb}u)!=0u {{result.color=a.{c};result.enabled=true;}}
 if (a.connected&{ib}u)!=0u {{result.ior=a.{i};result.enabled=true;}}
 return result;
}}
"#
    )
}
pub(super) fn apply(body: &mut String) -> Result<(), CanvasRenderError> {
    let candidates = [
        (
            "let optics=material_specular(material);",
            "material_specular_values(material,1.0,vec3<f32>(1.0))",
        ),
        (
            "let optics=sample_material_specular(input,material,uv_dx,uv_dy);",
            "sample_material_specular_values(input,material,uv_dx,uv_dy)",
        ),
    ];
    let found = candidates
        .iter()
        .filter(|(marker, _)| body.contains(*marker))
        .collect::<Vec<_>>();
    if found.len() != 1 {
        return Err(super::super::directory::error(
            "高光有效值真实接点缺失或重复",
        ));
    }
    let (marker, value) = *found[0];
    if body.matches(marker).count() != 1 {
        return Err(super::super::directory::error("高光有效值真实接点重复"));
    }
    let replacement=format!("let ag_optics=ag_specular_values({value},author_result);\nmaterial.optics.x=ag_optics.ior;material.optics.y=select(0.0,1.0,ag_optics.enabled);\nlet optics=specular_surface(ag_optics);");
    *body = body.replacen(marker, &replacement, 1);
    Ok(())
}
