//! 验证实际RGBA8/BC7尾与288B合同；所有算术先于资源及业务发布。
use super::coating_validation::valid as validate_coating;
use super::MaterialGraphLayout;
use crate::production::ProductionGraphError;

pub(in crate::production::frame_graph) fn validate(
    layout: &MaterialGraphLayout,
) -> Result<(), ProductionGraphError> {
    let invalid = || {
        ProductionGraphError::InvalidGraph("材质图目录不是合法实际纹理尾链／288B采样描述".into())
    };
    if layout
        .named_parameters
        .is_some_and(|(id, bytes, _)| id == 0 || bytes == 0 || bytes % 16 != 0)
        || layout
            .named_parameter_replay
            .windows(2)
            .any(|p| p[0].0 >= p[1].0)
        || layout
            .named_parameter_replay
            .iter()
            .any(|(id, bytes)| *id == 0 || *bytes == 0 || bytes % 16 != 0)
    {
        return Err(invalid());
    }
    if !super::physical::valid(layout)
        || !super::surface_sampling::valid(layout)
        || !super::specular_validation::valid(layout)
        || !validate_coating(layout)
        || !super::statistics::validate(layout)
        || layout
            .textures
            .windows(2)
            .any(|pair| pair[0].key >= pair[1].key)
        || layout.textures.iter().any(|texture| {
            let largest = texture.extent[0].max(texture.extent[1]);
            texture.key.is_empty()
                || texture.extent.contains(&0)
                || texture.first_source_mip >= u32::BITS
                || texture.mip_count == 0
                || texture.mip_count > u32::BITS - largest.leading_zeros()
                || texture.logical_bytes().is_none()
                || texture.format.is_bc7() != texture.derived_payload_digest.is_some()
                || (texture.format.is_bc7()
                    && texture.extent.iter().any(|edge| !edge.is_multiple_of(4)))
        })
        || layout.sampling.windows(2).any(|pair| pair[0] >= pair[1])
        || layout.sampling.iter().any(|row| {
            !super::source_mips::valid(&row[52..])
                || row[11] != 0
                || row[10] & !15 != 0
                || row[10] & 6 == 6
                || (row[10] != 0 && (!layout.normal_statistics_bank || row[10] & 1 == 0))
                || row[..10].iter().any(|bits| {
                    let value = f32::from_bits(*bits);
                    !value.is_finite() || value <= 0.0
                })
                || row[12..52].as_chunks::<8>().0.iter().any(|slot| {
                    slot[3] > 1
                        || slot[7] > 1
                        || [0, 1, 2, 4, 5, 6]
                            .into_iter()
                            .any(|i| !f32::from_bits(slot[i]).is_finite())
                })
        })
        || layout
            .mask_sources
            .windows(2)
            .any(|pair| pair[0] >= pair[1])
        || (!layout.fallback_bank && !layout.mask_sources.is_empty())
        || (!layout.mask_sources.is_empty() && layout.sampling.is_empty())
    {
        return Err(invalid());
    }
    Ok(())
}
