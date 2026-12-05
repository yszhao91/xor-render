//! 实际glTF→公共资产映射→Shader图像，与人工面角参考和损坏旧基对照。
use super::*;
use crate::canvas_scene::{CanvasProjection, CanvasSceneCamera};
use crate::production::{
    mesh_from_model, RenderAssetSnapshot, RenderMeshAsset, RenderTextureAsset, RenderTextureMip,
};
use xor_asset::importers::model_importer::{ModelImportSettings, ModelImporter};

fn mesh(name: &str) -> RenderMeshAsset {
    let directory = std::env::var_os("XOR_RENDER_FIXTURE_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../xor-asset/tests/fixtures/render-frames")
        });
    let model = ModelImporter::new()
        .load_model(
            &directory.join(format!("{name}.gltf")),
            &ModelImportSettings::default(),
        )
        .unwrap();
    mesh_from_model("imported".into(), 1, &model).unwrap()
}

fn manual(mut mesh: RenderMeshAsset, name: &str, wrong: bool) -> RenderMeshAsset {
    let mut vertices = mesh.vertices.to_vec();
    for (corner, vertex) in vertices.iter_mut().enumerate() {
        if name == "flat-hard-edges" {
            vertex.normal = if wrong {
                [0.0, 1.0, 0.0]
            } else if corner < 3 {
                [
                    0.0,
                    (-1.0_f64 / 5.0_f64.sqrt()) as f32,
                    (2.0_f64 / 5.0_f64.sqrt()) as f32,
                ]
            } else {
                [0.0, 1.0, 0.0]
            };
            vertex.tangent = [1.0, 0.0, 0.0, if corner < 3 { 1.0 } else { -1.0 }];
        } else {
            vertex.normal = [0.0, 0.0, 1.0];
            vertex.tangent = if corner < 3 || wrong {
                [1.0, 0.0, 0.0, 1.0]
            } else {
                [0.0, -1.0, 0.0, -1.0]
            };
        }
    }
    mesh.vertices = vertices.into();
    mesh
}

fn assets(mesh: RenderMeshAsset) -> RenderAssetSnapshot {
    RenderAssetSnapshot {
        meshes: vec![mesh],
        // 显式测试纹理：尚未冒充glTF内嵌图像解码/引用链。
        textures: vec![RenderTextureAsset {
            cooked_bc7: None,
            mip_provenance: None,
            key: "tilted-normal".into(),
            revision: 1,
            srgb: false,
            mips: vec![RenderTextureMip {
                width: 1,
                height: 1,
                rgba8: vec![210, 160, 235, 255].into(),
            }],
        }],
        ..Default::default()
    }
}

fn snapshot(mapped: bool) -> CanvasSceneSnapshot {
    let mut object = CanvasSceneObject::new("source", CanvasSceneShape::Cube);
    object.mesh_asset = Some("imported".into());
    object.scale = [1.1, 1.7, 0.6];
    object.position = [0.0, 0.7, 0.0];
    object.cast_shadows = false;
    object.material.inline_surface.base_color = [0.7, 0.3, 0.1, 1.0];
    object.material.inline_surface.roughness = 0.55;
    if mapped {
        object.material.inline_textures.normal = Some("tilted-normal".into());
    }
    let mut sun = crate::canvas_scene::CanvasSceneLight::new(
        "sun",
        crate::canvas_scene::CanvasLightKind::Directional,
    );
    sun.direction = [-0.4, -0.8, -1.0];
    CanvasSceneSnapshot {
        particle_emitters: Vec::new(),
        terrain_bindings: Vec::new(),
        environment: Default::default(),
        objects: vec![object],
        lights: vec![sun],
        camera: Some(CanvasSceneCamera {
            cull_mask: crate::canvas_scene::CanvasLayerMask::default_camera(),
            position: [3.0, 2.0, 6.0],
            rotation_degrees: [0.0; 3],
            target: Some([0.0, 0.7, 0.3]),
            up: None,
            projection: CanvasProjection::Orthographic {
                vertical_size: 4.0,
                near: 0.1,
                far: 100.0,
            },
        }),
        hlod_groups: Vec::new(),
        reflection_probes: Vec::new(),
    }
}

fn image(renderer: &mut WgpuCanvasRenderer, device: &wgpu::Device, queue: &wgpu::Queue) -> Vec<u8> {
    super::image::pixels(&render_frame(renderer, device, queue), device, queue)
}

