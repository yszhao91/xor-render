//! 例程遥测报告的唯一分布装配；复用原Native基准规则，不复制到各宿主。
use serde_json::{json, Value};

pub(crate) fn distribution(mut values: Vec<f64>) -> Value {
    if values.is_empty() {
        return json!({"count":0});
    }
    values.sort_by(f64::total_cmp);
    let n = values.len();
    let q = |f: f64| {
        values[((n as f64 * f).ceil() as usize)
            .saturating_sub(1)
            .min(n - 1)]
    };
    json!({"count":n,"mean":values.iter().sum::<f64>()/n as f64,
        "p50":q(0.5),"p95":q(0.95),"p99":q(0.99),"max":values[n-1],
        "over_16_67ms":values.iter().filter(|v|**v>1000./60.).count(),
        "over_33_33ms":values.iter().filter(|v|**v>1000./30.).count()})
}
