//! Symphonia平面声道转换为正式交错PCM，并执行实际采样率转换。
use symphonia::core::audio::{AudioBufferRef, SampleBuffer};
use xor_base::XorResult;
pub(super) fn extract_samples(buffer: AudioBufferRef<'_>) -> Vec<f32> {
    let mut samples = SampleBuffer::<f32>::new(buffer.capacity() as u64, *buffer.spec());
    samples.copy_interleaved_ref(buffer);
    samples.samples().to_vec()
}
pub(super) fn resample(
    samples: Vec<f32>,
    channels: u32,
    from: u32,
    to: u32,
) -> XorResult<Vec<f32>> {
    if from == 0 || !(8000..=192000).contains(&to) || channels == 0 {
        return Err(xor_base::XorError::message("音频采样率或声道数无效"));
    }
    if from == to {
        return Ok(samples);
    }
    let channels = channels as usize;
    let frames = samples.len() / channels;
    let output_frames = (frames as u64 * u64::from(to) / u64::from(from)) as usize;
    let output_samples = output_frames
        .checked_mul(channels)
        .filter(|n| *n <= 8_388_608)
        .ok_or_else(|| xor_base::XorError::message("实际重采样PCM超过32MiB"))?;
    if frames == 0 {
        return Ok(Vec::new());
    }
    let mut output = Vec::with_capacity(output_samples);
    for frame in 0..output_frames {
        let position = frame as f64 * f64::from(from) / f64::from(to);
        let first = (position.floor() as usize).min(frames.saturating_sub(1));
        let second = (first + 1).min(frames.saturating_sub(1));
        let weight = position.fract() as f32;
        for channel in 0..channels {
            let a = samples[first * channels + channel];
            let b = samples[second * channels + channel];
            output.push(a + (b - a) * weight);
        }
    }
    Ok(output)
}
#[cfg(test)]
mod tests {
    use super::*;
    use symphonia::core::audio::{AudioBuffer, Channels, Signal, SignalSpec};
    #[test]
    fn cooked_audio_pcm_interleaves_real_decoder_planes_and_resamples_duration() {
        let spec = SignalSpec::new(8000, Channels::FRONT_LEFT | Channels::FRONT_RIGHT);
        let mut buffer = AudioBuffer::<f32>::new(2, spec);
        buffer.render_silence(Some(2));
        buffer.chan_mut(0).copy_from_slice(&[0.2, 0.4]);
        buffer.chan_mut(1).copy_from_slice(&[-0.2, -0.4]);
        let samples = extract_samples(AudioBufferRef::F32(std::borrow::Cow::Borrowed(&buffer)));
        assert_eq!(samples, [0.2, -0.2, 0.4, -0.4]);
        let converted = resample(samples, 2, 8000, 16000).unwrap();
        assert_eq!(converted.len(), 8);
        assert!((converted[2] - 0.3).abs() < 0.0001);
        assert!((converted[3] + 0.3).abs() < 0.0001);
        assert_eq!(converted.len() as f64 / (2. * 16000.), 2. / 8000.);
    }
}
