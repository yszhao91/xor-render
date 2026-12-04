//! 独立用途目录不覆盖作者主身份；源证明和版本只由一次Cook发布。
use super::{AssetId, ImportOptions, ImportResult, ImportedSourceOutput};
use crate::{TextureAlphaFilter, TextureMipBuildLimits, TextureMipRecipe};
use xor_base::{XorError, XorResult};

/// 单来源请求/规范配方/持久角色目录的共同数量上限；不替代任何像素字节额度。
pub const MAX_TEXTURE_ROLES_PER_SOURCE: usize = 64;

/// 请求同次捕获的有界规范配方；不同裁剪参数也是不同角色，额度仍为整批联合值。
#[derive(Debug, Clone)]
pub struct TextureRoleImportRequest {
    pub recipes: Vec<TextureMipRecipe>,
    pub max_source_bytes: u64,
    pub limits: TextureMipBuildLimits,
    /// 调用者仍持有的实际纹理owner逻辑容量；不代表RSS或其他消费者持有者。
    pub retained_source_bytes: u64,
}
#[derive(Debug)]
pub struct ImportedTextureRole {
    pub recipe: TextureMipRecipe,
    pub data: Vec<u8>,
}
#[derive(Debug)]
pub struct ImportedTextureRoleOutput {
    pub primary: ImportedSourceOutput,
    pub roles: Vec<ImportedTextureRole>,
}
#[derive(Debug)]
pub struct TextureRoleCookResult {
    pub imported: ImportResult,
    pub roles: Vec<ImportedTextureRole>,
}

fn validate_recipe(recipe: TextureMipRecipe) -> XorResult<()> {
    match recipe {
        TextureMipRecipe::Color {
            alpha:
                TextureAlphaFilter::Independent
                | TextureAlphaFilter::CutoffCoverage { .. }
                | TextureAlphaFilter::MaskAreaProbability { .. },
        }
        | TextureMipRecipe::LinearData
        | TextureMipRecipe::TangentNormal { .. } => {
            recipe.validate_srgb(matches!(recipe, TextureMipRecipe::Color { .. }))
        }
        _ => Err(XorError::message(
            "纹理角色只允许Independent/明确裁剪或面积概率颜色、线性数据、切线法线",
        )),
    }
}
/// 作者已明确法线-Y时沿用其规范化配方；颜色/数据用途不继承别的过滤语义。
pub fn resolved_texture_role_recipe(
    options: &ImportOptions,
    requested: TextureMipRecipe,
) -> XorResult<TextureMipRecipe> {
    validate_recipe(requested)?;
    if matches!(requested, TextureMipRecipe::TangentNormal { .. }) {
        if let actual @ TextureMipRecipe::TangentNormal { .. } =
            TextureMipRecipe::from_metadata(options.metadata.get("mip_recipe").map(String::as_str))?
        {
            return Ok(actual);
        }
    }
    Ok(requested)
}
impl TextureRoleImportRequest {
    /// 在请求目录和像素分配前拒绝无界数量，并按实际source-Y消歧去重。
    pub fn resolved_recipes(&self, options: &ImportOptions) -> XorResult<Vec<TextureMipRecipe>> {
        if self.recipes.len() > MAX_TEXTURE_ROLES_PER_SOURCE
            || self.max_source_bytes == 0
            || self.max_source_bytes > 1 << 30
        {
            return Err(XorError::message("纹理角色请求数量或主源限额无效"));
        }
        let mut result = Vec::with_capacity(self.recipes.len());
        for &recipe in &self.recipes {
            let recipe = resolved_texture_role_recipe(options, recipe)?;
            if !result.contains(&recipe) {
                result.push(recipe);
            }
        }
        result.sort_by_key(|r| r.metadata_value());
        Ok(result)
    }
}
/// sampler/UV不进入身份；同源规范配方产生稳定派生键。
pub fn texture_role_asset_key(id: &AssetId, recipe: TextureMipRecipe) -> XorResult<String> {
    validate_recipe(recipe)?;
    Ok(format!(
        "asset:{:016x}#role:{}",
        id.as_u64(),
        recipe.metadata_value().expect("用途无Legacy")
    ))
}
/// 严格反解析同一规范后缀，不猜另一套名称或静默默认。
pub fn texture_role_recipe_from_suffix(suffix: &str) -> XorResult<TextureMipRecipe> {
    let value = suffix
        .strip_prefix("role:")
        .ok_or_else(|| XorError::message("纹理用途后缀无效"))?;
    let recipe = TextureMipRecipe::from_metadata(Some(value))?;
    validate_recipe(recipe)?;
    if recipe.metadata_value().as_deref() != Some(value) {
        return Err(XorError::message("纹理用途后缀非规范值"));
    }
    Ok(recipe)
}
