//! 同次主JSON/外BIN真实夹具；原source index、joint序与名字故意不等价。
use super::super::*;
use serde_json::{json, Value};
pub(super) struct Fixture {
    pub root: tempfile::TempDir,
    pub path: std::path::PathBuf,
    pub json: Value,
    pub bin: Vec<u8>,
}
impl Fixture {
    pub fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir(root.path().join("Models")).unwrap();
        let path = root.path().join("Models/dynamic.gltf");
        let mut f = Self {
            root,
            path,
            json: json!({"asset":{"version":"2.0"},"scene":0,"scenes":[{"nodes":[0]}],"nodes":[{"children":[4,1]},{"mesh":0,"skin":0,"translation":[9,10,11],"scale":[-2,0,3]},{"name":"duplicate"},{"name":"duplicate"},{"translation":[1,2,0],"children":[3,2]}],"skins":[{"joints":[3,2],"skeleton":0}],"buffers":[{"uri":"mesh.bin","byteLength":0}],"bufferViews":[],"accessors":[],"meshes":[{"primitives":[{"attributes":{}}]}]}),
            bin: Vec::new(),
        };
        f.geometry(false);
        f
    }
    pub fn floats(&mut self, shape: &str, width: usize, values: &[f32], bounds: bool) -> usize {
        let bytes = values
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect::<Vec<_>>();
        let index = self.accessor(shape, 5126, values.len() / width, &bytes);
        if bounds {
            let min = (0..width)
                .map(|a| {
                    values
                        .iter()
                        .skip(a)
                        .step_by(width)
                        .copied()
                        .fold(f32::INFINITY, f32::min)
                })
                .collect::<Vec<_>>();
            let max = (0..width)
                .map(|a| {
                    values
                        .iter()
                        .skip(a)
                        .step_by(width)
                        .copied()
                        .fold(f32::NEG_INFINITY, f32::max)
                })
                .collect::<Vec<_>>();
            self.json["accessors"][index]["min"] = json!(min);
            self.json["accessors"][index]["max"] = json!(max);
        }
        index
    }
    pub fn accessor(&mut self, shape: &str, component: u32, count: usize, bytes: &[u8]) -> usize {
        while !self.bin.len().is_multiple_of(4) {
            self.bin.push(0);
        }
        let start = self.bin.len();
        self.bin.extend_from_slice(bytes);
        let views = self.json["bufferViews"].as_array_mut().unwrap();
        let view = views.len();
        views.push(json!({"buffer":0,"byteOffset":start,"byteLength":bytes.len()}));
        let accessors = self.json["accessors"].as_array_mut().unwrap();
        let index = accessors.len();
        accessors
            .push(json!({"bufferView":view,"componentType":component,"count":count,"type":shape}));
        index
    }
    pub fn geometry(&mut self, seams: bool) {
        self.bin.clear();
        self.json["bufferViews"] = json!([]);
        self.json["accessors"] = json!([]);
        let mut p = vec![0., 0., 0., 1., 0., 0., 0., 1., 0.];
        if seams {
            p.extend_from_within(..);
        }
        let count = p.len() / 3;
        let position = self.floats("VEC3", 3, &p, true);
        let mut attrs = json!({"POSITION":position});
        if !seams {
            let n = self.floats("VEC3", 3, &[0., 0., 1.].repeat(count), false);
            attrs["NORMAL"] = json!(n);
        }
        let mut joints = Vec::new();
        let mut weights = Vec::new();
        for i in 0..count {
            joints.extend([0u16, 1, 0, 0].into_iter().flat_map(u16::to_le_bytes));
            weights.extend(if i < 3 {
                [0.25, 0.75, 0., 0.]
            } else {
                [0.75, 0.25, 0., 0.]
            });
        }
        let j = self.accessor("VEC4", 5123, count, &joints);
        let w = self.floats("VEC4", 4, &weights, false);
        attrs["JOINTS_0"] = json!(j);
        attrs["WEIGHTS_0"] = json!(w);
        let uv = self.floats(
            "VEC2",
            2,
            &[0., 0., 1., 0., 0., 1.].repeat(count / 3),
            false,
        );
        attrs["TEXCOORD_0"] = json!(uv);
        attrs["TEXCOORD_1"] = json!(uv);
        self.json["meshes"][0]["primitives"][0] = json!({"attributes":attrs});
    }
    pub fn animations(&mut self) {
        let times = self.floats("SCALAR", 1, &[0., 2.], true);
        let t = self.floats("VEC3", 3, &[0., 0., 0., 2., 0., 0.], false);
        let r = self.floats("VEC4", 4, &[0., 0., 0., 1., 0., 0., 1., 0.], false);
        let s = self.floats(
            "VEC3",
            3,
            &[
                0., 0., 0., 1., 1., 1., 1., 1., 1., 1., 1., 1., 0., 0., 0., 0., 0., 0.,
            ],
            false,
        );
        self.json["animations"] = json!([{"name":"","samplers":[{"input":times,"output":t,"interpolation":"STEP"},{"input":times,"output":r,"interpolation":"LINEAR"},{"input":times,"output":s,"interpolation":"CUBICSPLINE"}],"channels":[{"sampler":0,"target":{"node":4,"path":"translation"}},{"sampler":1,"target":{"node":2,"path":"rotation"}},{"sampler":2,"target":{"node":3,"path":"scale"}}]}]);
    }
    pub fn write(&mut self) {
        self.json["buffers"][0]["byteLength"] = json!(self.bin.len());
        std::fs::write(self.root.path().join("Models/mesh.bin"), &self.bin).unwrap();
        std::fs::write(&self.path, serde_json::to_vec(&self.json).unwrap()).unwrap();
    }
    pub fn import(&mut self) -> XorResult<crate::ImportedSourceOutput> {
        self.write();
        let importer = ModelImporter::new().with_settings(settings());
        let input_options = ImportOptions::default();
        let options = importer.normalize_options(&input_options)?;
        importer.import_with_source_proof(&self.path, options.as_ref(), Some(self.root.path()))
    }
}
pub(super) fn settings() -> ModelImportSettings {
    ModelImportSettings {
        dynamic: true,
        scale: 2.,
        ..Default::default()
    }
}
