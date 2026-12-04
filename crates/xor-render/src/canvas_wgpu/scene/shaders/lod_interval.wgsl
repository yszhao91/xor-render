// 只用于LOD屏幕误差的基本运算包围；不提供原生Raster/M0证书。
// 每算子经过位码邻位扩张，包含非最近舍入与FTZ normal hull；乘法先限制幅度避免溢出。
struct I32 { lo: f32, hi: f32, valid: u32 }
const LOD_NORMAL_MIN: f32 = 1.1754943508222875e-38;
fn i_bad() -> I32 { return I32(0.0, 0.0, 0u); }
fn i_finite(value: f32) -> bool { return (bitcast<u32>(value) & 0x7f800000u) != 0x7f800000u; }
fn i_down(value: f32) -> f32 {
    let bits = bitcast<u32>(value);
    if (bits & 0x7fffffffu) < 0x00800000u { return -LOD_NORMAL_MIN; }
    return bitcast<f32>(select(bits - 1u, bits + 1u, (bits & 0x80000000u) != 0u));
}
fn i_up(value: f32) -> f32 {
    let bits = bitcast<u32>(value);
    if (bits & 0x7fffffffu) < 0x00800000u { return LOD_NORMAL_MIN; }
    return bitcast<f32>(select(bits + 1u, bits - 1u, (bits & 0x80000000u) != 0u));
}
fn i_range(lo: f32, hi: f32) -> I32 {
    if !i_finite(lo) || !i_finite(hi) || abs(lo) > 1.0e30 || abs(hi) > 1.0e30 || lo > hi {
        return i_bad();
    }
    var lower = lo;
    var upper = hi;
    if abs(lo) < LOD_NORMAL_MIN { lower = -LOD_NORMAL_MIN; }
    if abs(hi) < LOD_NORMAL_MIN { upper = LOD_NORMAL_MIN; }
    return I32(lower, upper, 1u);
}
fn i_point(value: f32) -> I32 { return i_range(value, value); }
fn i_add(a: I32, b: I32) -> I32 {
    if a.valid == 0u || b.valid == 0u { return i_bad(); }
    // 输入各≤1e30，因此两次加法在输出校验之前也不可能溢出f32。
    let lo = a.lo + b.lo;
    let hi = a.hi + b.hi;
    if abs(lo) > 1.0e30 || abs(hi) > 1.0e30 { return i_bad(); }
    return i_range(i_down(lo), i_up(hi));
}
fn i_mul(a: I32, b: I32) -> I32 {
    if a.valid == 0u || b.valid == 0u || max(abs(a.lo), abs(a.hi)) > 1.0e15
        || max(abs(b.lo), abs(b.hi)) > 1.0e15 { return i_bad(); }
    let products = vec4<f32>(a.lo * b.lo, a.lo * b.hi, a.hi * b.lo, a.hi * b.hi);
    return i_range(i_down(min(min(products.x, products.y), min(products.z, products.w))),
        i_up(max(max(products.x, products.y), max(products.z, products.w))));
}
fn i_abs(a: I32) -> I32 {
    if a.valid == 0u { return i_bad(); }
    return I32(0.0, max(abs(a.lo), abs(a.hi)), 1u);
}
fn i_upper(a: I32) -> I32 {
    if a.valid == 0u { return i_bad(); }
    return i_point(a.hi);
}
fn i_transform(matrix: mat4x4<f32>, input: array<I32, 4>) -> array<I32, 4> {
    var output: array<I32, 4>;
    for (var row = 0u; row < 4u; row += 1u) {
        var sum = i_point(0.0);
        for (var column = 0u; column < 4u; column += 1u) {
            sum = i_add(sum, i_mul(i_point(matrix[column][row]), input[column]));
        }
        output[row] = sum;
    }
    return output;
}
fn i_row_norm(matrix: mat4x4<f32>, row: u32) -> I32 {
    var norm = i_point(0.0);
    for (var column = 0u; column < 3u; column += 1u) {
        norm = i_add(norm, i_abs(i_point(matrix[column][row])));
    }
    return i_upper(norm);
}
// max(矩阵1范数,∞范数)≥谱范数；避免sqrt精度合同，且非均匀对角scale仍取实际最大轴。
fn i_model_scale(matrix: mat4x4<f32>) -> I32 {
    var maximum = 0.0;
    for (var axis = 0u; axis < 3u; axis += 1u) {
        var row = i_point(0.0);
        var column = i_point(0.0);
        for (var part = 0u; part < 3u; part += 1u) {
            row = i_add(row, i_abs(i_point(matrix[part][axis])));
            column = i_add(column, i_abs(i_point(matrix[axis][part])));
        }
        if row.valid == 0u || column.valid == 0u { return i_bad(); }
        maximum = max(maximum, max(row.hi, column.hi));
    }
    return i_point(maximum);
}
