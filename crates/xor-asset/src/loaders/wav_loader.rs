use crate::loader::ResourceLoader;
use std::path::Path;
use xor_base::XorResult;

/// WAV音频文件加载器
pub struct WavLoader;

impl ResourceLoader for WavLoader {
    fn load_sync(&self, path: &Path) -> XorResult<Vec<u8>> {
        std::fs::read(path)
            .map_err(|e| xor_base::XorError::message(format!("Failed to read WAV file: {}", e)))
    }

    fn extensions(&self) -> &[&str] {
        &["wav"]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    fn create_test_wav() -> NamedTempFile {
        let mut file = NamedTempFile::new().unwrap();

        // WAV文件头（44字节）
        let header = [
            // RIFF chunk
            b'R', b'I', b'F', b'F', 36, 0, 0, 0, // ChunkSize (36 + data size)
            b'W', b'A', b'V', b'E', // fmt chunk
            b'f', b'm', b't', b' ', 16, 0, 0, 0, // Subchunk1Size (16 for PCM)
            1, 0, // AudioFormat (1 = PCM)
            1, 0, // NumChannels (1 = mono)
            0x44, 0xAC, 0, 0, // SampleRate (44100)
            0x88, 0x58, 0x01, 0, // ByteRate (44100 * 1 * 2)
            2, 0, // BlockAlign (1 * 2)
            16, 0, // BitsPerSample (16)
            // data chunk
            b'd', b'a', b't', b'a', 16, 0, 0, 0, // Subchunk2Size (16 bytes of data)
        ];

        file.write_all(&header).unwrap();

        // 写入一些测试样本数据
        let samples: Vec<i16> = vec![0, 1000, 2000, 1000, 0, -1000, -2000, -1000];
        for sample in samples {
            file.write_all(&sample.to_le_bytes()).unwrap();
        }

        file
    }

    #[test]
    fn test_wav_loader_valid() {
        let file = create_test_wav();

        let loader = WavLoader;
        let data = loader.load_sync(file.path()).unwrap();

        // 验证WAV文件头
        assert_eq!(&data[0..4], b"RIFF");
        assert_eq!(&data[8..12], b"WAVE");
        assert!(data.len() >= 44);
    }

    #[test]
    fn test_wav_loader_invalid() {
        let mut file = NamedTempFile::new().unwrap();
        writeln!(file, "not a wav file").unwrap();

        let loader = WavLoader;
        let data = loader.load_sync(file.path()).unwrap();

        // 验证不是有效的WAV文件
        assert_ne!(&data[0..4], b"RIFF");
    }

    #[test]
    fn test_wav_loader_extensions() {
        let loader = WavLoader;
        assert_eq!(loader.extensions(), &["wav"]);
    }
}
