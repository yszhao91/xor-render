//! 当前运行包的完整渲染配置；不按历史版本合成缺失字段。
mod cascades;
mod current;
mod first_use;
mod screen_ao;
mod specular;
mod streaming;
use super::super::{
    io::{Reader, Writer},
    RenderAssetPackageError as Error,
};
use crate::production::RuntimeRenderOptions;
pub(in crate::production::asset_package) fn read(
    r: &mut Reader<'_>,
) -> Result<RuntimeRenderOptions, Error> {
    let mut config = current::read(r)?;

    let (mode, settings) = cascades::read(r)?;
    config.directional_shadow_mode = mode;
    config.shadow_cascades = settings;

    config.scene_optional_pipeline_limit = r.u32()?;

    config.temporal_aa = match r.u8()? {
        0 => crate::production::TemporalAaMode::Disabled,
        1 => crate::production::TemporalAaMode::Taa,
        2 => crate::production::TemporalAaMode::TaaSsil,
        _ => return Err(Error::invalid("配置", "temporal_aa", "未知时序抗锯齿选项")),
    };

    let (mode, settings) = specular::read(r)?;
    config.specular_aa = mode;
    config.specular_aa_settings = settings;

    screen_ao::read(r, &mut config)?;

    streaming::read(r, &mut config)?;

    config.gpu_occlusion_culling = r.boolean()?;

    first_use::read(r, &mut config)?;
    RuntimeRenderOptions::new(config).map_err(|e| Error::invalid("配置", "", e))
}
pub(in crate::production::asset_package) fn write(
    w: &mut Writer,
    options: &RuntimeRenderOptions,
) -> Result<(), Error> {
    current::write(w, options)?;

    cascades::write(w, options)?;

    w.u32(options.renderer_config().scene_optional_pipeline_limit)?;

    w.u8(match options.renderer_config().temporal_aa {
        crate::production::TemporalAaMode::Disabled => 0,
        crate::production::TemporalAaMode::Taa => 1,
        crate::production::TemporalAaMode::TaaSsil => 2,
    })?;

    specular::write(w, options)?;

    screen_ao::write(w, options)?;

    streaming::write(w, options)?;

    w.boolean(options.renderer_config().gpu_occlusion_culling)?;

    first_use::write(w, options)?;
    Ok(())
}
