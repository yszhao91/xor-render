//! 冷目录使用fallible容量申请；CPU分配失败同样退回已获准GPU票据。
use super::validation;
use crate::canvas_wgpu::CanvasRenderError;

pub(super) fn vector<T>(count: u32) -> Result<Vec<T>, CanvasRenderError> {
    let count = usize::try_from(count).map_err(|_| validation::overflow())?;
    let mut values = Vec::new();
    values
        .try_reserve_exact(count)
        .map_err(|_| validation::invalid("压缩冷目录CPU容量申请失败"))?;
    Ok(values)
}

pub(super) fn route_vector<T>(count: usize) -> Result<Vec<T>, CanvasRenderError> {
    vector(u32::try_from(count).map_err(|_| validation::overflow())?)
}
