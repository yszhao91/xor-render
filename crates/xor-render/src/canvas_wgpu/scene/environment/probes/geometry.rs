//! 独立CPU边界数学仅用于cold校验/合同，不代替GPU反射采样。
#[cfg(test)]
pub(super) fn normalized_weights(confidence: [f64; 2]) -> [f64; 3] {
    let sum = confidence[0] + confidence[1];
    let denominator = sum.max(1.0);
    [
        confidence[0] / denominator,
        confidence[1] / denominator,
        1.0 - sum.min(1.0),
    ]
}
