//! v6五槽保留None继承和Some(default)reset；严格集合/有限数在bank深复制前验证。
use super::super::{
    RenderAssetPackageError as Error,
    io::{Reader, Writer},
};
use xor_asset::{MaterialTextureCoordinates, TextureUvTransform};
pub(super) fn read(r: &mut Reader<'_>) -> Result<MaterialTextureCoordinates, Error> {
    Ok(MaterialTextureCoordinates::from_slots(read_slots(r)?))
}
pub(super) fn read_slots<const N: usize>(
    r: &mut Reader<'_>,
) -> Result<[Option<TextureUvTransform>; N], Error> {
    let mut slots = [None; N];
    for slot in &mut slots {
        if r.boolean()? {
            let uv = TextureUvTransform {
                tex_coord: r.u32()?,
                offset: [r.f32()?, r.f32()?],
                rotation: r.f32()?,
                scale: [r.f32()?, r.f32()?],
            };
            uv.validate()
                .map_err(|e| Error::invalid("纹理坐标", "", e))?;
            *slot = Some(uv);
        }
    }
    Ok(slots)
}
pub(super) fn write(w: &mut Writer, coordinates: MaterialTextureCoordinates) -> Result<(), Error> {
    write_slots(w, coordinates.slots())
}
pub(super) fn write_slots<const N: usize>(
    w: &mut Writer,
    slots: [Option<TextureUvTransform>; N],
) -> Result<(), Error> {
    for slot in slots {
        w.boolean(slot.is_some())?;
        if let Some(uv) = slot {
            uv.validate()
                .map_err(|e| Error::invalid("纹理坐标", "", e))?;
            w.u32(uv.tex_coord)?;
            for value in uv.offset {
                w.f32(value)?;
            }
            w.f32(uv.rotation)?;
            for value in uv.scale {
                w.f32(value)?;
            }
        }
    }
    Ok(())
}
