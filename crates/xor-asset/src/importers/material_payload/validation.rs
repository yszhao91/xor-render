//! 原材质和新层同一纯校验，不在字段写入时部分发布。
use super::*;
impl MaterialPayload {
    pub fn validate(&self) -> XorResult<()> {
        if self.schema != MATERIAL_SCHEMA_V12 {
            return Err(XorError::message(format!(
                "材质源{}已淘汰，当前仅支持{MATERIAL_SCHEMA_V12}",
                self.schema
            )));
        }
        self.validate_domain()?;
        if let Some(program) = &self.program {
            program.validate_path()?;
        }
        self.validate_program_artifact()?;
        if let Some(crate::MaterialGraphOverride::Graph(graph)) = &self.graph {
            crate::compile_shared_material_graph(
                graph.clone(),
                crate::MaterialGraphLimits::default(),
            )?;
        }
        self.textures.coordinates.validate()?;
        self.validate_layers()?;
        if self.name.trim().is_empty() {
            return Err(XorError::message("材质名称不能为空"));
        }
        validate_color(self.parameters.base_color.as_ref(), "base_color")?;
        validate_color(self.parameters.emissive_color.as_ref(), "emissive_color")?;
        validate_unit(self.parameters.metallic, "metallic")?;
        validate_unit(self.parameters.roughness, "roughness")?;
        validate_range(
            self.parameters.emissive_strength,
            0.0,
            128.0,
            "emissive_strength",
        )?;
        // 与生产Surface同源：glTF normal.scale允许带符号的任意有限作者值。
        if self
            .parameters
            .normal_scale
            .is_some_and(|value| !value.is_finite())
        {
            return Err(XorError::message("材质参数 normal_scale 必须为有限数"));
        }
        validate_unit(self.parameters.occlusion_strength, "occlusion_strength")?;
        if self
            .parameters
            .alpha_cutoff
            .is_some_and(|v| !v.is_finite() || v < 0.0)
        {
            return Err(XorError::message("alpha_cutoff必须有限且非负"));
        }
        for dependency in self
            .parent
            .iter()
            .map(String::as_str)
            .chain(self.textures.dependencies())
        {
            if dependency.trim().is_empty() {
                return Err(XorError::message("材质依赖路径不能为空"));
            }
        }
        Ok(())
    }
}

fn validate_color<const N: usize>(value: Option<&[f32; N]>, name: &str) -> XorResult<()> {
    if value.is_some_and(|channels| {
        channels
            .iter()
            .any(|channel| !channel.is_finite() || *channel < 0.0)
    }) {
        return Err(XorError::message(format!(
            "材质参数 {name} 必须是非负有限数"
        )));
    }
    Ok(())
}

fn validate_unit(value: Option<f32>, name: &str) -> XorResult<()> {
    validate_range(value, 0.0, 1.0, name)
}

fn validate_range(value: Option<f32>, minimum: f32, maximum: f32, name: &str) -> XorResult<()> {
    if value.is_some_and(|value| !value.is_finite() || !(minimum..=maximum).contains(&value)) {
        return Err(XorError::message(format!(
            "材质参数 {name} 必须位于 [{minimum}, {maximum}]"
        )));
    }
    Ok(())
}
