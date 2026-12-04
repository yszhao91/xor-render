//! v6组合往返：真实UV1bank/basis、五槽继承reset、旧v5选项和坏输入先拒绝。
use super::*;
#[test]
fn uv_v6_preserves_secondary_bank_basis_override_and_previous_wire_defaults() {
    let (mut assets, options) = fixture::package();
    let limits = RenderAssetPackageLimits::default();
    let legacy = encode_render_asset_package(&assets, &options, limits).unwrap();
    assert_eq!(
        u32::from_le_bytes(legacy.metadata()[8..12].try_into().unwrap()),
        crate::production::RENDER_ASSET_PACKAGE_VERSION
    );
    let uv: Arc<[[f32; 2]]> = assets.meshes[0]
        .vertices
        .iter()
        .map(|v| [v.uv[1], -v.uv[0]])
        .collect::<Vec<_>>()
        .into();
    for mesh in &mut assets.meshes {
        mesh.uv1 = Some(uv.clone());
        for sub in &mut mesh.submeshes {
            sub.uv1_available = true;
            sub.tangent_tex_coord = 1;
        }
    }
    let transform = xor_asset::TextureUvTransform {
        tex_coord: 1,
        offset: [-0.0, 0.25],
        rotation: 0.75,
        scale: [-2.0, 0.5],
    };
    assets.materials[0].textures.coordinates.normal = Some(transform);
    assets.materials[0].textures.coordinates.base_color = Some(transform);
    assets.material_instances[0]
        .overrides
        .textures
        .coordinates
        .normal = Some(Default::default());
    let mut config = options.renderer_config();
    config.scene_optional_pipeline_limit = 0;
    config.directional_shadow_mode = DirectionalShadowMode::Cascades4;
    let options = RuntimeRenderOptions::new(config).unwrap();
    let encoded = encode_render_asset_package(&assets, &options, limits).unwrap();
    assert_eq!(
        u32::from_le_bytes(encoded.metadata()[8..12].try_into().unwrap()),
        crate::production::RENDER_ASSET_PACKAGE_VERSION
    );
    let loaded =
        decode_render_asset_package(encoded.metadata(), encoded.payload(), limits).unwrap();
    assert_eq!(loaded.options.renderer_config(), config);
    assert!(Arc::ptr_eq(
        loaded.assets.meshes[0].uv1.as_ref().unwrap(),
        loaded.assets.meshes[1].uv1.as_ref().unwrap()
    ));
    assert_eq!(
        loaded.assets.meshes[0].uv1.as_ref().unwrap().as_ref(),
        uv.as_ref()
    );
    assert_eq!(
        loaded.assets.meshes[0].submeshes,
        assets.meshes[0].submeshes
    );
    assert_eq!(
        loaded.assets.materials[0]
            .textures
            .coordinates
            .normal
            .unwrap()
            .bit_key(),
        transform.bit_key()
    );
    let library = CompiledMaterialLibrary::compile(&loaded.assets);
    assert_eq!(
        library.get("i").unwrap().textures.coordinates.normal,
        Some(Default::default())
    );
    let repeated = encode_render_asset_package(&loaded.assets, &loaded.options, limits).unwrap();
    assert_eq!(encoded.metadata(), repeated.metadata());
    assert_eq!(encoded.payload(), repeated.payload());
    // 当前LOD共享normal绑定：basis不一致明确拒绝，UV1资格必须覆盖实际所有层。
    let mut object = crate::canvas_scene::CanvasSceneObject::new(
        "uv-owner",
        crate::canvas_scene::CanvasSceneShape::Cube,
    );
    object.mesh_asset = Some("base".into());
    let scene = crate::canvas_scene::CanvasSceneSnapshot {
        objects: vec![object],
        ..Default::default()
    };
    validate_render_scene_assets(&scene, &assets).unwrap();
    assets.meshes[1].submeshes[0].tangent_tex_coord = 0;
    assert!(
        encode_render_asset_package(&assets, &options, limits).is_err(),
        "混合LOD切线来源不能覆盖健康作者T"
    );
    assets.meshes[1].submeshes[0].tangent_tex_coord = 1;
    // 令所有层basis0以单独核对实际UV1可用性，而非先被basis合同阻断。
    for mesh in &mut assets.meshes {
        for sub in &mut mesh.submeshes {
            sub.tangent_tex_coord = 0;
        }
    }
    assets.meshes[1].submeshes[0].uv1_available = false;
    assert_eq!(
        validate_render_scene_assets(&scene, &assets)
            .unwrap_err()
            .domain,
        "纹理坐标"
    );
    assets.meshes[1].submeshes[0].uv1_available = true;
    // borrowed bank标量/长度与作者typed门禁必须拒绝；不修补坏输入。
    assets.meshes[0].uv1 = Some(Arc::from([[0.0, 0.0]]));
    assert!(encode_render_asset_package(&assets, &options, limits).is_err());
    assets.meshes[0].uv1 = Some(uv);
    assets.materials[0]
        .textures
        .coordinates
        .normal
        .as_mut()
        .unwrap()
        .tex_coord = 2;
    assert!(encode_render_asset_package(&assets, &options, limits).is_err());
}
