//! Surface轮廓的唯一wire映射，每个子网格使用一个字节。
use super::*;

pub(super) fn read(r: &mut Reader<'_>) -> Result<RenderPrimitiveBinding, Error> {
    match r.u8()? {
        0 => Ok(RenderPrimitiveBinding::Surface),
        side_mask @ 1..=7 => Ok(RenderPrimitiveBinding::SurfaceContours { side_mask }),
        _ => Err(Error::invalid("Surface轮廓", "", "轮廓mask仅允许0或1..7")),
    }
}

pub(super) fn write(w: &mut Writer, primitive: RenderPrimitiveBinding) -> Result<(), Error> {
    let mask = match primitive {
        RenderPrimitiveBinding::Surface => 0,
        RenderPrimitiveBinding::SurfaceContours {
            side_mask: side_mask @ 1..=7,
        } => side_mask,
        _ => {
            return Err(Error::invalid(
                "Surface轮廓",
                "",
                "图元/轮廓mask不能由当前wire表达",
            ));
        }
    };
    w.u8(mask)
}
