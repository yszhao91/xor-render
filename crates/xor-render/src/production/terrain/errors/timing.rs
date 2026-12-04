//! 同一已准备source/mesh的误差阶段CPU对照；不混入Cook/GPU/帧率或warm项目总耗时。
use super::*;
use std::hint::black_box;
use web_time::{Duration, Instant};

#[test]
#[ignore = "独立同源CPU计时；默认129样本，可显式XOR_TERRAIN_TIMING_SOURCE选择实际高度文件"]
fn same_source_old_reference_and_shared_level_error_cpu_timing() {
    let source = if let Some(path) = std::env::var_os("XOR_TERRAIN_TIMING_SOURCE") {
        xor_asset::decode_heightfield_payload(&std::fs::read(path).unwrap(), Default::default())
            .unwrap()
    } else {
        xor_asset::HeightfieldNoiseRecipe::default()
            .generate()
            .unwrap()
    };
    let width = source.width();
    let cells = 32;
    assert!((width - 1).is_multiple_of(cells) && (source.height() - 1).is_multiple_of(cells));
    let mesh = mesh::build(
        &source,
        [4000., 120., 4000.],
        cells,
        "same-source-timing".into(),
        1,
        1 << 30,
    )
    .unwrap();
    let warm = |origin: [u32; 2]| {
        for z in origin[1]..=origin[1] + cells {
            for x in origin[0]..=origin[0] + cells {
                black_box(mesh.vertices[(z * width + x) as usize].position[1]);
            }
        }
    };
    let (mut old_time, mut new_time) = (Duration::ZERO, Duration::ZERO);
    for z in (0..source.height() - 1).step_by(cells as usize) {
        for x in (0..width - 1).step_by(cells as usize) {
            let origin = [x, z];
            for level in 1..=cells.ilog2() {
                let indices = std::array::from_fn::<_, 16, _>(|mask| {
                    let mut indices = Vec::new();
                    topology::indices(width, origin, cells, level, mask as u32, &mut indices);
                    indices
                });
                warm(origin);
                let start = Instant::now();
                let reference = indices
                    .iter()
                    .map(|indices| reference(black_box(&mesh.vertices), width, indices))
                    .fold(0.0_f32, f32::max);
                old_time += start.elapsed();
                warm(origin);
                let start = Instant::now();
                let actual =
                    level_vertical_bound(black_box(&mesh.vertices), width, origin, cells, level);
                new_time += start.elapsed();
                assert_eq!(actual.to_bits(), reference.to_bits());
            }
        }
    }
    eprintln!(
        "terrain_error_phase_same_mesh source={}x{}, digest={:02x?}, cells=32,size=[4000,120,4000], old_ms={}, new_ms={}; excludes Cook/topology allocation/GPU/RSS/FPS",
        width,
        source.height(),
        source.source_digest(),
        old_time.as_secs_f64() * 1000.,
        new_time.as_secs_f64() * 1000.
    );
}
