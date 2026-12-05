//! 当前完整高光过滤配置；算法模式与参数仍由唯一严格类型验证。
use super::super::super::{
    RenderAssetPackageError as Error,
    io::{Reader, Writer},
};
use crate::production::{
    RuntimeRenderOptions, SpecularAaMode as Mode, SpecularAaSettings as Settings,
};

pub(super) fn read(r: &mut Reader<'_>) -> Result<(Mode, Settings), Error> {
    let mode = match r.u8()? {
        0 => Mode::Disabled,
        1 => Mode::Geometric,
        2 => Mode::GeometricAndTexture,
        3 => Mode::TextureFootprint,
        _ => {
            return Err(Error::invalid(
                "配置",
                "specular_aa",
                "未知或不属于本版本的高光过滤选项",
            ));
        }
    };
    let settings = Settings {
        screen_space_variance: r.f32()?,
        threshold: r.f32()?,
    };
    settings
        .validate()
        .map_err(|error| Error::invalid("配置", "", error))?;
    Ok((mode, settings))
}
pub(super) fn write(w: &mut Writer, options: &RuntimeRenderOptions) -> Result<(), Error> {
    let config = options.renderer_config();
    w.u8(match config.specular_aa {
        Mode::Disabled => 0,
        Mode::Geometric => 1,
        Mode::GeometricAndTexture => 2,
        Mode::TextureFootprint => 3,
    })?;
    for value in config.specular_aa_settings.values() {
        w.f32(value)?;
    }
    Ok(())
}
