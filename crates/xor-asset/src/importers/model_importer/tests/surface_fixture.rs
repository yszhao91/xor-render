//! 同一真实BIN/PNG在十二槽基础上追加三槽，不改旧fixture和Cook权威。
use super::*;
use serde_json::json;
pub(super) fn source() -> static_fixture::Fixture {
    let mut f = glass_fixture::source();
    f.json["extensionsUsed"].as_array_mut().unwrap().extend([
        json!("KHR_materials_anisotropy"),
        json!("KHR_materials_sheen"),
    ]);
    f.json["extensionsRequired"] = f.json["extensionsUsed"].clone();
    f.json["materials"][1]["extensions"]["KHR_materials_anisotropy"] = json!({
        "anisotropyStrength":0.8,"anisotropyRotation":-7.0,
        "anisotropyTexture":{"index":0,"texCoord":0,"extensions":{"KHR_texture_transform":{"offset":[0.25,-0.0],"rotation":0.5,"scale":[-2.0,0.0]}}}});
    f.json["materials"][1]["extensions"]["KHR_materials_sheen"] = json!({
        "sheenColorFactor":[0.1,0.2,1.0],"sheenRoughnessFactor":0.25,
        "sheenColorTexture":{"index":0,"texCoord":1},
        "sheenRoughnessTexture":{"index":0,"texCoord":0}});
    f
}
