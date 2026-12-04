//! 用旧逐triangle扫描作独立oracle，验证所有实际模板的联合界位型不变。
use super::super::{mesh, topology};
use super::*;
use xor_asset::HeightfieldPayload;

fn reference(vertices: &[RenderMeshVertex], width: u32, indices: &[u32]) -> f32 {
    let mut maximum = 0.0_f64;
    for triangle in indices.as_chunks::<3>().0 {
        let xs = triangle.map(|value| value % width);
        let zs = triangle.map(|value| value / width);
        let mut lo = f64::INFINITY;
        let mut hi = f64::NEG_INFINITY;
        for z in *zs.iter().min().unwrap()..=*zs.iter().max().unwrap() {
            for x in *xs.iter().min().unwrap()..=*xs.iter().max().unwrap() {
                let height = f64::from(vertices[(z * width + x) as usize].position[1]);
                lo = lo.min(height);
                hi = hi.max(height);
            }
        }
        maximum = maximum.max(hi - lo);
    }
    let rounded = maximum as f32;
    if f64::from(rounded) < maximum {
        rounded.next_up()
    } else {
        rounded
    }
}

#[test]
fn shared_level_bounds_match_all_sixteen_masks_bit_for_bit_on_actual_signed_rectangular_grid() {
    for cells in [8_u32, 16, 32] {
        let width = cells * 2 + 1;
        let height = cells + 1;
        let samples = (0..width * height)
            .map(|index| {
                let x = index % width;
                let z = index / width;
                if x == cells && z == cells / 2 {
                    7.
                } else {
                    let bits = index.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    ((bits >> 8) % 1000) as f32 * 0.0013 - 0.4
                }
            })
            .collect::<Vec<_>>();
        let source =
            HeightfieldPayload::from_heights(width, height, samples.into(), Default::default())
                .unwrap();
        let mesh = mesh::build(
            &source,
            [80., 3.13, 20.],
            cells,
            "signed-grid".into(),
            1,
            16 << 20,
        )
        .unwrap();
        for origin in [[0, 0], [cells, 0]] {
            let mut previous = 0.0_f32;
            for level in 1..=cells.ilog2() {
                let actual = level_vertical_bound(&mesh.vertices, width, origin, cells, level);
                let mut maximum = 0.0_f32;
                for mask in 0..16 {
                    let mut indices = Vec::new();
                    topology::indices(width, origin, cells, level, mask, &mut indices);
                    let old = reference(&mesh.vertices, width, &indices);
                    assert!(old <= actual, "任何边fan不得超过共用cell界");
                    maximum = maximum.max(old);
                }
                assert_eq!(
                    actual.to_bits(),
                    maximum.to_bits(),
                    "cells={cells},origin={origin:?},level={level}"
                );
                assert_eq!(
                    previous.max(actual).to_bits(),
                    previous.max(maximum).to_bits()
                );
                previous = previous.max(actual);
            }
        }
    }
}

#[test]
fn constant_negative_zero_and_extreme_finite_heights_keep_outward_rounding() {
    for (a, b) in [(-0.0, 0.0), (0.15, 0.15), (-1.0e30, 1.0), (-0.1, 0.2)] {
        let mut vertices = (0..81)
            .map(|index| RenderMeshVertex {
                position: [0., if index == 40 { b } else { a }, 0.],
                normal: [0., 1., 0.],
                uv: [0.; 2],
                tangent: [1., 0., 0., 1.],
            })
            .collect::<Vec<_>>();
        // 非规范附加几何（例如裙边）不能扩大原fine高度域；旧indices也不引用它们。
        vertices.push(RenderMeshVertex {
            position: [0., -f32::MAX, 0.],
            ..vertices[0]
        });
        vertices.push(RenderMeshVertex {
            position: [0., f32::MAX, 0.],
            ..vertices[0]
        });
        for level in 1..=3 {
            let mut indices = Vec::new();
            topology::indices(9, [0, 0], 8, level, 0, &mut indices);
            let actual = level_vertical_bound(&vertices, 9, [0, 0], 8, level);
            assert_eq!(
                actual.to_bits(),
                reference(&vertices, 9, &indices).to_bits()
            );
            assert!(f64::from(actual) >= (f64::from(b) - f64::from(a)).abs());
        }
    }
}

#[test]
fn non_integral_patch_source_still_fails_before_bound_reuse() {
    use super::super::{RenderTerrainGridAsset, TerrainGridSettings};
    let source = std::sync::Arc::new(
        HeightfieldPayload::from_heights(18, 10, vec![0.; 180].into(), Default::default()).unwrap(),
    );
    assert!(RenderTerrainGridAsset::from_heightfield(
        "invalid-patch".into(),
        1,
        source,
        [80., 3.13, 20.],
        TerrainGridSettings {
            chunk_cells: 8,
            pixel_error: 2.
        },
        16 << 20
    )
    .is_err());
}

#[cfg(test)]
#[path = "timing.rs"]
mod timing;
