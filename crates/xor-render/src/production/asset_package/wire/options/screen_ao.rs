//! V17固定14B尾：模式、三个原f32字段与已存在的局部灯目录开关。
use super::super::super::{
    RenderAssetPackageError as Error,
    io::{Reader, Writer},
};
use crate::production::{
    ProductionRendererConfig, RuntimeRenderOptions, ScreenAoMode, ScreenAoSettings,
};
pub(super) fn read(r: &mut Reader<'_>, config: &mut ProductionRendererConfig) -> Result<(), Error> {
    config.screen_ao = match r.u8()? {
        0 => ScreenAoMode::Disabled,
        1 => ScreenAoMode::Ssao,
        _ => return Err(Error::invalid("配置", "screen_ao", "未知屏幕空间遮蔽模式")),
    };
    let settings = ScreenAoSettings {
        radius: r.f32()?,
        intensity: r.f32()?,
        bias: r.f32()?,
    };
    settings
        .validate()
        .map_err(|reason| Error::invalid("配置", "screen_ao_settings", reason))?;
    config.screen_ao_settings = settings;
    config.gpu_local_light_directory = r.boolean()?;
    Ok(())
}
pub(super) fn write(w: &mut Writer, options: &RuntimeRenderOptions) -> Result<(), Error> {
    let c = options.renderer_config();
    c.screen_ao_settings
        .validate()
        .map_err(|reason| Error::invalid("配置", "screen_ao_settings", reason))?;
    w.u8(match c.screen_ao {
        ScreenAoMode::Disabled => 0,
        ScreenAoMode::Ssao => 1,
    })?;
    for value in c.screen_ao_settings.values() {
        w.f32(value)?;
    }
    w.boolean(c.gpu_local_light_directory)?;
    Ok(())
}
