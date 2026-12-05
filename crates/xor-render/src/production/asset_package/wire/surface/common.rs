use crate::production::RenderAlphaMode;
use crate::production::asset_package::{
    RenderAssetPackageError as Error,
    io::{Reader, Writer},
};
use xor_asset::MaterialMaskCoverage;
pub(in crate::production::asset_package) fn floats<const N: usize>(
    r: &mut Reader<'_>,
) -> Result<[f32; N], Error> {
    let mut values = [0.0; N];
    for v in &mut values {
        *v = r.f32()?;
    }
    Ok(values)
}
pub(in crate::production::asset_package) fn write_floats(
    w: &mut Writer,
    values: &[f32],
) -> Result<(), Error> {
    for value in values {
        w.f32(*value)?;
    }
    Ok(())
}
pub(in crate::production::asset_package) fn alpha(
    r: &mut Reader<'_>,
) -> Result<RenderAlphaMode, Error> {
    match r.u8()? {
        0 => Ok(RenderAlphaMode::Opaque),
        1 => Ok(RenderAlphaMode::Mask),
        2 => Ok(RenderAlphaMode::Blend),
        _ => Err(Error::invalid("材质", "", "未知AlphaMode")),
    }
}
pub(in crate::production::asset_package) fn write_alpha(
    w: &mut Writer,
    alpha: RenderAlphaMode,
) -> Result<(), Error> {
    w.u8(match alpha {
        RenderAlphaMode::Opaque => 0,
        RenderAlphaMode::Mask => 1,
        RenderAlphaMode::Blend => 2,
    })
}
/// V32追加显式覆盖模式，历史读写路径完全不调用此字段。
pub(in crate::production::asset_package) fn coverage(
    r: &mut Reader<'_>,
) -> Result<MaterialMaskCoverage, Error> {
    match r.u8()? {
        0 => Ok(MaterialMaskCoverage::HardCutoff),
        1 => Ok(MaterialMaskCoverage::AreaHash),
        _ => Err(Error::invalid("材质", "", "未知Mask覆盖模式")),
    }
}
pub(in crate::production::asset_package) fn write_coverage(
    w: &mut Writer,
    mode: MaterialMaskCoverage,
) -> Result<(), Error> {
    w.u8(match mode {
        MaterialMaskCoverage::HardCutoff => 0,
        MaterialMaskCoverage::AreaHash => 1,
    })
}
pub(in crate::production::asset_package) fn optional<T>(
    r: &mut Reader<'_>,
    f: impl FnOnce(&mut Reader<'_>) -> Result<T, Error>,
) -> Result<Option<T>, Error> {
    if r.boolean()? {
        Ok(Some(f(r)?))
    } else {
        Ok(None)
    }
}
pub(in crate::production::asset_package) fn write_optional<T>(
    w: &mut Writer,
    value: &Option<T>,
    f: impl FnOnce(&mut Writer, &T) -> Result<(), Error>,
) -> Result<(), Error> {
    w.boolean(value.is_some())?;
    if let Some(value) = value {
        f(w, value)?;
    }
    Ok(())
}
