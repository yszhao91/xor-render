//! 在真实外部BIN/PNG夹具上补第二UV，复用已有source proof/Cook入口。
use super::static_fixture::Fixture;
use serde_json::json;
pub(super) fn dual_uv() -> Fixture {
    // 双UV/扩展的历史wire夹具明确采用Opaque，原默认MASK及覆盖合同另外保留。
    let mut f = Fixture::opaque();
    f.mesh_library();
    let offset = f.bin.len();
    f.bin.extend(
        [[0.0f32, 0.0], [0.0, 1.0], [1.0, 0.0]]
            .into_iter()
            .flatten()
            .flat_map(f32::to_le_bytes),
    );
    f.json["buffers"][0]["byteLength"] = json!(f.bin.len());
    f.json["bufferViews"]
        .as_array_mut()
        .unwrap()
        .push(json!({"buffer":0,"byteOffset":offset,"byteLength":24}));
    f.json["accessors"]
        .as_array_mut()
        .unwrap()
        .push(json!({"bufferView":5,"componentType":5126,"count":3,"type":"VEC2"}));
    for primitive in f.json["meshes"][0]["primitives"].as_array_mut().unwrap() {
        primitive["attributes"]["TEXCOORD_1"] = json!(5);
    }
    f.json["meshes"][0]["primitives"][0]["attributes"]
        .as_object_mut()
        .unwrap()
        .remove("TANGENT");
    f.json["materials"][1]["normalTexture"]["extensions"] = json!({"KHR_texture_transform":{"texCoord":1,"offset":[0.125,0.25],"rotation":0.5,"scale":[-2.0,3.0]}});
    f.json["materials"][1]["pbrMetallicRoughness"]["baseColorTexture"]["texCoord"] = json!(1);
    f.json["materials"][1]["pbrMetallicRoughness"]["baseColorTexture"]["extensions"] =
        json!({"KHR_texture_transform":{"texCoord":0,"offset":[-0.0,0.5]}});
    f.json["extensionsUsed"] = json!(["KHR_texture_transform"]);
    f.json["extensionsRequired"] = json!(["KHR_texture_transform"]);
    f
}
