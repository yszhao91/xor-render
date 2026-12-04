//! 当前程序目录只保存作者源；Graph与Native共享继承、关闭和替换语义。
use super::super::{
    io::{Reader, Writer},
    RenderAssetPackageError as Error,
};
use crate::production::MaterialProgramOverride;
use std::sync::Arc;

pub(in crate::production::asset_package) fn read(
    r: &mut Reader<'_>,
) -> Result<Option<Arc<xor_asset::ReadyMaterialProgram>>, Error> {
    use xor_asset::ReadyMaterialProgram as P;
    match r.u8()? {
        0 => Ok(None),
        tag @ (1 | 2) => {
            r.reserve_ready_surface_program()?;
            let program = if tag == 1 {
                r.graph_program()?
            } else {
                r.native_program()?
            };
            Ok(Some(P::from_surface(program)))
        }
        3 => r
            .post_process_program()
            .map(|p| Some(Arc::new(P::PostProcess(p)))),
        _ => Err(Error::invalid("材质程序", "", "未知或越版本的资产程序标签")),
    }
}
pub(in crate::production::asset_package) fn write(
    w: &mut Writer,
    program: &Option<Arc<xor_asset::ReadyMaterialProgram>>,
) -> Result<(), Error> {
    use xor_asset::ReadyMaterialProgram as P;
    match program.as_deref() {
        None => w.u8(0),
        Some(P::Surface(p)) if p.as_graph().is_some() => {
            w.u8(1)?;
            w.material_graph(p.as_graph().unwrap())
        }
        Some(P::Surface(p)) => {
            w.u8(2)?;
            w.native_program(p)
        }
        Some(P::PostProcess(p)) => {
            w.u8(3)?;
            w.post_process_program(p)
        }
    }
}
pub(in crate::production::asset_package) fn read_override(
    r: &mut Reader<'_>,
) -> Result<Option<MaterialProgramOverride>, Error> {
    match r.u8()? {
        0 => Ok(None),
        1 => Ok(Some(MaterialProgramOverride::Disabled)),
        2 => r
            .graph_program()
            .map(|p| Some(MaterialProgramOverride::Program(p))),
        3 => r
            .native_program()
            .map(|p| Some(MaterialProgramOverride::Program(p))),
        _ => Err(Error::invalid("材质程序", "", "未知或越版本的实例程序标签")),
    }
}
pub(in crate::production::asset_package) fn write_override(
    w: &mut Writer,
    program: &Option<MaterialProgramOverride>,
) -> Result<(), Error> {
    match program {
        None => w.u8(0),
        Some(MaterialProgramOverride::Disabled) => w.u8(1),
        Some(MaterialProgramOverride::Program(p)) if p.as_graph().is_some() => {
            w.u8(2)?;
            w.material_graph(p.as_graph().unwrap())
        }
        Some(MaterialProgramOverride::Program(p)) => {
            w.u8(3)?;
            w.native_program(p)
        }
    }
}
