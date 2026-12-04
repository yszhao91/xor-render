//! 真实源文件夹具：同源三角色、原索引、默认材质和选中节点。
use super::super::*;
use serde_json::{json, Value};
use std::io::Cursor;
pub(in crate::importers::model_importer) struct Fixture {
    pub root: tempfile::TempDir,
    pub path: std::path::PathBuf,
    pub json: Value,
    pub bin: Vec<u8>,
    pub png: Vec<u8>,
}
impl Fixture {
    /// 明确历史wire夹具：用于与MASK覆盖无关的v2..11格式验证，默认new仍测真实MASK。
    pub fn opaque() -> Self {
        let mut fixture = Self::new();
        fixture.json["materials"][1]["alphaMode"] = json!("OPAQUE");
        fixture
    }
    pub fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir(root.path().join("Models")).unwrap();
        std::fs::create_dir(root.path().join("Textures")).unwrap();
        let path = root.path().join("Models/static.gltf");
        let mut bin = Vec::new();
        let positions = [[0.0f32, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
        bin.extend(positions.into_iter().flatten().flat_map(f32::to_le_bytes));
        for _ in 0..3 {
            bin.extend([0.0f32, 0.0, 1.0].into_iter().flat_map(f32::to_le_bytes));
        }
        for _ in 0..3 {
            bin.extend(
                [1.0f32, 0.0, 0.0, 1.0]
                    .into_iter()
                    .flat_map(f32::to_le_bytes),
            );
        }
        bin.extend(
            [0u16, 0, 65535, 0, 0, 65535]
                .into_iter()
                .flat_map(u16::to_le_bytes),
        );
        bin.extend([0u32, 1, 2].into_iter().flat_map(u32::to_le_bytes));
        let views = json!([{"buffer":0,"byteOffset":0,"byteLength":36},{"buffer":0,"byteOffset":36,"byteLength":36},{"buffer":0,"byteOffset":72,"byteLength":48},{"buffer":0,"byteOffset":120,"byteLength":12},{"buffer":0,"byteOffset":132,"byteLength":12}]);
        let accessors = json!([{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]}, {"bufferView":1,"componentType":5126,"count":3,"type":"VEC3"}, {"bufferView":2,"componentType":5126,"count":3,"type":"VEC4"}, {"bufferView":3,"componentType":5123,"normalized":true,"count":3,"type":"VEC2"}, {"bufferView":4,"componentType":5125,"count":3,"type":"SCALAR"}]);
        let primitive = json!({"attributes":{"POSITION":0,"NORMAL":1,"TANGENT":2,"TEXCOORD_0":3},"indices":4,"material":1});
        let mut default = primitive.clone();
        default.as_object_mut().unwrap().remove("material");
        let json = json!({"asset":{"version":"2.0"},"scene":0,"scenes":[{"nodes":[0]}],"nodes":[{"translation":[2,3,0],"children":[1]},{"mesh":0,"scale":[-2,3,1]}],"buffers":[{"uri":"mesh.bin","byteLength":bin.len()}],"bufferViews":views,"accessors":accessors,"meshes":[{"primitives":[primitive,default]}],"images":[{"uri":"../Textures/shared.png"}],"textures":[{"source":0}],"materials":[{"extensions":{"UNUSED_extension":{}}},{"alphaMode":"MASK","alphaCutoff":1.25,"pbrMetallicRoughness":{"baseColorTexture":{"index":0},"metallicRoughnessTexture":{"index":0},"roughnessFactor":0},"normalTexture":{"index":0,"scale":-2},"occlusionTexture":{"index":0,"strength":0.25},"emissiveTexture":{"index":0}}]});
        let rgba = image::RgbaImage::from_fn(2, 1, |x, _| {
            if x == 0 {
                image::Rgba([255, 0, 128, 255])
            } else {
                image::Rgba([0, 255, 255, 255])
            }
        });
        let mut png = Cursor::new(Vec::new());
        rgba.write_to(&mut png, image::ImageFormat::Png).unwrap();
        Self {
            root,
            path,
            json,
            bin,
            png: png.into_inner(),
        }
    }
    pub fn write(&self) {
        std::fs::write(self.root.path().join("Models/mesh.bin"), &self.bin).unwrap();
        std::fs::write(self.root.path().join("Textures/shared.png"), &self.png).unwrap();
        std::fs::write(&self.path, serde_json::to_vec(&self.json).unwrap()).unwrap();
    }
    pub fn import(
        &self,
        settings: ModelImportSettings,
    ) -> XorResult<crate::import_pipeline::ImportedSourceOutput> {
        self.write();
        let importer = ModelImporter::new().with_settings(settings);
        let options = importer
            .normalize_options(&ImportOptions::default())?
            .into_owned();
        importer.import_with_source_proof(&self.path, &options, Some(self.root.path()))
    }
    pub fn mesh_library(&mut self) {
        for key in ["scene", "scenes", "nodes"] {
            self.json.as_object_mut().unwrap().remove(key);
        }
    }
    pub fn glb(&mut self) {
        while !self.bin.len().is_multiple_of(4) {
            self.bin.push(0);
        }
        let offset = self.bin.len();
        self.bin.extend(&self.png);
        self.json["bufferViews"]
            .as_array_mut()
            .unwrap()
            .push(json!({"buffer":0,"byteOffset":offset,"byteLength":self.png.len()}));
        self.json["images"] = json!([{"bufferView":5,"mimeType":"image/png"}]);
        self.json["buffers"][0]
            .as_object_mut()
            .unwrap()
            .remove("uri");
        self.json["buffers"][0]["byteLength"] = json!(self.bin.len());
        let mut json = serde_json::to_vec(&self.json).unwrap();
        while !json.len().is_multiple_of(4) {
            json.push(b' ');
        }
        while !self.bin.len().is_multiple_of(4) {
            self.bin.push(0);
        }
        let total = 12 + 8 + json.len() + 8 + self.bin.len();
        let mut bytes = Vec::new();
        for word in [
            0x46546c67u32,
            2,
            total as u32,
            json.len() as u32,
            0x4e4f534a,
        ] {
            bytes.extend(word.to_le_bytes());
        }
        bytes.extend(json);
        for word in [self.bin.len() as u32, 0x004e4942] {
            bytes.extend(word.to_le_bytes());
        }
        bytes.extend(&self.bin);
        self.path.set_extension("glb");
        std::fs::write(&self.path, bytes).unwrap();
    }
}
pub(in crate::importers::model_importer) fn base64(bytes: &[u8]) -> String {
    let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut value = String::new();
    for row in bytes.chunks(3) {
        let a = row[0];
        let b = row.get(1).copied().unwrap_or(0);
        let c = row.get(2).copied().unwrap_or(0);
        value.push(alphabet[(a >> 2) as usize] as char);
        value.push(alphabet[((a & 3) << 4 | b >> 4) as usize] as char);
        value.push(if row.len() > 1 {
            alphabet[((b & 15) << 2 | c >> 6) as usize] as char
        } else {
            '='
        });
        value.push(if row.len() > 2 {
            alphabet[(c & 63) as usize] as char
        } else {
            '='
        });
    }
    value
}
