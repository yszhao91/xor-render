//! 粗边补真实细中点，固定VB+16连接模板；同时接两边的角cell只生成一个fan。
pub(super) fn indices(
    width: u32,
    origin: [u32; 2],
    cells: u32,
    level: u32,
    mask: u32,
    output: &mut Vec<u32>,
) {
    let step = 1 << level;
    let [ox, oz] = origin;
    for z in (0..cells).step_by(step as usize) {
        for x in (0..cells).step_by(step as usize) {
            let index = |dx: u32, dz: u32| (oz + z + dz) * width + ox + x + dx;
            let a = index(0, 0);
            let b = index(step, 0);
            let c = index(0, step);
            let d = index(step, step);
            let north = level > 0 && z == 0 && mask & 1 != 0;
            let east = level > 0 && x + step == cells && mask & 2 != 0;
            let south = level > 0 && z + step == cells && mask & 4 != 0;
            let west = level > 0 && x == 0 && mask & 8 != 0;
            if !(north || east || south || west) {
                output.extend([a, c, b, b, c, d]);
                continue;
            }
            // XZ顺序沿正面Y向上绕行；边上每个真实中点都参与非退化三角。
            let mut polygon = [0_u32; 8];
            let mut count = 0;
            let mut push = |v| {
                polygon[count] = v;
                count += 1;
            };
            push(a);
            if west {
                push(index(0, step / 2));
            }
            push(c);
            if south {
                push(index(step / 2, step));
            }
            push(d);
            if east {
                push(index(step, step / 2));
            }
            push(b);
            if north {
                push(index(step / 2, 0));
            }
            let center = index(step / 2, step / 2);
            for i in 0..count {
                output.extend([center, polygon[i], polygon[(i + 1) % count]]);
            }
        }
    }
}
/// 所有16接缝mask的严格最大索引数；内部cell始终两三角，不重复按边界fan预付。
/// 单个cell覆盖整patch时最多8fan；否则四角最多6fan，单边cell最多5fan。
pub(super) fn maximum_indices(cells: u32, level: u32) -> u64 {
    let edge = u64::from(cells >> level);
    if edge == 1 {
        24
    } else {
        (edge - 2) * (edge - 2) * 6 + (edge - 2) * 4 * 15 + 4 * 18
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn maximum_indices_matches_actual_worst_mask_for_all_chunk_levels() {
        for cells in [8_u32, 16, 32] {
            for level in 1..=cells.ilog2() {
                let maximum = maximum_indices(cells, level);
                let mut actual_maximum = 0;
                for mask in 0..16 {
                    let mut output = Vec::new();
                    indices(cells + 1, [0, 0], cells, level, mask, &mut output);
                    actual_maximum = actual_maximum.max(output.len() as u64);
                    assert!(output.len() as u64 <= maximum);
                }
                assert_eq!(
                    actual_maximum, maximum,
                    "不能过预付后默默扩容，也不重复全cell fan额度"
                );
            }
        }
    }
}
