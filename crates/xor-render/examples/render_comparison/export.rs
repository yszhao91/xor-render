//! 中性数据导出只投影原Owner数组；不生成替代几何，也不把UE单位混入Xor。
use super::{arguments::Arguments, fixture::Fixture};
use serde_json::{json, Value};
use std::{collections::BTreeMap, path::Path};
use xor_render::{production::RenderMeshVertex, MeshBuilder};

fn mesh(vertices: impl Iterator<Item = RenderMeshVertex>, indices: &[u32]) -> Value {
    let vertices = vertices.collect::<Vec<_>>();
    json!({"positions":vertices.iter().map(|v|v.position).collect::<Vec<_>>(),
        "normals":vertices.iter().map(|v|v.normal).collect::<Vec<_>>(),
        "uv":vertices.iter().map(|v|v.uv).collect::<Vec<_>>(),
        "tangents":vertices.iter().map(|v|v.tangent).collect::<Vec<_>>(),"indices":indices})
}
fn png(path: &Path, width: u32, height: u32, rgba: &[u8]) -> Result<(), String> {
    let file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| e.to_string())?;
    let mut encoder = png::Encoder::new(file, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .map_err(|e| e.to_string())?
        .write_image_data(rgba)
        .map_err(|e| e.to_string())
}
pub(crate) fn write(fixture: &Fixture, args: &Arguments) -> Result<(), String> {
    std::fs::create_dir_all(&args.output).map_err(|e| e.to_string())?;
    let mut meshes = BTreeMap::new();
    // 尺度对应生产primitive_geometry，必须与生产CPU网格一致；由同MeshBuilder取得数组。
    for (name, (vertices, indices)) in [
        ("Cube", MeshBuilder::cube(2.)),
        ("Sphere", MeshBuilder::sphere(1., 24, 16)),
        ("Plane", MeshBuilder::plane(1.)),
    ] {
        meshes.insert(
            name.into(),
            mesh(
                vertices.into_iter().map(|v| RenderMeshVertex {
                    position: v.position,
                    normal: v.normal,
                    uv: v.uv,
                    tangent: v.tangent,
                }),
                &indices,
            ),
        );
    }
    for asset in &fixture.assets.meshes {
        meshes.insert(
            asset.key.clone(),
            mesh(asset.vertices.iter().copied(), &asset.indices),
        );
    }
    let mut textures = Vec::new();
    for (index, texture) in fixture.assets.textures.iter().enumerate() {
        let mut mips = Vec::new();
        for (level, mip) in texture.mips.iter().enumerate() {
            let file = format!("texture-{index}-mip-{level}.rgba8");
            std::fs::write(args.output.join(&file), &mip.rgba8).map_err(|e| e.to_string())?;
            mips.push(json!({"width":mip.width,"height":mip.height,"file":file}));
        }
        let mip = &texture.mips[0];
        let file = format!("texture-{index}.png");
        png(&args.output.join(&file), mip.width, mip.height, &mip.rgba8)?;
        textures.push(json!({"key":texture.key,"srgb":texture.srgb,"mips":mips,"png":file}));
    }
    let data = json!({"schema":"xor-render-comparison-fixture/1","case":args.case,"units":"m",
        "width":args.width,"height":args.height,"inputs":fixture.inputs,
        "camera":fixture.request.view_camera.as_ref().ok_or("缺相机")?.camera,
        "clear_color":fixture.request.clear_color,"scene":fixture.scene,"meshes":meshes,
        "materials":fixture.assets.materials.iter().map(|m|json!({"key":m.key,"surface":m.surface,"textures":m.textures})).collect::<Vec<_>>(),
        "textures":textures,"quality":{"msaa":4,"sample_shading":false,"environment":"Disabled",
        "bloom":false,"fxaa":false,"tonemap":"ACES","exposure_ev":0,"local_shadow_resolution":512,
        "shadows":args.case=="lighting-spot-shadow"}});
    std::fs::write(
        args.output.join("fixture.json"),
        serde_json::to_vec_pretty(&data).unwrap(),
    )
    .map_err(|e| e.to_string())
}
