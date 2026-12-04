//! 普通 RGBA PNG 作者计划；明确通道、线性 alpha 和容量，无文件副作用或新纹理槽。
use crate::bounded_output::BoundedOutput;
use image::{ImageDecoder, ImageEncoder};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::Cursor;
use xor_base::{XorError, XorResult};
mod decode;
#[cfg(test)]
mod tests;

/// 作者显式选择来源通道；不按文件名推测 opacity。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextureSourceChannel {
    Red,
    Green,
    Blue,
    Alpha,
}

/// Replace 替换 alpha；Multiply 保留原颜色图已有透明度并乘指定线性通道。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextureAlphaComposition {
    Replace,
    Multiply,
}

/// 同尺寸 8bit 颜色与显式 8/16bit 线性 alpha 合成，不缩放、gamma 或预乘 RGB。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TextureChannelRecipe {
    pub version: u32,
    pub alpha_channel: TextureSourceChannel,
    pub alpha_composition: TextureAlphaComposition,
}

/// 联合逻辑容量，零额度保持拒绝；不承诺第三方解码器 RSS 精确上界。
#[derive(Debug, Clone, Copy)]
pub struct TextureChannelLimits {
    pub max_source_bytes: u64,
    pub max_decoded_bytes: u64,
    pub max_working_bytes: u64,
    pub max_output_bytes: u64,
    pub max_dimension: u32,
}
impl Default for TextureChannelLimits {
    fn default() -> Self {
        Self {
            max_source_bytes: 64 << 20,
            max_decoded_bytes: 256 << 20,
            max_working_bytes: 512 << 20,
            max_output_bytes: 64 << 20,
            max_dimension: 8192,
        }
    }
}

/// 正常 sRGB RGB + 线性 alpha PNG，之后仍需原 TextureImporter Cook。
#[derive(Debug)]
pub struct TextureChannelPlan {
    pub png_bytes: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub color_sha256: [u8; 32],
    pub alpha_sha256: [u8; 32],
}

/// 两份字节须由原资产写入 Owner 捕获并证明；本函数不读路径或修改原图。
pub fn plan_texture_alpha(
    color_bytes: &[u8],
    alpha_bytes: &[u8],
    recipe: TextureChannelRecipe,
    limits: TextureChannelLimits,
) -> XorResult<TextureChannelPlan> {
    if recipe.version != 1 {
        return Err(error("通道配方版本必须为 1"));
    }
    let source = add(color_bytes.len() as u64, alpha_bytes.len() as u64)?;
    if source > limits.max_source_bytes {
        return Err(error("通道来源超过额度"));
    }
    let color = decode::describe(color_bytes, limits, false)?;
    let alpha = decode::describe(alpha_bytes, limits, true)?;
    if color.size != alpha.size {
        return Err(error("颜色与 alpha 图尺寸不同，不能隐式缩放"));
    }
    if recipe.alpha_channel == TextureSourceChannel::Alpha && !alpha.has_alpha {
        return Err(error("指定 Alpha 通道的来源没有作者 alpha"));
    }
    let raw = u64::from(color.size[0])
        .checked_mul(color.size[1].into())
        .and_then(|n| n.checked_mul(4))
        .ok_or_else(|| error("通道尺寸溢出"))?;
    // 同时计入原生解码（含 16bit）、颜色 RGBA8 和单通道 mask；不展开 RGBA16。
    let decoded = add(add(color.native, alpha.native)?, add(raw, raw / 4)?)?;
    if decoded > limits.max_decoded_bytes {
        return Err(error("通道联合解码超过额度"));
    }
    let retained = add(add(source, decoded)?, raw)?;
    if retained > limits.max_working_bytes {
        return Err(error("通道联合工作域超过额度"));
    }
    let mut rgba = decode::rgba(color_bytes, limits)?;
    let mask = decode::mask(alpha_bytes, limits, recipe.alpha_channel)?;
    for (pixel, alpha) in rgba.as_chunks_mut::<4>().0.iter_mut().zip(mask) {
        pixel[3] = match recipe.alpha_composition {
            TextureAlphaComposition::Replace => alpha,
            TextureAlphaComposition::Multiply => {
                ((u16::from(pixel[3]) * u16::from(alpha) + 127) / 255) as u8
            }
        };
    }
    // 输出 writer 同时限制 wire 及联合全活域，不能先生成无界 PNG 再检查长度。
    let maximum = limits
        .max_output_bytes
        .min(limits.max_working_bytes - retained);
    let mut output = BoundedOutput::new(maximum);
    image::codecs::png::PngEncoder::new(&mut output)
        .write_image(
            &rgba,
            color.size[0],
            color.size[1],
            image::ExtendedColorType::Rgba8,
        )
        .map_err(error)?;
    // image 0.25.5 在 PNG Writer 析构时补 IEND，并忽略该次写入错误。
    // writer 必须保留失败事实；容量边界不能把缺尾块的 PNG 发布成成功结果。
    let png_bytes = output.into_bytes().map_err(error)?;
    Ok(TextureChannelPlan {
        png_bytes,
        width: color.size[0],
        height: color.size[1],
        color_sha256: Sha256::digest(color_bytes).into(),
        alpha_sha256: Sha256::digest(alpha_bytes).into(),
    })
}

fn add(a: u64, b: u64) -> XorResult<u64> {
    a.checked_add(b).ok_or_else(|| error("通道容量溢出"))
}
fn error(value: impl std::fmt::Display) -> XorError {
    XorError::message(format!("纹理通道合成失败：{value}"))
}
