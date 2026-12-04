//! 手写冻结黄金；不调用被测filter、producer或其量化查表生成expected。
use super::*;

pub(super) fn key(slot: usize) -> String {
    format!("e55-slot-{slot}")
}
pub(super) fn recipe(slot: usize) -> TextureMipRecipe {
    match slot {
        0 => TextureMipRecipe::Color {
            alpha: TextureAlphaFilter::StraightWeighted,
        },
        1 => TextureMipRecipe::TangentNormal {
            source_y: TextureNormalY::Negative,
        },
        2 | 3 => TextureMipRecipe::LinearData,
        4 => TextureMipRecipe::Color {
            alpha: TextureAlphaFilter::Independent,
        },
        _ => unreachable!(),
    }
}
pub(super) fn mip_chain(slot: usize) -> Vec<RenderTextureMip> {
    let rows: Vec<(u32, Vec<u8>)> = match slot {
        // straight weighted：透明blue不参与RGB平均，A仍线性平均并half向上。
        0 => vec![
            (2, vec![255, 0, 0, 255, 0, 0, 255, 0]),
            (1, vec![255, 0, 0, 128]),
        ],
        // -Y只在base翻绿；两等长方向平均归一后XY=sqrt(1/2)，编码为218。
        1 => vec![
            (2, vec![255, 128, 127, 255, 128, 255, 128, 255]),
            (1, vec![218, 218, 128, 255]),
        ],
        // 5->2非整数足迹：首尾重叠半像素，两个gray分别51/153，未量化工作均值102。
        2 => vec![
            (
                5,
                vec![
                    0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 255, 255, 0, 0, 0, 255, 255, 255, 255,
                    255,
                ],
            ),
            (2, vec![51, 51, 51, 255, 153, 153, 153, 255]),
            (1, vec![102, 102, 102, 255]),
        ],
        3 => vec![
            (2, vec![0, 0, 0, 255, 255, 255, 255, 255]),
            (1, vec![128, 128, 128, 255]),
        ],
        // 标准分段sRGB编码线性光0.5为188，绝非字节域128。
        4 => vec![
            (2, vec![0, 0, 0, 255, 255, 255, 255, 255]),
            (1, vec![188, 188, 188, 255]),
        ],
        _ => unreachable!(),
    };
    rows.into_iter()
        .map(|(width, rgba8)| RenderTextureMip {
            width,
            height: 1,
            rgba8: rgba8.into(),
        })
        .collect()
}
pub(super) fn asset(slot: usize) -> RenderTextureAsset {
    RenderTextureAsset {
        key: key(slot),
        revision: 1,
        srgb: slot == 0 || slot == 4,
        // 黄金以Legacy身份正常上传，不让被测provenance令reference翻Y或重过滤。
        mip_provenance: None,
        cooked_bc7: None,
        mips: mip_chain(slot),
    }
}
pub(super) fn source_png(slot: usize) -> &'static [u8] {
    match slot {
        0 => include_bytes!("source/weighted-color.png"),
        1 => include_bytes!("source/normal-y-minus.png"),
        2 => include_bytes!("source/npot-data.png"),
        3 => include_bytes!("source/black-white-data.png"),
        4 => include_bytes!("source/black-white-color.png"),
        _ => unreachable!(),
    }
}
