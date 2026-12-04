//! 确定wire写入与全部实际载荷容量先准入。
use super::*;
pub(super) fn encode(payload: &TexturePayload) -> XorResult<Vec<u8>> {
    payload.validate()?;
    let raw = check_chain(
        payload
            .mips
            .iter()
            .map(|m| (m.width, m.height, m.rgba8.len())),
        false,
    )?;
    let bc = payload
        .cooked_bc7
        .as_ref()
        .map_or(0, |c| c.mips.iter().map(|m| m.blocks.len() as u64).sum());
    let quality = payload.mip_provenance.is_some();
    let statistics = payload
        .normal_statistics
        .as_ref()
        .map_or(Ok(0), |s| s.encoded_len())?;
    let parameters = payload
        .mip_provenance
        .and_then(TextureMipProvenance::wire_parameters);
    let overhead = if quality { 18 } else { 13 }
        + parameters.as_ref().map_or(0, |p| p.len() as u64)
        + payload.mips.len() as u64 * 16
        + payload
            .cooked_bc7
            .as_ref()
            .map_or(0, |c| 100 + c.mips.len() as u64 * 16);
    let total = raw
        .checked_add(statistics)
        .and_then(|n| n.checked_add(bc))
        .and_then(|n| n.checked_add(overhead))
        .filter(|n| *n <= MAX_BYTES)
        .and_then(|n| usize::try_from(n).ok())
        .ok_or_else(|| XorError::message("纹理联合载荷超过1GiB或地址范围"))?;
    let mut output = Vec::new();
    output
        .try_reserve_exact(total)
        .map_err(|e| XorError::message(format!("纹理wire分配失败: {e}")))?;
    output.extend_from_slice(if payload.normal_statistics.is_some() {
        MOMENTS
    } else if quality {
        QUALITY
    } else if payload.cooked_bc7.is_some() {
        BC7
    } else {
        LEGACY
    });
    output.push(u8::from(payload.srgb));
    if quality {
        output.push(1);
        let provenance = payload.mip_provenance.expect("显式12来源");
        output.extend_from_slice(&provenance.version().to_le_bytes());
        output.push(provenance.wire_tag());
        if let Some(parameters) = parameters {
            output.extend_from_slice(&parameters);
        }
    }
    output.extend_from_slice(&(payload.mips.len() as u32).to_le_bytes());
    for mip in &payload.mips {
        put(&mut output, mip.width, mip.height, &mip.rgba8);
    }
    if quality {
        output.push(u8::from(payload.cooked_bc7.is_some()));
    }
    if let Some(chain) = &payload.cooked_bc7 {
        output.extend_from_slice(&chain.author_mips_digest);
        output.extend_from_slice(&chain.encoder_profile_fingerprint);
        output.extend_from_slice(&chain.encoded_payload_digest);
        output.extend_from_slice(&(chain.mips.len() as u32).to_le_bytes());
        for mip in &chain.mips {
            put(&mut output, mip.width, mip.height, &mip.blocks);
        }
    }
    if let Some(statistics) = &payload.normal_statistics {
        crate::importers::normal_moments::write_into(&mut output, statistics);
    }
    debug_assert_eq!(output.len(), total);
    Ok(output)
}
fn put(output: &mut Vec<u8>, width: u32, height: u32, bytes: &[u8]) {
    output.extend_from_slice(&width.to_le_bytes());
    output.extend_from_slice(&height.to_le_bytes());
    output.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
    output.extend_from_slice(bytes);
}
