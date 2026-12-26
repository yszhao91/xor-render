//! 共用物理地址的所有材质必须一致允许复用。逻辑索引和线段永远使用原始角。
use super::*;

#[test]
fn wind_reuse_preserves_edges_and_respects_all_consumers() {
    for uses_secondary in [false, true] {
        let mut a = batch(0..6, 6..8, 0);
        a.wind_recipe = Some(0);
        a.material.textures.base_color = Some("leaf".to_owned());
        a.material_key = MaterialBindingKey::new(&a.material, true).with_wind(true);
        let mut b = a.clone();
        b.instances = 1..2;
        if uses_secondary {
            b.material.textures.coordinates.base_color = Some(xor_asset::TextureUvTransform {
                tex_coord: 1,
                ..Default::default()
            });
            b.material_key = MaterialBindingKey::new(&b.material, true).with_wind(true);
        }
        let original = vec![0, 1, 2, 3, 4, 5, 3, 4];
        let mut mesh = fixture(6, original.clone(), vec![a, b]);
        mesh.vertices[3] = mesh.vertices[0];
        mesh.vertices[3].uv1 = [0.25, 0.75];
        pack(&mut mesh, 2048).unwrap();
        assert_eq!(mesh.indices, original);
        assert_eq!(mesh.base_bins[0].geometry, mesh.base_bins[1].geometry);
        let page = &mesh.geometry_pages[0];
        assert_eq!(page.indices[3], if uses_secondary { 3 } else { 0 });
        assert_eq!(&page.indices[6..8], &[3, 4]);
        assert_eq!(page.surface_offset, if uses_secondary { 8 } else { 0 });
        assert_eq!(page.indices[page.surface_offset as usize + 3], 0);
        assert_eq!(page.vertices[3].uv1, [0.25, 0.75]);
    }
}
