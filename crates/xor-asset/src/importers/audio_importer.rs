/// 音频导入器模块
///
/// 提供音频文件的导入功能，支持多种音频格式：
/// - WAV (无损)
/// - MP3 (有损压缩)
/// - OGG Vorbis (有损压缩)
/// - FLAC (无损压缩)
use crate::asset_id::AssetId;
use crate::import_pipeline::{AssetImporter, ImportOptions};
use serde::{Deserialize, Serialize};
use std::path::Path;
use symphonia::core::codecs::{DecoderOptions, CODEC_TYPE_NULL};
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
use xor_base::XorResult;

/// 音频采样格式
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AudioFormat {
    /// 单声道
    Mono,
    /// 立体声
    Stereo,
    /// 5.1 环绕声
    Surround5_1,
    /// 7.1 环绕声
    Surround7_1,
}

/// 音频导入配置
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AudioImportSettings {
    /// 目标采样率（Hz），None 表示保持原始采样率
    pub target_sample_rate: Option<u32>,
    /// 目标声道格式，None 表示保持原始格式
    pub target_format: Option<AudioFormat>,
    /// 是否归一化音量
    #[serde(default)]
    pub normalize: bool,
    /// 是否启用流式加载（用于大型音频文件）
    #[serde(default)]
    pub streaming: bool,
}

/// 音频数据
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioData {
    /// 音频采样数据（交错格式）
    pub samples: Vec<f32>,
    /// 采样率（Hz）
    pub sample_rate: u32,
    /// 声道数
    pub channels: u32,
    /// 音频格式
    pub format: AudioFormat,
    /// 总时长（秒）
    pub duration: f32,
}

#[path = "audio_importer/decode.rs"]
mod decode;
mod pcm;

/// 音频导入器；同次源捕获解码与来源证明共同发布。
pub struct AudioImporter {
    settings: AudioImportSettings,
}

impl AudioImporter {
    /// 创建新的音频导入器
    pub fn new(settings: AudioImportSettings) -> Self {
        Self { settings }
    }

    /// 归一化音频样本
    fn normalize_samples(&self, samples: &mut [f32]) {
        if samples.is_empty() {
            return;
        }

        let max_amplitude = samples
            .iter()
            .map(|&s| s.abs())
            .max_by(|a, b| a.partial_cmp(b).unwrap())
            .unwrap_or(1.0);

        if max_amplitude > 0.0 {
            let scale = 1.0 / max_amplitude;
            for sample in samples.iter_mut() {
                *sample *= scale;
            }
        }
    }

    /// 转换声道格式
    fn convert_channels(
        &self,
        samples: Vec<f32>,
        from_channels: u32,
        to_format: AudioFormat,
    ) -> Vec<f32> {
        let to_channels = match to_format {
            AudioFormat::Mono => 1,
            AudioFormat::Stereo => 2,
            AudioFormat::Surround5_1 => 6,
            AudioFormat::Surround7_1 => 8,
        };

        if from_channels == to_channels {
            return samples;
        }

        let frame_count = samples.len() / from_channels as usize;
        let mut converted = Vec::with_capacity(frame_count * to_channels as usize);

        for i in 0..frame_count {
            let frame_start = i * from_channels as usize;

            if to_channels == 1 {
                // 转换为单声道：平均所有声道
                let sum: f32 = (0..from_channels)
                    .map(|c| samples[frame_start + c as usize])
                    .sum();
                converted.push(sum / from_channels as f32);
            } else if from_channels == 1 && to_channels == 2 {
                // 单声道转立体声：复制到两个声道
                let sample = samples[frame_start];
                converted.push(sample);
                converted.push(sample);
            } else {
                // 其他转换：简单复制或填充零
                for c in 0..to_channels {
                    if c < from_channels {
                        converted.push(samples[frame_start + c as usize]);
                    } else {
                        converted.push(0.0);
                    }
                }
            }
        }

        converted
    }
}

impl AssetImporter for AudioImporter {
    fn extensions(&self) -> &[&str] {
        &["wav", "mp3", "ogg", "flac"]
    }

    fn import(&self, path: &Path, options: &ImportOptions) -> XorResult<(Vec<u8>, Vec<AssetId>)> {
        let imported = self.import_with_source_proof(path, options, None)?;
        Ok((imported.data, imported.dependencies))
    }
    fn requires_source_proof(&self) -> bool {
        true
    }
    fn import_with_source_proof(
        &self,
        path: &Path,
        _options: &ImportOptions,
        root: Option<&Path>,
    ) -> XorResult<crate::ImportedSourceOutput> {
        use std::io::Read;
        let file =
            std::fs::File::open(path).map_err(|e| xor_base::XorError::message(e.to_string()))?;
        let mut bytes = Vec::new();
        file.take((16 << 20) + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| xor_base::XorError::message(e.to_string()))?;
        if bytes.len() > 16 << 20 {
            return Err(xor_base::XorError::message("音频源超过16MiB"));
        }
        let proof = crate::ImportedSourceProof {
            main: crate::ImportedSourceDependency::from_bytes(
                root.unwrap_or_else(|| path.parent().unwrap_or(Path::new("."))),
                path,
                &bytes,
            )?,
            external: Vec::new(),
        };
        let (data, dependencies) = self.decode_captured(path, bytes)?;
        Ok(crate::ImportedSourceOutput {
            data,
            dependencies,
            source_proof: Some(proof),
        })
    }
}

#[cfg(test)]
mod tests;
