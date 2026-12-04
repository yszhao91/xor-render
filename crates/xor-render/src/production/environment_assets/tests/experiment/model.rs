//! 轻量观测行不持输入或输出Arc；所有失败、原始顺序及统计位码均留存。
use super::*;
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(super) struct QuantizationBits {
    rgb_samples: u64,
    nonzero_samples: u64,
    underflow_samples: u64,
    maximum_absolute_f32_bits: u32,
    maximum_relative_f32_bits: u32,
    rms_f64_bits: u64,
}
impl From<&EnvironmentQuantization> for QuantizationBits {
    fn from(value: &EnvironmentQuantization) -> Self {
        Self {
            rgb_samples: value.rgb_sample_count,
            nonzero_samples: value.nonzero_rgb_samples,
            underflow_samples: value.underflow_rgb_samples,
            maximum_absolute_f32_bits: value.max_absolute_error.to_bits(),
            maximum_relative_f32_bits: value.max_relative_error.to_bits(),
            rms_f64_bits: value.rms_absolute_error.to_bits(),
        }
    }
}
#[derive(Debug, Clone, Serialize)]
pub(super) struct Qualification {
    pub width: u32,
    pub height: u32,
    pub content_id: String,
    pub half_sha256: String,
    pub half_bytes: usize,
    pub statistics_bits: QuantizationBits,
    pub metadata: String,
}
impl Qualification {
    pub fn new(asset: &RenderEnvironmentAsset) -> Self {
        Self {
            width: asset.width(),
            height: asset.height(),
            content_id: hex(&asset.content_id()),
            half_sha256: digest(asset.rgba16f_le()),
            half_bytes: asset.rgba16f_le().len(),
            statistics_bits: asset.quantization().into(),
            metadata: format!("{:?}", asset.metadata()),
        }
    }
    pub fn asset(&self, value: &RenderEnvironmentAsset) -> Result<(), String> {
        self.pack(value.rgba16f_le(), value.quantization())?;
        if (value.width(), value.height()) != (self.width, self.height)
            || hex(&value.content_id()) != self.content_id
            || value.namespace() != "e38-experiment"
            || value.key() != "environment"
            || value.revision() != 38
            || format!("{:?}", value.metadata()) != self.metadata
        {
            return Err("尺寸/身份/修订/元数据与冻结参考不同".into());
        }
        Ok(())
    }
    pub fn pack(&self, bytes: &[u8], stats: &EnvironmentQuantization) -> Result<(), String> {
        if bytes.len() != self.half_bytes
            || digest(bytes) != self.half_sha256
            || QuantizationBits::from(stats) != self.statistics_bits
        {
            return Err("完整half SHA/长度或原序统计位码不同".into());
        }
        Ok(())
    }
}
#[derive(Clone, Serialize)]
pub(super) struct InputReport {
    pub case: String,
    pub source: String,
    pub qualification: Qualification,
    pub input_generation_cpu_us: Option<f64>,
    pub first_payload_validation_cpu_us: Option<f64>,
    pub setup_import_io_header_decode_validation_cpu_us: Option<f64>,
    pub file_sha256: Option<String>,
    pub file_bytes: Option<u64>,
    pub admitted_peak_bytes: u64,
}
pub(super) struct Input {
    pub payload: EnvironmentPayload,
    pub report: InputReport,
}
#[derive(Default, Serialize)]
pub(super) struct Observation {
    pub wall_cpu_us: Option<f64>,
    pub profiled: Option<CpuPreparationTimings>,
    pub import_io_header_decode_validation_cpu_us: Option<f64>,
    pub asset_public_or_reference_cpu_us: Option<f64>,
    pub second_file_digest_io_cpu_us: Option<f64>,
    pub failure: Option<String>,
}
#[derive(Serialize)]
pub(super) struct Row {
    pub sequence: usize,
    pub suite: String,
    pub case: String,
    pub input_id: String,
    pub variant: String,
    pub warmup: bool,
    pub block: usize,
    pub slot: usize,
    pub adjacent_pair: Option<usize>,
    pub observation: Observation,
}
#[derive(Default)]
pub(super) struct Run {
    pub samples: Vec<Row>,
    pub warmup: Vec<Row>,
    pub inputs: Vec<InputReport>,
    pub setup_errors: Vec<String>,
}
impl Run {
    pub fn push(&mut self, mut row: Row) {
        row.sequence = self.samples.len() + self.warmup.len();
        if row.warmup {
            self.warmup.push(row);
        } else {
            self.samples.push(row);
        }
    }
}
pub(super) fn digest(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}
pub(super) fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut result = String::with_capacity(2 * bytes.len());
    for byte in bytes {
        write!(&mut result, "{byte:02x}").expect("String写入不会失败");
    }
    result
}
pub(super) fn micros(started: Instant) -> f64 {
    started.elapsed().as_secs_f64() * 1e6
}
