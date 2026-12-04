//! 完整借用预检后才分配Vec与Arc；每分量保原LE floatbits，包括合法负零。
use super::super::EnvironmentPayload;
use super::{probe_environment_payload, wire, EnvironmentPayloadLimits, Error};

/// 借用预检全部通过且Vec→Arc双份容量获准后，重建不可变环境所有者。
pub fn decode_environment_payload(
    bytes: &[u8],
    limits: EnvironmentPayloadLimits,
) -> Result<EnvironmentPayload, Error> {
    let probe = probe_environment_payload(bytes, limits)?;
    limits.admit(
        probe.encoded_bytes(),
        probe.decoded_bytes(),
        probe.metadata_bytes,
        true,
    )?;
    let count = probe.pixels.len() / 16;
    let mut pixels = Vec::new();
    pixels.try_reserve_exact(count).map_err(wire::allocation)?;
    for raw in probe.pixels.as_chunks::<16>().0 {
        let mut pixel = [0.0; 4];
        for (value, component) in pixel.iter_mut().zip(raw.as_chunks::<4>().0) {
            *value = f32::from_le_bytes(*component);
        }
        pixels.push(pixel);
    }
    // pub safe构造共用唯一不变量；Vec→Arc暂时双份像素已包含在上面的准入。
    EnvironmentPayload::from_rgba32f(probe.width, probe.height, pixels.into(), probe.metadata)
}
