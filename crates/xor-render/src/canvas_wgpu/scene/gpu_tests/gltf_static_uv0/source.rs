//! 明确作者GLB字节：parent×child、反射非均匀节点、默认槽和五槽UV0。
use super::*;
use serde_json::{json, Value};

fn append(bin: &mut Vec<u8>, views: &mut Vec<Value>, bytes: &[u8]) -> usize {
    while !bin.len().is_multiple_of(4) {
        bin.push(0);
    }
    let index = views.len();
    let offset = bin.len();
    bin.extend_from_slice(bytes);
    views.push(json!({"buffer":0,"byteOffset":offset,"byteLength":bytes.len()}));
    index
}
fn floats(
    bin: &mut Vec<u8>,
    views: &mut Vec<Value>,
    accessors: &mut Vec<Value>,
    rows: Vec<f32>,
    kind: &str,
    min: Option<Value>,
    max: Option<Value>,
) -> usize {
    let bytes = rows
        .into_iter()
        .flat_map(f32::to_le_bytes)
        .collect::<Vec<_>>();
    let view = append(bin, views, &bytes);
    let index = accessors.len();
    let mut accessor = json!({"bufferView":view,"componentType":5126,"count":3,"type":kind});
    if let Some(value) = min {
        accessor["min"] = value;
    }
    if let Some(value) = max {
        accessor["max"] = value;
    }
    accessors.push(accessor);
    index
}
pub(super) fn glb() -> Vec<u8> {
    let mut bin = Vec::new();
    let mut views = Vec::new();
    let mut accessors = Vec::new();
    let mut primitives = Vec::new();
    for slot in 0..3 {
        let y = (slot as f32 - 1.0) * 0.375;
        let positions = golden::POSITIONS
            .into_iter()
            .flat_map(|p| [p[0], p[1] + y, p[2]])
            .collect();
        let position = floats(
            &mut bin,
            &mut views,
            &mut accessors,
            positions,
            "VEC3",
            Some(json!([-0.25, -0.125 + y, 0.0])),
            Some(json!([0.25, 0.125 + y, 0.0])),
        );
        let normal = floats(
            &mut bin,
            &mut views,
            &mut accessors,
            [0.0, 0.0, 1.0].repeat(3),
            "VEC3",
            None,
            None,
        );
        let tangent = floats(
            &mut bin,
            &mut views,
            &mut accessors,
            [1.0, 0.0, 0.0, 1.0].repeat(3),
            "VEC4",
            None,
            None,
        );
        let uv = floats(
            &mut bin,
            &mut views,
            &mut accessors,
            golden::UV.into_iter().flatten().collect(),
            "VEC2",
            None,
            None,
        );
        let view = append(&mut bin, &mut views, &[0, 0, 1, 0, 2, 0]);
        let index = accessors.len();
        accessors.push(json!({"bufferView":view,"componentType":5123,"count":3,"type":"SCALAR"}));
        let mut primitive = json!({"attributes":{"POSITION":position,"NORMAL":normal,"TANGENT":tangent,"TEXCOORD_0":uv},"indices":index,"mode":4});
        if slot < 2 {
            primitive["material"] = json!(slot);
        }
        primitives.push(primitive);
    }
    let images = (0..3)
        .map(|i| {
            let view = append(&mut bin, &mut views, golden::source_png(i));
            json!({"bufferView":view,"mimeType":"image/png"})
        })
        .collect::<Vec<_>>();
    let materials = (0..2)
        .map(|slot| {
            json!({"name":format!("material-{slot}"),"pbrMetallicRoughness":{
        "baseColorFactor":[0.8,0.6,0.4,1.0],"baseColorTexture":{"index":0},"metallicFactor":0.2,
        "roughnessFactor":if slot==0 {0.0}else{0.5},"metallicRoughnessTexture":{"index":1}},
        "normalTexture":{"index":2,"scale":if slot==0 {-2.0}else{0.0}},
        "occlusionTexture":{"index":1,"strength":if slot==0 {0.35}else{0.8}},
        "emissiveTexture":{"index":0},"emissiveFactor":[0.05,0.1,0.15],"doubleSided":true,
        "alphaMode":"MASK","alphaCutoff":0.45})
        })
        .collect::<Vec<_>>();
    let document = json!({"asset":{"version":"2.0"},"scene":0,"scenes":[{"nodes":[0]}],
        "nodes":[{"translation":[0.125,0.0,0.0],"children":[1,2]},
            {"mesh":0,"translation":[-0.75,0.0,0.0]},
            {"mesh":0,"translation":[0.5,0.0,0.0],"scale":[-1.0,2.0,1.0]}],
        "meshes":[{"primitives":primitives}],"materials":materials,
        "images":images,"textures":[{"source":0,"sampler":0},{"source":1,"sampler":0},{"source":2,"sampler":0}],
        "samplers":[{"magFilter":9729,"minFilter":9987,"wrapS":10497,"wrapT":10497}],
        "buffers":[{"byteLength":bin.len()}],"bufferViews":views,"accessors":accessors});
    let mut json = serde_json::to_vec(&document).unwrap();
    while !json.len().is_multiple_of(4) {
        json.push(b' ');
    }
    while !bin.len().is_multiple_of(4) {
        bin.push(0);
    }
    let length = 12 + 8 + json.len() + 8 + bin.len();
    let mut result = Vec::with_capacity(length);
    for word in [
        0x46546c67u32,
        2,
        length as u32,
        json.len() as u32,
        0x4e4f534a,
    ] {
        result.extend_from_slice(&word.to_le_bytes());
    }
    result.extend(json);
    result.extend_from_slice(&(bin.len() as u32).to_le_bytes());
    result.extend_from_slice(&0x004e4942u32.to_le_bytes());
    result.extend(bin);
    result
}
