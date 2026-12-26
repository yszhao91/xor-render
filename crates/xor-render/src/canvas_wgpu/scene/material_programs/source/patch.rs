//! 修改原表面有效值与世界法线；原光照、Alpha和导数数学保持唯一实现。
use super::super::directory::error;
use super::{ProgramConsumer, ProgramShaderPatch, ProgramShaderSource};
use crate::canvas_wgpu::CanvasRenderError;
#[cfg(test)]
mod tests;
impl ProgramShaderPatch {
    /// Control只修改生成器拥有的表达式；单程序body不再保存可失效的字节范围。
    pub(super) fn replace_generated(&mut self, from: &str, to: &str) {
        if let Some(start) = self.prelude.find(from) {
            self.prelude.replace_range(start..start + from.len(), to);
        }
    }

    pub(super) fn prepend_generated(&mut self, text: &str) {
        self.prelude.insert_str(0, text);
    }

    pub(in crate::canvas_wgpu::scene) fn apply(
        self,
        mut source: String,
        consumer: ProgramConsumer,
        storage: bool,
    ) -> Result<ProgramShaderSource, CanvasRenderError> {
        source.push_str(if storage {
            "\nfn peek_material(input:SceneOutput)->MaterialParams {let slot=input.material_slot;if slot>=arrayLength(&material_parameters){return MaterialParams();}return material_parameters[slot];}\n"
        } else {"\nfn peek_material(input:SceneOutput)->MaterialParams{return material_parameters;}\n"});
        source.push_str(&self.declarations);
        if matches!(consumer, ProgramConsumer::Main) {
            source.push_str(include_str!("debug.wgsl"));
        }
        // Surface源也包含未使用的fs_scene；只改真正执行的fs_surface，避免无关输出拒绝。
        let start = match consumer {
            ProgramConsumer::Main => source.find("fn fs_scene("),
            ProgramConsumer::SurfaceRoughness => source.find("@fragment fn fs_surface("),
        }
        .ok_or_else(|| error("缺少真实表面入口"))?;
        // 截止到宿主入口的顶层结束行，防止作者合法的同名局部变量成为替换目标。
        let end = start
            + source[start..]
                .find("\n}")
                .ok_or_else(|| error("真实表面入口未结束"))?
            + 2;
        let mut body = source[start..end].to_owned();
        if self.has_mask {
            super::mask::patch_coverage(&mut body, 0, "sampled, input.color.a")?;
        }
        replace_once(
            &mut body,
            "let material = load_material(input);",
            &format!(
                "{}{} material = load_material(input);",
                self.prelude,
                if matches!(consumer, ProgramConsumer::Main) {
                    "var"
                } else {
                    "let"
                }
            ),
        )?;
        replace_once(
            &mut body,
            "clamp(material.pbr.y * sampled_pbr.g, 0.04, 1.0)",
            "ag_roughness(clamp(material.pbr.y * sampled_pbr.g, 0.04, 1.0),author_result)",
        )?;
        // 原主图与Normal/Roughness附件都消费同一世界空间图法线。
        replace_binding(
            &mut body,
            "normal",
            "ag_terrain_normal(ag_terrain_surface_normal(terrain_frame,original_normal,front),author_result,material.pbr.w,front)",
        )?;
        if body.contains("geometric_variance + texture_variance") {
            // 原来先采完全部法线足迹才 select 为零。世界法线接管后不再访问被覆盖的贴图矩。
            replace_once(
                &mut body,
                "let texture_variance = surface_texture_normal_variance(",
                "var texture_variance=0.0; if (author_result.connected&32u)==0u {texture_variance = surface_texture_normal_variance(",
            )?;
            let begin = body
                .find("texture_variance = surface_texture_normal_variance(")
                .unwrap();
            let end = begin
                + body[begin..]
                    .find(';')
                    .ok_or_else(|| error("法线方差表达式未结束"))?
                + 1;
            body.insert(end, '}');
        }
        if matches!(consumer, ProgramConsumer::Main) {
            super::optics::apply(&mut body)?;
            replace_once(
                &mut body,
                "let metallic = clamp(material.pbr.x * sampled_pbr.b, 0.0, 1.0);",
                "var metallic = clamp(material.pbr.x * sampled_pbr.b, 0.0, 1.0);if (author_result.connected&2u)!=0u {metallic=clamp(author_result.metallic,0.0,1.0);}",
            )?;
            // AO扩展已把screenAO后缀并入；先替换作者mix，再按原顺序乘screenAO。
            replace_once(
                &mut body,
                "mix(1.0, sampled_occlusion, material.pbr.z)",
                "select(mix(1.0, sampled_occlusion, material.pbr.z),clamp(author_result.occlusion,0.0,1.0),(author_result.connected&16u)!=0u)",
            )?;
            replace_once(
                &mut body,
                "let emissive = material.emissive.rgb * material.emissive.w * sampled_emissive;",
                "var emissive = material.emissive.rgb * material.emissive.w * sampled_emissive;if (author_result.connected&8u)!=0u {emissive=author_result.emissive;}",
            )?;
            replace_once(
                &mut body,
                "let base = input.color.rgb * material.base_color.rgb * sampled.rgb;",
                "var base = input.color.rgb * material.base_color.rgb * sampled.rgb;if (author_result.connected&1u)!=0u {base=input.color.rgb*author_result.base;}",
            )?;
            replace_once(
                &mut body,
                "let authored_base = material_reflectance(input.color.rgb, material.base_color.rgb, sampled.rgb);",
                "var authored_base = material_reflectance(input.color.rgb, material.base_color.rgb, sampled.rgb);if (author_result.connected&1u)!=0u {authored_base=material_reflectance(input.color.rgb,author_result.base,vec3<f32>(1.0));}",
            )?;
            replace_once(
                &mut body,
                "debug_surface_color(input, material, sampled,",
                "ag_debug_surface_color(author_result,input, material, sampled,",
            )?;
        }
        super::generate::check_capacity(source.len() - (end - start), body.len())?;
        source.replace_range(start..end, &body);
        Ok(ProgramShaderSource::new(source, self.native))
    }
}
fn replace_binding(
    source: &mut String,
    name: &str,
    expression: &str,
) -> Result<(), CanvasRenderError> {
    // 材质图先生成地形法线，之后天气水膜还要在同一表面接点叠加环纹。
    let marker = format!("var {name} =");
    if source.matches(&marker).count() != 1 {
        return Err(error("图法线真实表面接点缺失或重复"));
    }
    let start = source.find(&marker).expect("已验证唯一接点");
    let end = start
        + source[start..]
            .find(';')
            .ok_or_else(|| error("图法线接点未结束"))?
        + 1;
    source.insert_str(end, &format!("\nvar {name}={expression};\n"));
    *source = source.replacen(&marker, &format!("let original_{name} ="), 1);
    Ok(())
}
fn replace_once(source: &mut String, from: &str, to: &str) -> Result<(), CanvasRenderError> {
    if source.matches(from).count() != 1 {
        return Err(error("真实Shader表面接点缺失或重复，候选不能发布"));
    }
    *source = source.replacen(from, to, 1);
    Ok(())
}
