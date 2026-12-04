//! 实际glTF读取夹具，外部二进制和纹理均为本测试临时资产。
use super::super::*;
use serde_json::{json, Value};

pub(super) struct Source {
    pub positions: Vec<[f32; 3]>,
    pub normals: Option<Vec<[f32; 3]>>,
    pub tangents: Option<Vec<[f32; 4]>>,
    pub uvs: Option<Vec<[f32; 2]>>,
    pub indices: Vec<u32>,
    pub mode: u32,
    pub normal_texture: Option<u32>,
}

impl Source {
    pub fn triangle() -> Self {
        Self {
            positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 1.0]],
            normals: None,
            tangents: None,
            uvs: None,
            indices: vec![0, 1, 2],
            mode: 4,
            normal_texture: None,
        }
    }

    pub fn import(&self, settings: &ModelImportSettings) -> XorResult<ModelData> {
        self.import_format(settings, false)
    }

    pub fn import_glb(&self, settings: &ModelImportSettings) -> XorResult<ModelData> {
        self.import_format(settings, true)
    }

    fn import_format(&self, settings: &ModelImportSettings, glb: bool) -> XorResult<ModelData> {
        let directory = tempfile::tempdir().unwrap();
        let mut bytes = Vec::new();
        let mut views = Vec::new();
        let mut accessors = Vec::new();
        let mut attributes = serde_json::Map::new();
        let mut add = |name: &str, components: usize, data: Vec<f32>| {
            let offset = bytes.len();
            bytes.extend(data.iter().flat_map(|v| v.to_le_bytes()));
            views.push(json!({"buffer":0,"byteOffset":offset,"byteLength":bytes.len()-offset}));
            let mut accessor = json!({"bufferView":views.len()-1,"componentType":5126,
                "count":data.len()/components,"type":format!("VEC{components}")});
            if name == "POSITION" {
                let minimum: [f32; 3] = core::array::from_fn(|axis| {
                    self.positions
                        .iter()
                        .map(|p| p[axis])
                        .fold(f32::INFINITY, f32::min)
                });
                let maximum: [f32; 3] = core::array::from_fn(|axis| {
                    self.positions
                        .iter()
                        .map(|p| p[axis])
                        .fold(f32::NEG_INFINITY, f32::max)
                });
                accessor["min"] = json!(minimum);
                accessor["max"] = json!(maximum);
            }
            attributes.insert(name.into(), json!(accessors.len()));
            accessors.push(accessor);
        };
        add(
            "POSITION",
            3,
            self.positions.iter().flatten().copied().collect(),
        );
        if let Some(normals) = &self.normals {
            add("NORMAL", 3, normals.iter().flatten().copied().collect());
        }
        if let Some(tangents) = &self.tangents {
            add("TANGENT", 4, tangents.iter().flatten().copied().collect());
        }
        if let Some(uvs) = &self.uvs {
            add("TEXCOORD_0", 2, uvs.iter().flatten().copied().collect());
        }
        let offset = bytes.len();
        bytes.extend(self.indices.iter().flat_map(|v| v.to_le_bytes()));
        views.push(json!({"buffer":0,"byteOffset":offset,"byteLength":bytes.len()-offset}));
        let index_accessor = accessors.len();
        accessors.push(json!({"bufferView":views.len()-1,
            "componentType":5125,"count":self.indices.len(),"type":"SCALAR"}));
        let mut primitive = json!({"attributes":Value::Object(attributes),"indices":index_accessor,"mode":self.mode});
        let mut document = json!({"asset":{"version":"2.0"},"buffers":[{"uri":"mesh.bin","byteLength":bytes.len()}],
            "bufferViews":views,"accessors":accessors,"meshes":[{"primitives":[]}]});
        if let Some(texcoord) = self.normal_texture {
            image::RgbaImage::from_pixel(1, 1, image::Rgba([128, 128, 255, 255]))
                .save(directory.path().join("normal.png"))
                .unwrap();
            document["images"] = json!([{"uri":"normal.png"}]);
            document["textures"] = json!([{"source":0}]);
            document["materials"] = json!([{"normalTexture":{"index":0,"texCoord":texcoord}}]);
            primitive["material"] = json!(0);
        }
        document["meshes"][0]["primitives"] = json!([primitive]);
        let path = directory
            .path()
            .join(if glb { "model.glb" } else { "model.gltf" });
        if glb {
            document["buffers"][0]
                .as_object_mut()
                .unwrap()
                .remove("uri");
            let mut json = serde_json::to_vec(&document).unwrap();
            while !json.len().is_multiple_of(4) {
                json.push(b' ');
            }
            while !bytes.len().is_multiple_of(4) {
                bytes.push(0);
            }
            let length = 12 + 8 + json.len() + 8 + bytes.len();
            let mut binary = Vec::with_capacity(length);
            for word in [
                0x46546c67u32,
                2,
                length as u32,
                json.len() as u32,
                0x4e4f534a,
            ] {
                binary.extend(word.to_le_bytes());
            }
            binary.extend(json);
            for word in [bytes.len() as u32, 0x004e4942] {
                binary.extend(word.to_le_bytes());
            }
            binary.extend(bytes);
            std::fs::write(&path, binary).unwrap();
        } else {
            std::fs::write(directory.path().join("mesh.bin"), bytes).unwrap();
            std::fs::write(&path, serde_json::to_vec(&document).unwrap()).unwrap();
        }
        ModelImporter::new().load_model(&path, settings)
    }
}
