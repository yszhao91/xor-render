use crate::importers::texture_filter::{build, FilterPlan};
use crate::{
    TextureImportSettings, TextureMipBuildLimits, TextureMipRecipe, TextureNormalStatistics,
    TextureNormalY, TexturePayload,
};
pub(super) fn payload(
    source: [u32; 2],
    bytes: &[u8],
    max_size: u32,
    negative: bool,
    statistics: bool,
) -> TexturePayload {
    let settings = TextureImportSettings {
        srgb: false,
        max_size,
        mip_recipe: TextureMipRecipe::TangentNormal {
            source_y: if negative {
                TextureNormalY::Negative
            } else {
                TextureNormalY::Positive
            },
        },
        normal_statistics: if statistics {
            TextureNormalStatistics::MomentsV1
        } else {
            TextureNormalStatistics::Disabled
        },
        ..Default::default()
    };
    let plan = FilterPlan::new(
        source,
        bytes.len() as u64,
        &settings,
        TextureMipBuildLimits::default(),
    )
    .unwrap();
    build(bytes.to_vec(), plan, &settings).unwrap()
}
pub(super) fn moments(mip: &super::super::NormalMomentMip, index: usize) -> [f64; 8] {
    std::array::from_fn(|channel| {
        let plane = if channel < 4 {
            &mip.mean_qxx
        } else {
            &mip.qyy_cross
        };
        let offset = index * 8 + (channel % 4) * 2;
        super::super::half::decode(u16::from_le_bytes(
            plane[offset..offset + 2].try_into().unwrap(),
        ))
        .unwrap()
    })
}
