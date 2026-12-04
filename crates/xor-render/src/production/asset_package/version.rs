//! 运行包是可重建派生物；正常入口只接受当前格式，不维护旧包迁移器。
use super::RenderAssetPackageError as Error;
/// 当前发布包版本，旧包必须从项目作者源重新构建。
pub const RENDER_ASSET_PACKAGE_VERSION: u32 = 40;
pub(super) fn validate(value: u32) -> Result<(), Error> {
    if value == RENDER_ASSET_PACKAGE_VERSION {
        Ok(())
    } else {
        Err(Error::UnsupportedVersion(value))
    }
}
