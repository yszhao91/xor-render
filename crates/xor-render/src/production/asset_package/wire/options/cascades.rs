//! v4追加25字节作者配置；不依赖Rust布局，不修正非法请求。
use super::super::super::{
    RenderAssetPackageError as Error,
    io::{Reader, Writer},
};
use crate::production::{
    DirectionalShadowMode as Mode, RuntimeRenderOptions, ShadowCascadeSettings as Settings,
};

pub(super) fn read(r: &mut Reader<'_>) -> Result<(Mode, Settings), Error> {
    let mode = match r.u8()? {
        0 => Mode::Single,
        1 => Mode::Cascades2,
        2 => Mode::Cascades4,
        _ => {
            return Err(Error::invalid(
                "配置",
                "directional_shadow_mode",
                "未知级联模式",
            ));
        }
    };
    let settings = Settings {
        max_distance: r.f32()?,
        split_lambda: r.f32()?,
        blend_fraction: r.f32()?,
        fade_fraction: r.f32()?,
        normal_bias_texels: r.f32()?,
        receiver_bias_texels: r.f32()?,
    };
    settings
        .validate()
        .map_err(|error| Error::invalid("配置", error.field, error))?;
    Ok((mode, settings))
}

pub(super) fn write(w: &mut Writer, options: &RuntimeRenderOptions) -> Result<(), Error> {
    let config = options.renderer_config();
    w.u8(match config.directional_shadow_mode {
        Mode::Single => 0,
        Mode::Cascades2 => 1,
        Mode::Cascades4 => 2,
    })?;
    for value in config.shadow_cascades.values() {
        w.f32(value)?;
    }
    Ok(())
}
