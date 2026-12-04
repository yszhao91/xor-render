//! 只从同次捕获的内存音频解码，主源证明不与第二次文件读取分离。
use super::*;
impl AudioImporter {
    pub(super) fn decode_captured(
        &self,
        path: &Path,
        bytes: Vec<u8>,
    ) -> XorResult<(Vec<u8>, Vec<AssetId>)> {
        let mss = MediaSourceStream::new(Box::new(std::io::Cursor::new(bytes)), Default::default());
        // 创建格式提示
        let mut hint = Hint::new();
        if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            hint.with_extension(ext);
        }

        // 探测音频格式
        let probed = symphonia::default::get_probe()
            .format(
                &hint,
                mss,
                &FormatOptions::default(),
                &MetadataOptions::default(),
            )
            .map_err(|e| {
                xor_base::XorError::message(format!("Failed to probe audio format: {}", e))
            })?;

        let mut format = probed.format;

        // 获取默认音轨
        let track = format
            .tracks()
            .iter()
            .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
            .ok_or_else(|| xor_base::XorError::message("No valid audio track found"))?;

        let track_id = track.id;
        let codec_params = track.codec_params.clone();

        // 创建解码器
        let mut decoder = symphonia::default::get_codecs()
            .make(&codec_params, &DecoderOptions::default())
            .map_err(|e| xor_base::XorError::message(format!("Failed to create decoder: {}", e)))?;

        // 解码所有音频数据
        let mut all_samples = Vec::new();
        let sample_rate = codec_params.sample_rate.unwrap_or(44100);
        let channels = codec_params.channels.map(|c| c.count()).unwrap_or(2) as u32;

        while let Ok(packet) = format.next_packet() {
            if packet.track_id() != track_id {
                continue;
            }

            match decoder.decode(&packet) {
                Ok(decoded) => {
                    let samples = pcm::extract_samples(decoded);
                    if all_samples
                        .len()
                        .checked_add(samples.len())
                        .is_none_or(|n| n > 8_388_608)
                    {
                        return Err(xor_base::XorError::message("音频解码PCM超过32MiB"));
                    }
                    all_samples.extend(samples);
                }
                Err(_) => continue,
            }
        }

        if all_samples.is_empty() {
            return Err(xor_base::XorError::message("No audio data decoded"));
        }

        // 应用归一化
        if self.settings.normalize {
            self.normalize_samples(&mut all_samples);
        }

        // 转换声道格式
        let (final_samples, final_channels, final_format) =
            if let Some(target_format) = self.settings.target_format {
                let converted = self.convert_channels(all_samples, channels, target_format);
                let target_channels = match target_format {
                    AudioFormat::Mono => 1,
                    AudioFormat::Stereo => 2,
                    AudioFormat::Surround5_1 => 6,
                    AudioFormat::Surround7_1 => 8,
                };
                (converted, target_channels, target_format)
            } else {
                let format = match channels {
                    1 => AudioFormat::Mono,
                    2 => AudioFormat::Stereo,
                    6 => AudioFormat::Surround5_1,
                    8 => AudioFormat::Surround7_1,
                    _ => AudioFormat::Stereo,
                };
                (all_samples, channels, format)
            };

        let final_rate = self.settings.target_sample_rate.unwrap_or(sample_rate);
        let final_samples = pcm::resample(final_samples, final_channels, sample_rate, final_rate)?;
        // 时长由实际转换后的交错帧数计算，不能只修改采样率标签。
        let duration = final_samples.len() as f32 / (final_rate as f32 * final_channels as f32);

        let audio_data = AudioData {
            samples: final_samples,
            sample_rate: final_rate,
            channels: final_channels,
            format: final_format,
            duration,
        };

        // 序列化为字节数据
        let data = serde_json::to_vec(&audio_data).map_err(|e| {
            xor_base::XorError::message(format!("Failed to serialize audio data: {}", e))
        })?;

        // 音频文件通常没有依赖
        Ok((data, Vec::new()))
    }
}
