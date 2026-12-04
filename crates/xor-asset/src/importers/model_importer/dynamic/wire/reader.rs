//! 只借字节游标；checked切片和计数在任何大键值分配之前。
use super::*;
pub(in crate::importers::model_importer) struct Reader<'a> {
    pub data: &'a [u8],
    pub offset: usize,
}
impl<'a> Reader<'a> {
    pub fn take(&mut self, n: usize) -> XorResult<&'a [u8]> {
        let end = self
            .offset
            .checked_add(n)
            .ok_or_else(source::budget_error)?;
        let value = self
            .data
            .get(self.offset..end)
            .ok_or_else(|| XorError::message("动态bank截断"))?;
        self.offset = end;
        Ok(value)
    }
    pub fn u32(&mut self) -> XorResult<u32> {
        Ok(u32::from_le_bytes(
            self.take(4)?.try_into().expect("精确长度"),
        ))
    }
    pub fn f32(&mut self) -> XorResult<f32> {
        Ok(f32::from_bits(self.u32()?))
    }
    pub fn floats<const N: usize>(&mut self) -> XorResult<[f32; N]> {
        let mut out = [0.; N];
        for v in &mut out {
            *v = self.f32()?;
        }
        Ok(out)
    }
    pub fn matrix(&mut self) -> XorResult<[[f64; 4]; 4]> {
        let mut out = [[0.; 4]; 4];
        for v in out.iter_mut().flatten() {
            *v = f64::from_bits(u64::from_le_bytes(
                self.take(8)?.try_into().expect("精确长度"),
            ));
        }
        Ok(out)
    }
    pub fn array(&mut self, count: u32, stride: usize) -> XorResult<&'a [u8]> {
        self.take(
            (count as usize)
                .checked_mul(stride)
                .ok_or_else(source::budget_error)?,
        )
    }
}
pub(in crate::importers::model_importer) fn float(data: &[u8], index: usize) -> f32 {
    f32::from_bits(u32::from_le_bytes(
        data[index * 4..index * 4 + 4]
            .try_into()
            .expect("已预检数值数组"),
    ))
}

pub(in crate::importers::model_importer) fn reserved<T>(count: usize) -> XorResult<Vec<T>> {
    let mut out = Vec::new();
    out.try_reserve_exact(count).map_err(source::io_error)?;
    Ok(out)
}
