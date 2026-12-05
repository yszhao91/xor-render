//! 真实receiver affine参加同参数目录；与作者图ordinal共享一份银行，不复写graph身份。
use super::*;
pub(super) fn register(
    output: &mut SceneMesh,
    slots: &mut HashMap<ParameterKey, u32>,
    material: &crate::production::ResolvedRenderMaterial,
    lightmap: Option<&crate::canvas_wgpu::scene::materials::lightmap::LightmapBindingKey>,
) -> u32 {
    let mut value = crate::canvas_wgpu::scene::materials::MaterialParameters::from(material);
    if let Some(lm) = lightmap {
        lm.apply(&mut value);
    }
    let key = (
        value.signature(),
        material.program.as_ref().map(|g| g.digest()),
        super::super::super::materials::named::key(&material.named_parameters),
    );
    *slots.entry(key).or_insert_with(|| {
        let slot = output.material_parameters.len() as u32;
        output.material_parameters.push(value);
        output.material_programs.push(material.program.clone());
        output
            .material_named_bindings
            .push(material.named_parameters.clone());
        slot
    })
}
