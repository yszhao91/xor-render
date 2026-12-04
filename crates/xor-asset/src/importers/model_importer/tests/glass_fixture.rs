//! 原真实外部BIN/PNG仅追加规范玻璃；不裁剪IOR/Specular/Clearcoat旧输入。
use super::*;
use serde_json::json;
pub(super) fn source() -> static_fixture::Fixture {
    let mut f = specular_fixture::source();
    f.json["extensionsUsed"].as_array_mut().unwrap().extend([
        json!("KHR_materials_transmission"),
        json!("KHR_materials_volume"),
    ]);
    f.json["extensionsRequired"] = f.json["extensionsUsed"].clone();
    f.json["materials"][1]["extensions"]["KHR_materials_transmission"] = json!({"transmissionFactor":0.8,"transmissionTexture":{"index":0,"texCoord":1,"extensions":{"KHR_texture_transform":{"scale":[-2.0,0.0],"rotation":0.5}}}});
    f.json["materials"][1]["extensions"]["KHR_materials_volume"] = json!({"thicknessFactor":0.25,"thicknessTexture":{"index":0,"texCoord":1},"attenuationDistance":2.0,"attenuationColor":[0.5,0.75,1.0]});
    f
}
pub(super) fn scene() -> static_fixture::Fixture {
    let mut f = source();
    f.json["scene"] = json!(0);
    f.json["scenes"] = json!([{"nodes":[0]}]);
    f.json["nodes"] = json!([{"scale":[2,3,4],"children":[1,2]},
        {"mesh":0,"scale":[-2,3,1],"rotation":[0,0,0.38268343,0.9238795]},
        {"mesh":0,"translation":[10,0,0]}]);
    f
}
