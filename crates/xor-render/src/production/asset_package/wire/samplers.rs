//! v5固定五个optional描述；未知枚举/非canonical bool由纯Reader严格拒绝。
use super::super::{
    RenderAssetPackageError as Error,
    io::{Reader, Writer},
};
use xor_asset::{MaterialTextureSamplers, TextureSamplerDescriptor};
pub(super) fn read(r: &mut Reader<'_>) -> Result<MaterialTextureSamplers, Error> {
    Ok(MaterialTextureSamplers::from_slots(read_slots(r)?))
}
pub(super) fn read_slots<const N: usize>(
    r: &mut Reader<'_>,
) -> Result<[Option<TextureSamplerDescriptor>; N], Error> {
    let mut slots = [None; N];
    for slot in &mut slots {
        if r.boolean()? {
            let codes: [u8; 4] = r.take(4)?.try_into().expect("固定4B已验证");
            *slot = Some(
                TextureSamplerDescriptor::from_codes(codes)
                    .map_err(|e| Error::invalid("sampler", "", e))?,
            );
        }
    }
    Ok(slots)
}
pub(super) fn write(w: &mut Writer, s: MaterialTextureSamplers) -> Result<(), Error> {
    write_slots(w, s.slots())
}
pub(super) fn write_slots<const N: usize>(
    w: &mut Writer,
    slots: [Option<TextureSamplerDescriptor>; N],
) -> Result<(), Error> {
    for slot in slots {
        w.boolean(slot.is_some())?;
        if let Some(s) = slot {
            w.bytes(&s.codes())?;
        }
    }
    Ok(())
}
