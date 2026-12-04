//! V19窄尾保留Auto的全部作者原值；旧字节前缀与资产bank不变。
use super::super::super::{
    RenderAssetPackageError as Error,
    io::{Reader, Writer},
};
use crate::production::{
    MaterialTextureStreamingSettings, ProductionRendererConfig, RuntimeRenderOptions,
};
pub(in crate::production::asset_package) fn read(
    r: &mut Reader<'_>,
    config: &mut ProductionRendererConfig,
) -> Result<(), Error> {
    config.material_texture_streaming = MaterialTextureStreamingSettings {
        soft_budget_bytes: r.u64()?,
        max_upload_bytes_per_frame: r.u64()?,
        texels_per_pixel: r.f32()?,
        downshift_delay_frames: r.u32()?,
    };
    Ok(())
}
pub(in crate::production::asset_package) fn write(
    w: &mut Writer,
    options: &RuntimeRenderOptions,
) -> Result<(), Error> {
    let s = options.renderer_config().material_texture_streaming;
    w.u64(s.soft_budget_bytes)?;
    w.u64(s.max_upload_bytes_per_frame)?;
    w.f32(s.texels_per_pixel)?;
    w.u32(s.downshift_delay_frames)?;
    Ok(())
}
