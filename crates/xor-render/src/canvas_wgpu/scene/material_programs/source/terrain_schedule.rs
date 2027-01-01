//! 从已证明同源的三层微高度组生成一处动态采样点。输出仍按图的固定层号合成。
use std::fmt::Write;

// 循环版因画面差异被否决。只允许带时间戳的离屏开发实验重放此分支。
fn replay() -> bool {
    cfg!(debug_assertions) && std::env::var("XOR_RENDER_SURFACE_COST").as_deref() == Ok("full")
}

pub(super) fn layers() -> bool {
    replay()
        && matches!(
            std::env::var("XOR_RENDER_TERRAIN_PLAN").as_deref(),
            Ok("layers" | "combined")
        )
}

pub(super) fn append(code: &mut String, mask: u8, weight: u32, args: &str) {
    // 不能按非零层数用连续下标读取，坡面经常只有第一层与第三层。
    // 保留各层独立局部值，避免可变下标数组造成私有内存读写。
    for layer in 0..3 {
        writeln!(code, "var ag_layer{layer}:AgTerrainGroup{mask};").unwrap();
    }
    writeln!(
        code,
        r#"
let ag_base_weights=ag1_n{weight};
let ag_active=ag_base_weights!=vec3<f32>(0.0);
var ag_pending=select(0u,1u,ag_active.x)|select(0u,2u,ag_active.y)|select(0u,4u,ag_active.z);
if ag_observe_layers || !any(ag_base_weights>vec3<f32>(0.0)) {{ag_pending=7u;}}
loop {{
    if ag_pending==0u {{break;}}
    let ag_index=firstTrailingBit(ag_pending);
    ag_pending &= ag_pending-1u;
    let ag_sampled=ag_height_{mask}({args},ag_index);
    switch ag_index {{
        case 0u: {{ag_layer0=ag_sampled;}}
        case 1u: {{ag_layer1=ag_sampled;}}
        default: {{ag_layer2=ag_sampled;}}
    }}
}}"#
    )
    .unwrap();
}

/// 在生成材质程序时确定，片元内不增加策略判断。允许逐项核对投影优化。
#[derive(Clone, Copy, Default)]
pub(super) struct Projection {
    pub rows: bool,
    pub normal_first: bool,
    pub equal_maps: bool,
}

pub(super) fn projection() -> Projection {
    let plan = std::env::var("XOR_RENDER_TERRAIN_PLAN");
    let name = plan.as_deref().unwrap_or_default();
    let full =
        matches!(name, "projection" | "pages" | "static") || (name == "combined" && replay());
    Projection {
        rows: full || name == "rows",
        normal_first: full || name == "normal-first",
        equal_maps: full || name == "equal-maps",
    }
}

/// 一次各向异性足迹内部的相位缓存。不跨轴、层或片元保留，不能复用上次的插值权重。
pub(super) fn phase_cache(code: &mut String, mask: u8) -> bool {
    if !crate::canvas_wgpu::scene::split_light::scheduled_frame() {
        return false;
    }
    writeln!(
        code,
        "struct AgPhase{mask} {{valid:bool,ids:array<vec2i,3>,seed:vec3u,shift:array<vec2f,3>}}"
    )
    .unwrap();
    true
}

pub(super) fn taps(code: &mut String, cached: bool) {
    if cached {
        code.push_str("if !(*cache).valid || any((*cache).ids[0]!=tri.ids[0]) || any((*cache).ids[1]!=tri.ids[1]) || any((*cache).ids[2]!=tri.ids[2]) { (*cache).valid=true; (*cache).ids=tri.ids;\n");
    }
    // ids[1] 和 ids[2] 分别属于下行和上行。ids[0] 随三角翻转选择，
    // 从有符号格号按位得到 u32，负格与跨零格沿用同一个哈希和随机方向。
    code.push_str(
        r#"
let ag_lo=ag_terrain_hash(bitcast<u32>(tri.ids[1].y));
let ag_hi=ag_terrain_hash(bitcast<u32>(tri.ids[2].y));
let ag_row=select(ag_lo,ag_hi,tri.ids[0].y==tri.ids[2].y);
"#,
    );
    for (i, row) in ["ag_row", "ag_lo", "ag_hi"].iter().enumerate() {
        let seed = format!("ag_terrain_hash(bitcast<u32>(tri.ids[{i}].x)+{row})");
        if cached {
            writeln!(code,"(*cache).seed[{i}]={seed}; (*cache).shift[{i}]=ag_terrain_shift((*cache).seed[{i}]);").unwrap();
        } else {
            writeln!(
                code,
                "let tap{i}=ag_terrain_seeded_tap(uv,{seed},origin,border,margin);"
            )
            .unwrap();
        }
    }
    if cached {
        code.push_str("}\n");
        for i in 0..3 {
            writeln!(code,"let tap{i}=ag_terrain_shifted_tap(uv,(*cache).seed[{i}],(*cache).shift[{i}],origin,border,margin);").unwrap();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sparse_layers_keep_authored_slots_and_implicit_fallback() {
        for mask in [13, 14, 15] {
            let mut src=format!("struct AgTerrainGroup{mask} {{s2:vec4f}} fn ag_height_{mask}(p:f32,i:u32)->AgTerrainGroup{mask} {{return AgTerrainGroup{mask}(vec4f(p+f32(i)));}}");
            src.push_str("fn sample_layers(ag1_n4:vec3f,ag_observe_layers:bool)->vec4f{");
            append(&mut src, mask, 4, "1.0");
            src.push_str("return ag_layer0.s2+ag_layer1.s2+ag_layer2.s2;}");
            assert_eq!(src.matches("=ag_height_").count(), 1);
            let module = wgpu::naga::front::wgsl::parse_str(&src)
                .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&src)));
            wgpu::naga::valid::Validator::new(
                wgpu::naga::valid::ValidationFlags::all(),
                wgpu::naga::valid::Capabilities::all(),
            )
            .validate(&module)
            .unwrap();
        }
    }
}
