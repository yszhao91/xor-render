//! 只在云形修订安装时重排。作者原 RGBA8、资源身份和计费不变。
//! 云体与云影只消费 R 和 B，每个 32 位字存一条周期 X 边的两个端点。

const SIDE: usize = 32;

/// 源为 8×4 个 Z 切片的紧排图集，目标按 Z、Y、X 排列，直接写入已收费的映射区。
pub(in crate::canvas_wgpu::scene) fn write_pairs(
    source: &[u8],
    mut write: impl FnMut(usize, &[u8]),
) {
    assert_eq!(source.len(), super::BYTES as usize);
    let mut out = [0; 4 * SIDE];
    for row in 0..SIDE * SIDE {
        let z = row / SIDE;
        let y = row % SIDE;
        let offset = ((z / 8 * SIDE + y) * 8 + z % 8) * SIDE * 4;
        let input = &source[offset..offset + 4 * SIDE];
        for (x, dst) in out.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let a = x * 4;
            let b = (x + 1) % SIDE * 4;
            dst.copy_from_slice(&[input[a], input[a + 2], input[b], input[b + 2]]);
        }
        write(row * out.len(), &out);
    }
}

#[test]
fn every_edge_matches_both_authored_texels_including_x_wrap_and_slice_rows() {
    let mut atlas = vec![0; super::BYTES as usize];
    let mut packed = vec![0; atlas.len()];
    let color = |x: usize, y: usize, z: usize| {
        [(x * 7 + y * 17 + z * 31) as u8, (x + y * 5 + z * 13) as u8]
    };
    for (i, pixel) in atlas.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (u, v) = (i % 256, i / 256);
        let [r, b] = color(u % 32, v % 32, u / 32 + 8 * (v / 32));
        pixel.copy_from_slice(&[r, 193, b, 77]);
    }
    write_pairs(&atlas, |offset, row| {
        packed[offset..offset + row.len()].copy_from_slice(row)
    });
    for (i, pair) in packed.as_chunks::<4>().0.iter().enumerate() {
        let (x, y, z) = (i % 32, i / 32 % 32, i / 1024);
        assert_eq!(pair[..2], color(x, y, z));
        assert_eq!(pair[2..], color((x + 1) % 32, y, z));
    }
}
