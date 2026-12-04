//! 轮廓和普通三角面共用当前格式，验证掩码和往返一致性。
use super::*;

fn package(mask: u8) -> (RenderAssetSnapshot, RuntimeRenderOptions) {
    let (mut assets, options) = fixture::package();
    assets.meshes.truncate(1);
    assets.mesh_lods.clear();
    let mesh = &mut assets.meshes[0];
    mesh.vertices = mesh
        .indices
        .iter()
        .map(|i| mesh.vertices[*i as usize])
        .collect::<Vec<_>>()
        .into();
    mesh.indices = (0..6).collect::<Vec<u32>>().into();
    mesh.submeshes[0].primitive = RenderPrimitiveBinding::SurfaceContours { side_mask: mask };
    // 同包普通Surface不变成Contour，显式空边也必须保持Some(empty)。
    mesh.validate().unwrap();
    (assets, options)
}

#[test]
fn contour_roundtrip_keeps_masks_original_attributes_and_plain_surface() {
    let limits = RenderAssetPackageLimits::default();
    for mask in 1..=7 {
        let (assets, options) = package(mask);
        let encoded = encode_render_asset_package(&assets, &options, limits).unwrap();
        let loaded =
            decode_render_asset_package(encoded.metadata(), encoded.payload(), limits).unwrap();
        assert_eq!(loaded.package_version, RENDER_ASSET_PACKAGE_VERSION);
        let actual = &loaded.assets.meshes[0];
        let original = &assets.meshes[0];
        assert_eq!(actual.key, original.key);
        assert_eq!(actual.revision, original.revision);
        assert_eq!(actual.vertices.as_ref(), original.vertices.as_ref());
        assert_eq!(actual.indices.as_ref(), original.indices.as_ref());
        assert_eq!(actual.submeshes, original.submeshes);
        assert_eq!(
            actual.submeshes[1].primitive,
            RenderPrimitiveBinding::Surface
        );
        assert_eq!(
            actual.vertices[0].uv.map(f32::to_bits),
            original.vertices[0].uv.map(f32::to_bits)
        );
        let again = encode_render_asset_package(&loaded.assets, &loaded.options, limits).unwrap();
        assert_eq!(again.metadata(), encoded.metadata());
        assert_eq!(again.payload(), encoded.payload());
    }
    let (assets, options) = package(1);
    let mut scene = crate::canvas_scene::CanvasSceneSnapshot::default();
    let mut object = crate::canvas_scene::CanvasSceneObject::new(
        "coverage",
        crate::canvas_scene::CanvasSceneShape::Cube,
    );
    object.material.inline_surface.alpha_mode = RenderAlphaMode::Mask;
    object.material.inline_surface.mask_coverage = xor_asset::MaterialMaskCoverage::AreaHash;
    scene.objects.push(object);
    let joint = encode_render_asset_package_for_scene(&assets, &options, &scene, limits).unwrap();
    let loaded = decode_render_asset_package(joint.metadata(), joint.payload(), limits).unwrap();
    assert_eq!(loaded.package_version, RENDER_ASSET_PACKAGE_VERSION);
    assert_eq!(
        loaded.assets.meshes[0].submeshes[0]
            .primitive
            .contour_mask(),
        Some(1)
    );
}

#[test]
fn contour_bad_typed_mask_wire_mask_and_downgrade_reject_instead_of_drop() {
    let limits = RenderAssetPackageLimits::default();
    let (assets, options) = package(1);
    let first = encode_render_asset_package(&assets, &options, limits).unwrap();
    let mut second_assets = assets.clone();
    second_assets.meshes[0].submeshes[0].primitive =
        RenderPrimitiveBinding::SurfaceContours { side_mask: 2 };
    let second = encode_render_asset_package(&second_assets, &options, limits).unwrap();
    assert_eq!(first.payload(), second.payload());
    let changes = first
        .metadata()
        .iter()
        .zip(second.metadata())
        .enumerate()
        .filter_map(|(i, (a, b))| (a != b).then_some(i))
        .collect::<Vec<_>>();
    assert_eq!(changes.len(), 1, "metadata中只有显式mask发生变化");
    for bad in [8, 128, 255] {
        let mut corrupted = first.metadata().to_vec();
        corrupted[changes[0]] = bad;
        assert!(matches!(
            decode_render_asset_package(&corrupted, first.payload(), limits),
            Err(RenderAssetPackageError::InvalidData {
                domain: "Surface轮廓",
                ..
            })
        ));
    }
    for bad in [0, 8, 255] {
        second_assets.meshes[0].submeshes[0].primitive =
            RenderPrimitiveBinding::SurfaceContours { side_mask: bad };
        assert!(encode_render_asset_package(&second_assets, &options, limits).is_err());
    }
    let mut downgraded = first.metadata().to_vec();
    downgraded[8..12].copy_from_slice(&(RENDER_ASSET_PACKAGE_VERSION - 1).to_le_bytes());
    assert!(decode_render_asset_package(&downgraded, first.payload(), limits).is_err());
    let mut future = first.metadata().to_vec();
    future[8..12].copy_from_slice(&(RENDER_ASSET_PACKAGE_VERSION + 1).to_le_bytes());
    assert!(matches!(
        decode_render_asset_package(&future, first.payload(), limits),
        Err(RenderAssetPackageError::UnsupportedVersion(v)) if v == RENDER_ASSET_PACKAGE_VERSION + 1
    ));
}
