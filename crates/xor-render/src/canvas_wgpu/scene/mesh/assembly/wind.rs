//! 同作者配方只冷登记一次；时间不进入batch/物理几何身份。
use super::*;
use crate::canvas_wgpu::{scene::wind::recipe::WindRecipe, CanvasRenderError};
pub(super) fn register(
    output: &mut SceneMesh,
    lookup: &mut HashMap<[u32; 7], u32>,
    object: &CanvasSceneObject,
) -> Result<Option<u32>, CanvasRenderError> {
    let Some(p) = object.wind.filter(|p| p.enabled) else {
        return Ok(None);
    };
    let recipe = WindRecipe::new(p)?;
    if let Some(slot) = lookup.get(&recipe.key) {
        return Ok(Some(*slot));
    }
    let slot = u32::try_from(output.wind_recipes.len())
        .map_err(|_| crate::canvas_wgpu::scene::wind::invalid("风配方目录溢出"))?;
    output.wind_recipes.push(recipe);
    lookup.insert(recipe.key, slot);
    Ok(Some(slot))
}
