//! 无文件头的方形 R16 高度图；坐标顺序与原高度场一致。
use super::{HeightfieldLimits, HeightfieldPayload, payload::invalid};
use xor_base::XorResult;

impl HeightfieldPayload {
    /// 小端无符号采样映射到 [0, 1]，行沿 +Z、列沿 +X，世界标高由地形变换和 size.y 决定。
    pub fn from_square_r16_le(bytes: &[u8], limits: HeightfieldLimits) -> XorResult<Self> {
        let source_len = bytes.len() as u64;
        let samples = source_len / 2;
        let side = samples.isqrt();
        if !source_len.is_multiple_of(2) || side * side != samples {
            return Err(invalid("R16 需要完整的方形小端 u16 采样网格"));
        }
        let side = u32::try_from(side).map_err(|_| invalid("R16 采样维度越界"))?;
        let budget = HeightfieldLimits {
            retained_source_bytes: limits
                .retained_source_bytes
                .checked_add(source_len)
                .ok_or_else(|| invalid("R16 输入预算溢出"))?,
            ..limits
        };
        budget.checked_bytes(side, side, 2)?;
        let mut heights = Vec::new();
        heights
            .try_reserve_exact(bytes.len() / 2)
            .map_err(|_| invalid("R16 高度分配失败"))?;
        heights.extend(
            bytes
                .as_chunks::<2>()
                .0
                .iter()
                .map(|word| f32::from(u16::from_le_bytes(*word)) / f32::from(u16::MAX)),
        );
        Self::from_heights(side, side, heights.into(), budget)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn r16_preserves_endpoints_grid_order_and_budget() {
        let data = [0_u16, 1, 257, 16384, 32768, 65534, 42000, 123, 65535];
        let bytes: Vec<u8> = data.into_iter().flat_map(u16::to_le_bytes).collect();
        let limits = HeightfieldLimits::default();
        let field = HeightfieldPayload::from_square_r16_le(&bytes, limits).unwrap();
        assert_eq!(field.heights(), data.map(|n| f32::from(n) / 65535.0));
        assert_eq!((field.width(), field.height()), (3, 3));
        assert!(HeightfieldPayload::from_square_r16_le(&bytes[..17], limits).is_err());
        assert!(HeightfieldPayload::from_square_r16_le(&bytes[..12], limits).is_err());
        let low = HeightfieldLimits {
            max_cpu_peak_bytes: 89,
            ..limits
        };
        assert!(HeightfieldPayload::from_square_r16_le(&bytes, low).is_err());
    }
}
