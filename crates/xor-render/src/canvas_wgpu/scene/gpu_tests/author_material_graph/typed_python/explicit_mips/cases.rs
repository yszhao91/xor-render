//! 静态独立期望与作者语句并列；不从生成WGSL或物理tail读回计算参考。
use super::*;
pub(super) const COUNT: usize = 11;
pub(super) fn source(case: usize) -> String {
    let body=match case {
        0 => "color = texture_lod(\"base_color\", vec2(0.01), 0.0).rgb\n    r = 0.25",
        1 => "color = texture_lod(\"base_color\", vec2(0.01), 1.5).rgb\n    r = 0.25",
        2 => "color = texture_lod(\"base_color\", vec2(0.01), 3.0).rgb\n    r = 0.25",
        3 => "s = texture_size(\"base_color\", 1)\n    item = texture_load_checked(\"base_color\", ivec2(int(s.x) - 1, int(s.y) - 1), 1)\n    color = item.value.rgb\n    r = 0.25 if item.valid else 0.75",
        4 => "item = texture_load_checked(\"base_color\", ivec2(0), 0)\n    color = item.value.rgb + vec3(0.125)\n    r = 0.25 if item.valid else 0.75",
        5 => "a = texture_load_checked(\"base_color\", ivec2(-1, 0), 1)\n    b = texture_load_checked(\"base_color\", ivec2(8, 8), 1)\n    c = texture_load_checked(\"base_color\", ivec2(0), -1)\n    d = texture_load_checked(\"base_color\", ivec2(0), 99)\n    color = a.value.rgb + b.value.rgb + c.value.rgb + d.value.rgb + vec3(0.125)\n    r = 0.75 if a.valid or b.valid or c.valid or d.valid else 0.25",
        6 => "s = texture_size(\"base_color\")\n    count = texture_levels(\"base_color\")\n    color = vec3(float(s.x) / 16.0, float(s.y) / 16.0, float(count) / 8.0)\n    r = 0.25",
        7 => "s = texture_size(\"base_color\", 1)\n    bad = texture_size(\"base_color\", -1) + texture_size(\"base_color\", 99)\n    count = texture_levels(\"base_color\")\n    color = vec3(float(s.x) / 8.0 + float(bad.x), float(s.y) / 8.0 + float(bad.y), float(count) / 8.0)\n    r = 0.25",
        8 => "a = texture_grad(\"base_color\", vec2(0.01), vec2(0.00001, 0.0), vec2(0.0, 0.00001))\n    b = texture_lod(\"base_color\", vec2(0.01), 1.0)\n    s = texture_size(\"base_color\", 1)\n    c = texture_load_checked(\"base_color\", ivec2(int(s.x) - 1, int(s.y) - 1), 1)\n    color = (a.rgb + b.rgb + c.value.rgb) * 0.25\n    r = 0.25 if c.valid else 0.75",
        // 最大有限f32的十进制精确表示邻域，转f32后为0x7f7fffff，不用Inf伪装边界。
        9 => "color = texture_lod(\"base_color\", vec2(0.01), 3.4028234663852886e38).rgb\n    r = 0.25",
        _ => "color = texture_lod(\"base_color\", vec2(0.01), -3.4028234663852886e38).rgb\n    r = 0.25",
    };
    format!("def material():\n    {body}\n    return surface(emissive=color, roughness=r)\n")
}
pub(super) fn expected(shape: usize, case: usize, tail: bool) -> ([f32; 3], f32) {
    let (w, h, count) = fixture::SHAPES[shape];
    let rgb = |level: usize| {
        fixture::COLORS[level][..3]
            .iter()
            .map(|v| f32::from(*v) / 255.0)
            .collect::<Vec<_>>()
            .try_into()
            .unwrap()
    };
    let c = match case {
        0 => rgb(if tail { 1 } else { 0 }),
        1 => {
            if shape == 2 {
                [0.0, 1.0, 0.0]
            } else {
                [0.0, 0.5, 0.5]
            }
        }
        2 => rgb(count - 1),
        3 => [1.0; 3],
        4 => {
            if tail {
                [0.125; 3]
            } else {
                [1.125, 0.125, 0.125]
            }
        }
        5 => [0.125; 3],
        6 => [w as f32 / 16.0, h as f32 / 16.0, count as f32 / 8.0],
        7 => [
            (w >> 1) as f32 / 8.0,
            (h >> 1) as f32 / 8.0,
            count as f32 / 8.0,
        ],
        8 => {
            if tail {
                [0.25, 0.75, 0.25]
            } else {
                [0.5, 0.5, 0.25]
            }
        }
        9 => rgb(count - 1),
        _ => rgb(if tail { 1 } else { 0 }),
    };
    (c, if case == 4 && tail { 0.75 } else { 0.25 })
}
