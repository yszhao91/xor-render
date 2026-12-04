//! 请求子集返回实际用途，扩充superset仍共用原主票据而不覆盖作者修订。
use super::*;
impl ImportPipeline {
    /// 原接口始终同次capture重算全部本次用途。
    pub fn cook_texture_roles_as(
        &self,
        asset_id: AssetId,
        path: &Path,
        options: &ImportOptions,
        profile: &str,
        request: &TextureRoleImportRequest,
    ) -> XorResult<TextureRoleCookResult> {
        self.execute_cook(cook_execute::CookRequest {
            asset_id,
            path,
            options,
            profile,
            max_source_bytes: request.max_source_bytes,
            roles: Some(request),
            reuse: false,
        })
    }
    /// 命中可验证superset时只返回本次目录；缺用途从同原源重算union，不反推旧mip。
    pub fn cook_or_reuse_texture_roles_as(
        &self,
        asset_id: AssetId,
        path: &Path,
        options: &ImportOptions,
        profile: &str,
        request: &TextureRoleImportRequest,
    ) -> XorResult<TextureRoleCookResult> {
        self.execute_cook(cook_execute::CookRequest {
            asset_id,
            path,
            options,
            profile,
            max_source_bytes: request.max_source_bytes,
            roles: Some(request),
            reuse: true,
        })
    }
}
pub(in crate::import_pipeline) fn validate_role(
    recipe: crate::TextureMipRecipe,
    data: &[u8],
) -> XorResult<()> {
    let provenance = crate::TexturePayload::encoded_mip_provenance(data)?;
    if !(data.starts_with(b"XORTEX12") || data.starts_with(b"XORTEX13")) || data[9] != 1 {
        return Err(xor_base::XorError::message(
            "用途缺少已完成配方的明确wire来源",
        ));
    }
    let p = provenance.ok_or_else(|| xor_base::XorError::message("用途wire缺少来源"))?;
    if p.recipe() != recipe
        || (data[8] == 1) != matches!(recipe, crate::TextureMipRecipe::Color { .. })
    {
        return Err(xor_base::XorError::message(
            "用途wire配方或sRGB与实际角色不同",
        ));
    }
    Ok(())
}
