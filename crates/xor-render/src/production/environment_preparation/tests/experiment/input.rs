use crate::production::RenderEnvironmentAsset;
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use web_time::Instant;
use xor_asset::{EnvironmentImportContext, EnvironmentImportSettings, EnvironmentImporter};

pub(super) struct Source {
    pub path: PathBuf,
    pub expected: RenderEnvironmentAsset,
    maximum: bool,
    sha: &'static str,
    bytes: u64,
    qualification_us: f64,
}
impl Source {
    pub(super) fn bytes(&self) -> u64 {
        self.bytes
    }
    pub(super) fn case(&self) -> &'static str {
        if self.maximum {
            "4096x2048"
        } else {
            "1024x512"
        }
    }
    pub(super) fn verify_file(&self) -> bool {
        let Ok(bytes) = std::fs::read(&self.path) else {
            return false;
        };
        bytes.len() as u64 == self.bytes && hex(&Sha256::digest(bytes)) == self.sha
    }
    pub(super) fn identity(&self) -> serde_json::Value {
        serde_json::json!({"case":self.case(),"path":self.path,"sha256":self.sha,"bytes":self.bytes,
            "qualification_us":self.qualification_us,"float_content_id":hex(&self.expected.content_id()),
            "half_sha256":hex(&Sha256::digest(self.expected.rgba16f_le())),
            "width":self.expected.width(),"height":self.expected.height(),
            "quantization":self.expected.quantization(),"reference_unmanaged":true})
    }
}
pub(super) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|v| format!("{v:02x}")).collect()
}
pub(super) fn prepare(maximum: bool) -> Result<Source, String> {
    let (name, sha, bytes, width, height) = if maximum {
        (
            "direction-gray-max-4096x2048.hdr",
            "620f4e8e52affc53363aa742f1e807e3cfa4c220dd353b2102b852dc901bb4d6",
            1107476,
            4096,
            2048,
        )
    } else {
        (
            "direction-gray-default-1024x512.hdr",
            "aab96d69441c40e210de47f523f71834129de8cac2211e485162224b33bf6cae",
            226472,
            1024,
            512,
        )
    };
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../process/evidence/renderer/R1-HDR-IBL-2026-10-02-INPUTS-R1")
        .join(name);
    let started = Instant::now();
    let payload = EnvironmentImporter::load_payload(
        &path,
        &EnvironmentImportSettings::default(),
        &EnvironmentImportContext::default(),
    )
    .map_err(|e| e.to_string())?;
    let expected = RenderEnvironmentAsset::from_payload("async-bench", "lighting", 0, payload)
        .map_err(|e| e.to_string())?;
    let source = Source {
        path,
        expected,
        maximum,
        sha,
        bytes,
        qualification_us: super::model::micros(started),
    };
    if (source.expected.width(), source.expected.height()) != (width, height)
        || source.expected.metadata().exposure_values() != [0.5, 6.0]
        || source.expected.metadata().exposure_product() != 3.0
        || !source.verify_file()
    {
        return Err(format!("{}固定真实输入资格失败", source.case()));
    }
    Ok(source)
}
pub(super) fn equivalent(
    actual: &RenderEnvironmentAsset,
    expected: &RenderEnvironmentAsset,
) -> bool {
    actual.asset_key() == expected.asset_key()
        && actual.content_id() == expected.content_id()
        && actual.width() == expected.width()
        && actual.height() == expected.height()
        && actual.rgba16f_le() == expected.rgba16f_le()
        && actual.quantization() == expected.quantization()
        && actual.metadata() == expected.metadata()
        && actual.rgba32f().len() == expected.rgba32f().len()
        && actual
            .rgba32f()
            .iter()
            .zip(expected.rgba32f())
            .all(|(a, b)| a.iter().zip(b).all(|(x, y)| x.to_bits() == y.to_bits()))
}
