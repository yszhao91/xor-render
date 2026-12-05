//! 只排除能够冷证明无baseDiffuse的材质；纹理/DAG不恒定时不能猜测零贡献。
use crate::production::ResolvedRenderMaterial;
pub(in crate::canvas_wgpu::scene) fn receives_diffuse(m: &ResolvedRenderMaterial) -> bool {
    if m.surface.unlit {
        return false;
    }
    if m.program.is_some() {
        return true;
    }
    if m.surface.metallic == 1.0 && m.textures.metallic_roughness.is_none() {
        return false;
    }
    if m.surface.transmission.is_some_and(|t| t.factor == 1.0)
        && m.textures
            .transmission
            .as_ref()
            .is_none_or(|t| t.factor.is_none())
    {
        return false;
    }
    if m.surface.ior == Some(0.0)
        && m.textures
            .specular
            .as_ref()
            .is_none_or(|t| t.factor.is_none() && t.color.is_none())
    {
        let p = m.surface.specular.unwrap_or_default();
        if p.factor == 1.0 && p.color.iter().all(|c| *c >= 1.0) {
            return false;
        }
    }
    true
}
