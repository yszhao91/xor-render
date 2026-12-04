use super::*;
pub(super) fn pipeline(root: &Path) -> ImportPipeline {
    let mut pipeline = ImportPipeline::new().with_metadata_root(root).unwrap();
    pipeline.register_importer(Arc::new(crate::TextureImporter::new()));
    pipeline.register_importer(Arc::new(crate::ModelImporter::new()));
    pipeline
}
pub(super) fn png(path: &Path) {
    image::RgbaImage::from_fn(4, 2, |x, _| {
        image::Rgba([if x % 2 == 0 { 255 } else { 0 }, 96, 192, 255])
    })
    .save(path)
    .unwrap();
}
pub(super) fn source(root: &Path) -> PathBuf {
    use serde_json::json;
    let mut data = Vec::new();
    for (position, uv) in [
        ([0., 0., 0.], [0., 0.]),
        ([1., 0., 0.], [1., 0.]),
        ([0., 1., 0.], [0., 1.]),
    ] {
        for value in position
            .into_iter()
            .chain([0., 0., 1., 1., 0., 0., 1.])
            .chain(uv)
        {
            data.extend_from_slice(&f32::to_le_bytes(value));
        }
    }
    data.extend([0u32, 1, 2].into_iter().flat_map(u32::to_le_bytes));
    std::fs::write(root.join("tri.bin"), data).unwrap();
    let value = json!({"asset":{"version":"2.0"},"scene":0,"scenes":[{"nodes":[0]}],"nodes":[{"mesh":0}],
        "buffers":[{"uri":"tri.bin","byteLength":156}],
        "bufferViews":[{"buffer":0,"byteLength":144,"byteStride":48},{"buffer":0,"byteOffset":144,"byteLength":12}],
        "accessors":[
            {"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]},
            {"bufferView":0,"byteOffset":12,"componentType":5126,"count":3,"type":"VEC3"},
            {"bufferView":0,"byteOffset":24,"componentType":5126,"count":3,"type":"VEC4"},
            {"bufferView":0,"byteOffset":40,"componentType":5126,"count":3,"type":"VEC2"},
            {"bufferView":1,"componentType":5125,"count":3,"type":"SCALAR"}],
        "meshes":[{"primitives":[{"attributes":{"POSITION":0,"NORMAL":1,"TANGENT":2,"TEXCOORD_0":3},"indices":4}]}]});
    let path = root.join("tri.gltf");
    std::fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
    path
}
pub(super) fn request(recipes: Vec<crate::TextureMipRecipe>) -> TextureRoleImportRequest {
    TextureRoleImportRequest {
        recipes,
        max_source_bytes: 4096,
        limits: Default::default(),
        retained_source_bytes: 0,
    }
}
