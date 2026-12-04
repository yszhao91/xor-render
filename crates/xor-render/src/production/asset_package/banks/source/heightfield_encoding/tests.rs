//! 精确边界验证真实联合账本，不以较大的默认限额绕过拒绝。
use super::*;

#[test]
fn heightfield_peak_preserves_explicit_limit_and_reports_each_actual_owner() {
    let stats = Stats {
        decoded_unique_payload_bytes: 1000,
        payload_bytes: 800,
        metadata_bytes: 70,
        ..Default::default()
    };
    // 当前高度H已在D里；实际M capacity80、W capacity810，临时H+header另费。
    let peak = 1000 + 810 + 80 + 100 + 48;
    let limits = Limits {
        max_decoded_payload_bytes: peak,
        ..Default::default()
    };
    let actual = codec_limits(limits, &stats, 80, 100, 810).unwrap();
    assert_eq!(actual.retained_source_bytes + 2 * 100, peak);
    assert_eq!(actual.max_cpu_peak_bytes, peak);
    for limit in [0, peak - 1] {
        let error = codec_limits(
            Limits {
                max_decoded_payload_bytes: limit,
                ..limits
            },
            &stats,
            80,
            100,
            810,
        )
        .unwrap_err()
        .to_string();
        for term in [
            "D=1000B",
            "W=810B",
            "wire=800B",
            "M=80B",
            "wire=70B",
            "H=100B",
            "header=48B",
            "非RSS",
        ] {
            assert!(error.contains(term), "真实拒绝应保留分项：{error}");
        }
    }
    // 多个源已在D内，逐个临时编码只对当前H加一次，不把全部H再次累计。
    let smaller = codec_limits(limits, &stats, 80, 40, 810).unwrap();
    assert_eq!(smaller.retained_source_bytes + 2 * 40, peak - 60);
}

#[test]
fn missing_height_owner_or_overflow_rejects_before_codec_allocation() {
    let limits = Limits {
        max_decoded_payload_bytes: u64::MAX,
        ..Default::default()
    };
    let missing = Stats {
        decoded_unique_payload_bytes: 35,
        ..Default::default()
    };
    assert!(codec_limits(limits, &missing, 0, 36, 0).is_err());
    let overflow = Stats {
        decoded_unique_payload_bytes: u64::MAX,
        ..Default::default()
    };
    assert!(codec_limits(limits, &overflow, 1, 36, 0).is_err());
    assert!(codec_limits(limits, &overflow, 0, 36, 0).is_err());
}