fn save(name: &str, pixels: &[u8]) {
    if let Ok(directory) = std::env::var("XOR_RENDER_EVIDENCE_DIR") {
        let backend = std::env::var("XOR_RENDER_TEST_BACKEND").unwrap();
        let path = std::path::Path::new(&directory).join(format!("{backend}-{name}.rgba"));
        use std::io::Write;
        // 不覆盖已有证据；只有专项入口设置目录时保存附件。
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .unwrap()
            .write_all(pixels)
            .unwrap();
    }
}

fn same(actual: &[u8], expected: &[u8], label: &str) {
    let different = actual.iter().zip(expected).filter(|(a, b)| a != b).count();
    let maximum = actual
        .iter()
        .zip(expected)
        .map(|(a, b)| a.abs_diff(*b))
        .max()
        .unwrap();
    assert_eq!(
        different, 0,
        "{label} 差异通道={different}，最大差={maximum}"
    );
}

#[test]
#[ignore = "真实GPU：glTF硬边/面法线/镜像UV切线在属性、线性及空间间接入口符合人工方向"]
fn imported_corner_frames_match_manual_lighting_and_reject_old_constant_frames() {
    let (device, queue) = device(false);
    let (attribute_device, attribute_queue) = device_with_limits(
        false,
        Some(wgpu::Limits {
            max_storage_buffers_per_shader_stage: 0,
            ..Default::default()
        }),
    );
    let mut direct = WgpuCanvasRenderer::new(&attribute_device, FORMAT, 1);
    let mut linear = WgpuCanvasRenderer::new(&device, FORMAT, 1);
    let mut spatial = WgpuCanvasRenderer::with_config(
        &device,
        FORMAT,
        1,
        ProductionRendererConfig {
            gpu_spatial_visibility: true,
            ..Default::default()
        },
    );
    let mut reference = WgpuCanvasRenderer::new(&device, FORMAT, 1);
    let mut wrong = WgpuCanvasRenderer::new(&device, FORMAT, 1);
    for (iteration, (name, mapped)) in [
        ("flat-hard-edges", false),
        ("flat-hard-edges", true),
        ("mirrored-uv", true),
    ]
    .into_iter()
    .enumerate()
    {
        let mut imported = mesh(name);
        imported.revision = iteration as u64 + 1;
        let scene = snapshot(mapped);
        let inputs = assets(imported.clone());
        for renderer in [&mut direct, &mut linear, &mut spatial] {
            renderer.set_assets(&inputs);
            renderer.set_scene(&scene);
        }
        reference.set_assets(&assets(manual(imported.clone(), name, false)));
        reference.set_scene(&scene);
        wrong.set_assets(&assets(manual(imported, name, true)));
        wrong.set_scene(&scene);
        let actual = image(&mut linear, &device, &queue);
        let expected = image(&mut reference, &device, &queue);
        let broken = image(&mut wrong, &device, &queue);
        let label = format!("{name}-mapped{mapped}");
        save(&format!("{label}-actual"), &actual);
        save(&format!("{label}-reference"), &expected);
        save(&format!("{label}-broken"), &broken);
        same(&actual, &expected, &format!("{label} 人工面角参考"));
        same(
            &actual,
            &image(&mut direct, &attribute_device, &attribute_queue),
            &format!("{label} 属性入口"),
        );
        same(
            &actual,
            &image(&mut spatial, &device, &queue),
            &format!("{label} 空间间接入口"),
        );
        let differences = actual.iter().zip(&broken).filter(|(a, b)| a != b).count();
        eprintln!("{label} 旧常量错误基差异通道={differences}，导入/人工/三入口逐字节相同");
        assert!(
            differences >= 64,
            "反例必须能识别法线/手性错误，而不是只有背景"
        );
        // 第二组只变纹理引用；相同派生几何即使资产修订推进也复用GPU数据。
        assert_eq!(
            linear.diagnostics().uploaded_vertex_bytes,
            if iteration == 1 { 0 } else { 6 * 64 }
        );
        // 两夹具再索引后都是0..6且边目录一致，后续更换顶点仍可复用索引。
        assert_eq!(
            linear.diagnostics().uploaded_index_bytes,
            if iteration == 0 { (6 + 12) * 4 } else { 0 }
        );
        image(&mut linear, &device, &queue);
        assert_eq!(
            linear.diagnostics().scene_upload_bytes(),
            0,
            "稳定帧不重做Cook/上传"
        );
    }
}
