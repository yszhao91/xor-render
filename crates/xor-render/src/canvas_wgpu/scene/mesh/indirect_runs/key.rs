//! 借用真实绑定键比较；Storage数值与unlit分支由参数表寻址，不生成新的字符串键。
use super::super::SceneBatch;

pub(super) fn compatible(left: &SceneBatch, right: &SceneBatch) -> bool {
    left.primitive == right.primitive
        && left.wind_recipe == right.wind_recipe
        && left.draw_domain == right.draw_domain
        && left.material_key == right.material_key
        && left.default_optics() == right.default_optics()
        && left.mirrored == right.mirrored
        && left.double_sided == right.double_sided
        && left.material.surface.alpha_mode == right.material.surface.alpha_mode
        && left.material.surface.mask_coverage == right.material.surface.mask_coverage
        && left.always_shaded == right.always_shaded
}
