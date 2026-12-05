//! 固定glTF的Alpha语义实际进入公共转换/资产编译/GPU，不依赖手工参数模拟。
use super::*;
use crate::production::{
    material_from_model, mesh_from_model, RenderAlphaMode, RenderMaterialSurface,
};
use xor_asset::importers::model_importer::{ModelImportSettings, ModelImporter};

#[test]
#[ignore = "真实GPU：固定glTF覆盖材质经编辑器共用映射/默认子网格材质，与人工主图/深度/阴影相同"]
fn production_alpha_imported_material_reaches_real_color_depth_and_shadow() {
    let directory = std::env::var_os("XOR_RENDER_FIXTURE_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../xor-asset/tests/fixtures/render-frames")
        });
    let model = ModelImporter::new()
        .load_model(
            &directory.join("alpha-mask.gltf"),
            &ModelImportSettings::default(),
        )
        .unwrap();
    let (device, queue) = device(false);
    let config = ProductionRendererConfig {
        gpu_visibility: false,
        shadow_quality: ShadowQuality::Low,
        bloom: crate::production::BloomConfig {
            enabled: false,
            ..Default::default()
        },
        ..Default::default()
    };
    let (mut scene, manual_assets) = super::alpha_reference::fixture(false);
    scene.lights[0].intensity = 4.0;
    scene.objects[0].material.inline_surface = RenderMaterialSurface {
        base_color: [1.0, 1.0, 1.0, 0.75],
        alpha_mode: RenderAlphaMode::Mask,
        alpha_cutoff: 0.4,
        metallic: 0.1,
        roughness: 0.6,
        double_sided: true,
        ..Default::default()
    };
    let mut source_assets = manual_assets.clone();
    source_assets.meshes = vec![mesh_from_model("curved".into(), 1, &model).unwrap()];
    let mut source =
        material_from_model("curved#material:0", 1, &model.materials[0], |reference| {
            reference.asset_key("curved")
        })
        .unwrap();
    // 显式输入纹理只用于验证覆盖乘法；不宣称已接通glTF内嵌图像解码。
    source.textures.base_color = Some("alpha-pattern".into());
    source_assets.materials = vec![source];
    let mut manual = WgpuCanvasRenderer::with_config(&device, FORMAT, 1, config);
    manual.set_display_style(CanvasDisplayStyle::Shaded);
    manual.set_assets(&manual_assets);
    manual.set_scene(&scene);
    render_frame(&mut manual, &device, &queue);
    let reference = super::hdr_probe::capture(&manual, &device, &queue, config);
    let reference_shadow = super::mirrored_reference::shadow(&manual, &device, &queue);
    let mut imported = WgpuCanvasRenderer::with_config(&device, FORMAT, 1, config);
    imported.set_display_style(CanvasDisplayStyle::Shaded);
    imported.set_assets(&source_assets);
    // 内联参数改成不透明反例；默认子网格材质必须实际胜出。
    scene.objects[0].material.inline_surface = Default::default();
    scene.objects[0].material.inline_textures = Default::default();
    imported.set_scene(&scene);
    render_frame(&mut imported, &device, &queue);
    let actual = super::hdr_probe::capture(&imported, &device, &queue, config);
    let shadow = super::mirrored_reference::shadow(&imported, &device, &queue);
    assert_eq!(
        imported.scene.mesh.batches[0].material.key,
        "curved#material:0"
    );
    let different = actual
        .final_image
        .iter()
        .zip(&reference.final_image)
        .filter(|(a, b)| a != b)
        .count();
    let depth_different = actual
        .depth
        .iter()
        .zip(&reference.depth)
        .filter(|(a, b)| a != b)
        .count();
    assert!(
        actual.depth == reference.depth,
        "导入主图深度必须一致，差异字节={depth_different}"
    );
    assert!(shadow == reference_shadow, "导入阴影深度必须一致");
    assert!(
        actual.final_image == reference.final_image,
        "导入颜色必须一致，差异通道={different}"
    );
    super::image::save("alpha-imported-source", "rgba", &actual.final_image);
    super::image::save("alpha-imported-depth", "depth32f", &actual.depth);
    super::image::save("alpha-imported-shadow", "depth32f", &shadow);
    eprintln!("Alpha glTF source -> shared mapper -> material row -> GPU color/depth/shadow PASS");
}
