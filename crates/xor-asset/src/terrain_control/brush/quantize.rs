//! coverage先量化，再按固定层顺序分配最大余数；严格保持RGB整数和等于A。
use super::invalid;
use xor_base::XorResult;
pub(super) fn quantize(value: [f64; 4]) -> XorResult<[u8; 4]> {
    if value
        .iter()
        .any(|v| !v.is_finite() || *v < -1e-12 || *v > 1. + 1e-12)
    {
        return Err(invalid("控制笔刷产生非法预乘值"));
    }
    let sum = value[..3].iter().sum::<f64>();
    if (sum - value[3]).abs() > 1e-12 {
        return Err(invalid("控制笔刷预乘和与coverage不一致"));
    }
    let alpha = (value[3].clamp(0., 1.) * 255.).round() as u8;
    if alpha == 0 {
        return Ok([0; 4]);
    }
    let quota: [f64; 3] = std::array::from_fn(|i| value[i].max(0.) / sum * f64::from(alpha));
    let mut output = [
        quota[0].floor() as u8,
        quota[1].floor() as u8,
        quota[2].floor() as u8,
        alpha,
    ];
    let allocated = output[..3].iter().map(|v| u16::from(*v)).sum::<u16>();
    let remaining = u16::from(alpha)
        .checked_sub(allocated)
        .ok_or_else(|| invalid("控制量化分配溢出"))?;
    let mut order = [0, 1, 2];
    order.sort_by(|a, b| {
        (quota[*b] - f64::from(output[*b]))
            .total_cmp(&(quota[*a] - f64::from(output[*a])))
            .then_with(|| a.cmp(b))
    });
    if remaining > 3 {
        return Err(invalid("控制量化余数无效"));
    }
    for i in order.iter().take(remaining as usize) {
        output[*i] += 1;
    }
    Ok(output)
}
