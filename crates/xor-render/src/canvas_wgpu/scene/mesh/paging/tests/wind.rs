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

fn opaque(start: u32, draw: u32) -> SceneBatch {
    let mut b = batch(start..start + 6, 0..0, draw);
    b.wind_recipe = Some(0);
    b.material_key = MaterialBindingKey::new(&b.material, true).with_wind(true);
    b
}

#[test]
fn depth_reuses_positions_across_seams_without_touching_masks_or_materials() {
    let a = opaque(0, 0);
    let mut b = opaque(6, 1);
    b.material.surface.alpha_mode = crate::production::RenderAlphaMode::Mask;
    assert!(!b.opaque_wind_depth());
    let mut mesh = fixture(12, (0..12).collect(), vec![a, b]);
    for i in 0..3 {
        mesh.vertices[i + 3].position = mesh.vertices[i].position;
        mesh.vertices[i + 9].position = mesh.vertices[i + 6].position;
    }
    mesh.vertices[5].position[1] = 0.0; // 原角为 -0.0，位模式不同，不能合并。
    pack(&mut mesh, 2048).unwrap();
    assert_eq!(mesh.geometry_pages.len(), 1);
    let p = &mesh.geometry_pages[0];
    let first = p.depth_offset as usize;
    assert_eq!(first, 12);
    assert_eq!(&p.indices[..first], &(0..12).collect::<Vec<_>>());
    assert_eq!(&p.indices[first..], &[0, 1, 2, 0, 1, 5, 6, 7, 8, 9, 10, 11]);
    for (&a, &b) in p.indices[..first].iter().zip(&p.indices[first..]) {
        assert_eq!(
            p.vertices[a as usize].position.map(f32::to_bits),
            p.vertices[b as usize].position.map(f32::to_bits)
        );
    }
}

#[test]
fn any_incompatible_consumer_vetoes_position_only_reuse() {
    for kind in 0..4 {
        let a = opaque(0, 0);
        let mut b = opaque(0, 1);
        match kind {
            0 => b.wind_recipe = None,
            1 => b.material.surface.alpha_mode = crate::production::RenderAlphaMode::Mask,
            2 => b.material.surface.mask_coverage = xor_asset::MaterialMaskCoverage::AreaHash,
            _ => b.material.surface.alpha_mode = crate::production::RenderAlphaMode::Blend,
        }
        let mut mesh = fixture(6, (0..6).collect(), vec![a, b]);
        mesh.vertices[3].position = mesh.vertices[0].position;
        pack(&mut mesh, 2048).unwrap();
        let p = &mesh.geometry_pages[0];
        assert_eq!(p.depth_offset, 0);
        assert_eq!(p.indices[3], 3);
    }
}

#[test]
fn optional_depth_indices_cannot_overflow_full_page_or_shift_later_draws() {
    let input = (0..60).map(|i| i % 3).collect::<Vec<_>>();
    let mut b = opaque(0, 0);
    b.indices = 0..60;
    let mut mesh = fixture(3, input.clone(), vec![b]);
    pack(&mut mesh, 256).unwrap();
    assert_eq!(mesh.geometry_pages[0].indices, input);
    assert_eq!(mesh.geometry_pages[0].depth_offset, 0);
    assert_eq!(mesh.base_bins[0].geometry.triangles, 0..60);
}

/// 可复现实景角点输入。每段是小端 u32 角数，再跟模型局部米制 f32x3，按三角顺序排列。
#[test]
#[ignore = "需要独立位置样本文件 XOR_TEST_POSITION_STREAM，CPU 原序逐位回验"]
fn actual_wind_corner_stream_roundtrips_every_position() {
    let raw = std::fs::read(std::env::var_os("XOR_TEST_POSITION_STREAM").unwrap()).unwrap();
    let mut data = &raw[..];
    let mut total = [0u64; 5];
    while !data.is_empty() {
        let count = u32::from_le_bytes(data[..4].try_into().unwrap());
        assert!(count > 0 && count.is_multiple_of(3));
        let (block, rest) = data[4..].split_at(count as usize * 12);
        data = rest;
        let mut b = opaque(0, 0);
        b.indices = 0..count;
        b.material.textures.base_color = Some("color".to_owned());
        b.material.textures.coordinates.base_color = Some(xor_asset::TextureUvTransform {
            tex_coord: 1,
            ..Default::default()
        });
        b.material_key = MaterialBindingKey::new(&b.material, true).with_wind(true);
        let mut mesh = fixture(count, (0..count).collect(), vec![b]);
        for (v, xyz) in mesh.vertices.iter_mut().zip(block.as_chunks::<12>().0) {
            v.position = std::array::from_fn(|k| {
                f32::from_le_bytes(xyz[4 * k..4 * k + 4].try_into().unwrap())
            });
        }
        pack(&mut mesh, 64 << 20).unwrap();
        let mut cursor = 0;
        for bin in &mesh.base_bins {
            let a = &bin.geometry;
            let page = &mesh.geometry_pages[a.page.0 as usize];
            assert_ne!(page.depth_offset, 0);
            let mut referenced = std::collections::HashSet::new();
            for i in a.triangles.clone() {
                let j = page.indices[(page.depth_offset + i) as usize] as usize;
                let src = mesh.vertices[cursor].position.map(f32::to_bits);
                assert_eq!(page.vertices[j].position.map(f32::to_bits), src);
                if !page.positions.is_empty() {
                    assert_eq!(page.positions[j].map(f32::to_bits), src);
                }
                assert_eq!(page.indices[i as usize] as usize, cursor);
                referenced.insert(j);
                cursor += 1;
            }
            total[2] += referenced.len() as u64;
        }
        assert_eq!(cursor, count as usize);
        total[0] += 1;
        total[1] += cursor as u64;
        for page in &mesh.geometry_pages {
            total[3] += size_of_val(page.positions.as_slice()) as u64;
            total[4] += (page.indices.len() - page.depth_offset as usize) as u64 * 4;
        }
    }
    assert!(total[0] > 0);
    eprintln!(
        "position_stream parts={} corners={} referenced={} packed_bytes={} depth_index_bytes={}",
        total[0], total[1], total[2], total[3], total[4]
    );
}
