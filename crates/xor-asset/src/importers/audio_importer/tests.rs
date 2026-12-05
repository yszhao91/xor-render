//! 原音频导入器合同。
use super::*;

#[test]
fn test_audio_format() {
    assert_eq!(AudioFormat::Mono, AudioFormat::Mono);
    assert_ne!(AudioFormat::Mono, AudioFormat::Stereo);
}

#[test]
fn test_audio_import_settings_default() {
    let settings = AudioImportSettings::default();
    assert_eq!(settings.target_sample_rate, None);
    assert_eq!(settings.target_format, None);
    assert!(!settings.normalize);
    assert!(!settings.streaming);
}

#[test]
fn test_audio_importer_supported_extensions() {
    let importer = AudioImporter::new(AudioImportSettings::default());
    let extensions = importer.extensions();
    assert!(extensions.contains(&"wav"));
    assert!(extensions.contains(&"mp3"));
    assert!(extensions.contains(&"ogg"));
    assert!(extensions.contains(&"flac"));
}

#[test]
fn test_normalize_samples() {
    let importer = AudioImporter::new(AudioImportSettings::default());
    let mut samples = vec![0.5, -0.8, 0.3, -0.4];
    importer.normalize_samples(&mut samples);

    let max = samples
        .iter()
        .map(|&s| s.abs())
        .max_by(|a, b| a.partial_cmp(b).unwrap())
        .unwrap();
    assert!((max - 1.0).abs() < 0.001);
}

#[test]
fn test_normalize_empty_samples() {
    let importer = AudioImporter::new(AudioImportSettings::default());
    let mut samples: Vec<f32> = vec![];
    importer.normalize_samples(&mut samples);
    assert!(samples.is_empty());
}

#[test]
fn test_convert_mono_to_stereo() {
    let importer = AudioImporter::new(AudioImportSettings::default());
    let samples = vec![0.5, 0.3, 0.7];
    let converted = importer.convert_channels(samples, 1, AudioFormat::Stereo);

    assert_eq!(converted.len(), 6);
    assert_eq!(converted[0], 0.5);
    assert_eq!(converted[1], 0.5);
    assert_eq!(converted[2], 0.3);
    assert_eq!(converted[3], 0.3);
}

#[test]
fn test_convert_stereo_to_mono() {
    let importer = AudioImporter::new(AudioImportSettings::default());
    let samples = vec![0.5, 0.3, 0.7, 0.1];
    let converted = importer.convert_channels(samples, 2, AudioFormat::Mono);

    assert_eq!(converted.len(), 2);
    assert!((converted[0] - 0.4).abs() < 0.001);
    assert!((converted[1] - 0.4).abs() < 0.001);
}

#[test]
fn test_convert_same_channels() {
    let importer = AudioImporter::new(AudioImportSettings::default());
    let samples = vec![0.5, 0.3, 0.7, 0.1];
    let converted = importer.convert_channels(samples.clone(), 2, AudioFormat::Stereo);

    assert_eq!(converted, samples);
}

#[test]
fn test_audio_data_serialization() {
    let audio_data = AudioData {
        samples: vec![0.1, 0.2, 0.3],
        sample_rate: 44100,
        channels: 2,
        format: AudioFormat::Stereo,
        duration: 1.5,
    };

    let json = serde_json::to_string(&audio_data).unwrap();
    let deserialized: AudioData = serde_json::from_str(&json).unwrap();

    assert_eq!(deserialized.sample_rate, 44100);
    assert_eq!(deserialized.channels, 2);
    assert_eq!(deserialized.format, AudioFormat::Stereo);
}
