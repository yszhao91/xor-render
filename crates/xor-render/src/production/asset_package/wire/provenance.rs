//! v3只携单权威来源；先拒绝未知版本/配方/srgb，再读取大bank目录。
use super::super::{
    RenderAssetPackageError as Error,
    io::{Reader, Writer},
};
use xor_asset::TextureMipProvenance;

pub(super) fn read(r: &mut Reader<'_>, srgb: bool) -> Result<Option<TextureMipProvenance>, Error> {
    if !r.boolean()? {
        return Ok(None);
    }
    let version = u16::from_le_bytes(r.take(2)?.try_into().unwrap());
    let tag = r.u8()?;
    // 覆盖过滤参数属于来源v2；历史v1仍严格按原三字节解码。
    let provenance = if version == 3 && tag == 7 {
        TextureMipProvenance::from_wire_probability(version, tag, r.u32()?, r.u32()?)
    } else if version == 2 && tag == 6 {
        TextureMipProvenance::from_wire_coverage(version, tag, r.u32()?, r.u32()?)
    } else {
        TextureMipProvenance::from_wire(version, tag)
    }
    .map_err(|e| Error::invalid("纹理mip来源", "", e))?;
    provenance
        .validate(srgb)
        .map_err(|e| Error::invalid("纹理mip来源", "", e))?;
    Ok(Some(provenance))
}

pub(super) fn write(w: &mut Writer, provenance: Option<TextureMipProvenance>) -> Result<(), Error> {
    w.boolean(provenance.is_some())?;
    if let Some(provenance) = provenance {
        // 作者完整冷验证已确认实际srgb；这里仍验证来源身份，防非法serde值绕wire。
        provenance
            .validate(false)
            .map_err(|e| Error::invalid("纹理mip来源", "", e))?;
        w.bytes(&provenance.version().to_le_bytes())?;
        w.u8(provenance.wire_tag())?;
        if let Some(parameters) = provenance.wire_parameters() {
            w.bytes(&parameters)?;
        }
    }
    Ok(())
}
