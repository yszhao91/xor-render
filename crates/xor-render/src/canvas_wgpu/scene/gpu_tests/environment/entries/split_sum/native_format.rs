//! 原生16F验收：独立f64正常数位值二分，不假定RNE、不调用生产half转换。
const MIN_BITS: u16 = 0x0400;
const MAX_BITS: u16 = 0x7bff;
const MIN_NORMAL: f64 = 1.0 / 16384.0;
const MAX_NORMAL: f64 = 65504.0;

/// 正常正half的位值在f64中精确表示，正位码顺序与数值顺序一致。
fn value(bits: u16) -> f64 {
    let exponent = i32::from(bits >> 10);
    f64::from(1024 + (bits & 1023)) * 2.0_f64.powi(exponent - 25)
}

struct Interval {
    lower: u16,
    upper: u16,
}

impl Interval {
    fn new(pre_store: Option<[f64; 2]>) -> Option<Self> {
        let [lower, upper] = pre_store?;
        if !lower.is_finite()
            || !upper.is_finite()
            || lower > upper
            || lower < MIN_NORMAL
            || upper > MAX_NORMAL
        {
            return None;
        }
        // 下端取不大于端点的最大位码；精确half端点只取它本身。
        let (mut lo, mut hi) = (MIN_BITS, MAX_BITS);
        while lo < hi {
            let mid = lo + (hi - lo).div_ceil(2);
            if value(mid) <= lower {
                lo = mid;
            } else {
                hi = mid - 1;
            }
        }
        let lower_bits = lo;
        // 上端取不小于端点的最小位码，不额外扩大一邻或叠加ULP界。
        let (mut lo, mut hi) = (MIN_BITS, MAX_BITS);
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            if value(mid) >= upper {
                hi = mid;
            } else {
                lo = mid + 1;
            }
        }
        Some(Self {
            lower: lower_bits,
            upper: lo,
        })
    }

    fn contains(&self, actual_bits: Option<u16>) -> bool {
        actual_bits.is_some_and(|bits| (self.lower..=self.upper).contains(&bits))
    }
}

pub(super) struct Check {
    pub passed: bool,
    pub report: serde_json::Value,
}

/// 整个独立期望区间必须是正常有限数；实际位码缺失、FTZ/NaN/Inf一律失败。
pub(super) fn check(pre_store: Option<[f64; 2]>, actual_bits: Option<u16>) -> Check {
    let interval = Interval::new(pre_store);
    let passed = interval.as_ref().is_some_and(|i| i.contains(actual_bits));
    let observed_normal = actual_bits.is_some_and(|bits| (MIN_BITS..=MAX_BITS).contains(&bits));
    Check {
        passed,
        report: serde_json::json!({
            "contract":"INDEPENDENT_NORMAL_F64_BIT_INTERVAL",
            "independent_pre_store_interval":pre_store,
            "required_normal_finite_domain":[MIN_NORMAL,MAX_NORMAL],
            "entire_interval_normal_finite":interval.is_some(),
            "allowed_closed_bits":interval.as_ref().map(|i|[i.lower,i.upper]),
            "allowed_closed_bit_values":interval.as_ref().map(|i|[value(i.lower),value(i.upper)]),
            "actual_production16F_bits":actual_bits,
            "actual_production16F_bits_hex":actual_bits.map(|bits|format!("0x{bits:04x}")),
            "actual_normal_finite":observed_normal,
            "actual_production16F_value":actual_bits.filter(|bits|(MIN_BITS..=MAX_BITS).contains(bits)).map(value),
            "passed":passed,"FTZ_exemption":false,"new_epsilon_or_ULP_multiplier":false,
        }),
    }
}

#[test]
fn normal_format_interval_has_exact_endpoints_and_rejects_extra_neighbors() {
    // 已知解析值，不用被测转换生成期望位码。
    for (endpoints, bits) in [
        ([MIN_NORMAL; 2], [0x0400, 0x0400]),
        ([MAX_NORMAL; 2], [0x7bff, 0x7bff]),
        ([1.0; 2], [0x3c00, 0x3c00]),
        ([1.0 + 0.25 / 1024.0, 1.0 + 0.75 / 1024.0], [0x3c00, 0x3c01]),
        // 跨幂时上下间距不同；合法范围跨3码，不固定为两候选。
        ([1.0 - 1.0 / 8192.0, 1.0 + 1.0 / 2048.0], [0x3bff, 0x3c01]),
        ([1.0, 1.0 + 3.0 / 1024.0], [0x3c00, 0x3c03]),
    ] {
        let interval = Interval::new(Some(endpoints)).unwrap();
        assert_eq!([interval.lower, interval.upper], bits);
        for allowed in bits[0]..=bits[1] {
            assert!(check(Some(endpoints), Some(allowed)).passed);
        }
        assert!(!check(Some(endpoints), Some(bits[0] - 1)).passed);
        assert!(!check(Some(endpoints), Some(bits[1] + 1)).passed);
    }
}

#[test]
fn native_format_rejects_missing_nonfinite_subnormal_and_invalid_intervals() {
    for endpoints in [
        None,
        Some([f64::NAN, 1.0]),
        Some([1.0, f64::NAN]),
        Some([f64::NEG_INFINITY, 1.0]),
        Some([1.0, f64::INFINITY]),
        Some([2.0, 1.0]),
        Some([MIN_NORMAL / 2.0, MIN_NORMAL]),
        Some([0.0, 1.0]),
        Some([-1.0, 1.0]),
        Some([MAX_NORMAL, MAX_NORMAL + 1.0]),
    ] {
        assert!(!check(endpoints, Some(0x3c00)).passed);
    }
    // 正常合法独立区间不能给非正常/非有限实际附件任何免检通道。
    for bits in [
        None,
        Some(0),
        Some(0x03ff),
        Some(0x7c00),
        Some(0x7e00),
        Some(0x8000),
    ] {
        assert!(!check(Some([MIN_NORMAL, MAX_NORMAL]), bits).passed);
    }
}
