//! 共用真外部BIN/PNG夹具，不新增来源解析器或第二Cook权威。
use super::*;
use serde_json::json;

pub(super) fn source() -> static_fixture::Fixture {
    let mut f = uv_fixture::dual_uv();
    f.json["extensionsUsed"] = json!([
        "KHR_texture_transform",
        "KHR_materials_ior",
        "KHR_materials_specular",
        "KHR_materials_clearcoat"
    ]);
    f.json["extensionsRequired"] = f.json["extensionsUsed"].clone();
    f.json["samplers"] = json!([{"magFilter":9728,"minFilter":9986,"wrapS":33071,"wrapT":33648}]);
    f.json["textures"][0]["sampler"] = json!(0);
    f.json["materials"][1]["extensions"] = json!({
        "KHR_materials_ior":{"ior":0.0},
        "KHR_materials_specular":{
            "specularFactor":0.25,"specularColorFactor":[2.0,0.0,3.0],
            "specularTexture":{"index":0,"texCoord":1},
            "specularColorTexture":{"index":0,"extensions":{"KHR_texture_transform":{"offset":[0.25,-0.0],"rotation":0.5,"scale":[-2.0,0.0],"texCoord":1}}}
        },
        "KHR_materials_clearcoat":{
            "clearcoatFactor":0.7,"clearcoatRoughnessFactor":0.3,
            "clearcoatTexture":{"index":0},"clearcoatRoughnessTexture":{"index":0},
            "clearcoatNormalTexture":{"index":0,"texCoord":1,"scale":-2.0}
        }
    });
    f
}

/// 保留真实banks，仅重写有界metadata并重算wire摘要，以触发语义而非损坏摘要拒绝。
pub(super) fn rewrite(bytes: &[u8], edit: impl FnOnce(&mut serde_json::Value)) -> Vec<u8> {
    use sha2::{Digest, Sha256};
    let len = u64::from_le_bytes(bytes[10..18].try_into().unwrap()) as usize;
    let mut value: serde_json::Value = serde_json::from_slice(&bytes[58..58 + len]).unwrap();
    edit(&mut value);
    let json = serde_json::to_vec(&value).unwrap();
    let mut output = bytes[..58].to_vec();
    output[10..18].copy_from_slice(&(json.len() as u64).to_le_bytes());
    output.extend_from_slice(&json);
    output.extend_from_slice(&bytes[58 + len..]);
    let digest = Sha256::digest(&output[58..]);
    output[26..58].copy_from_slice(&digest);
    output
}
