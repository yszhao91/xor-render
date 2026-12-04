//! 操作身份、符号与类型桩共享同一有限目录，不能把数值mode变成隐式动态分发。
use super::{NativeWgslTextureOperation as Op, SLOTS, Slot};
pub(super) const OPERATIONS: [Op; 5] = [
    Op::SampleGrad,
    Op::SampleLod,
    Op::LoadChecked,
    Op::Size,
    Op::Levels,
];

pub(super) fn prefix(operation: Op) -> &'static str {
    match operation {
        Op::SampleGrad => "xsl_sample_",
        Op::SampleLod => "xsl_sample_lod_",
        Op::LoadChecked => "xsl_load_checked_",
        Op::Size => "xsl_texture_size_",
        Op::Levels => "xsl_texture_levels_",
    }
}
pub(in crate::native_wgsl) fn symbol(slot: Slot, operation: Op) -> String {
    format!("{}{}", prefix(operation), slot.ordinal())
}
pub(crate) fn identify(name: &str) -> Option<(Slot, Op)> {
    OPERATIONS.into_iter().find_map(|operation| {
        let suffix = name.strip_prefix(prefix(operation))?;
        let ordinal = suffix.parse::<usize>().ok()?;
        let slot = *SLOTS.get(ordinal)?;
        (suffix == ordinal.to_string()).then_some((slot, operation))
    })
}
pub(in crate::native_wgsl) fn source() -> String {
    let mut source = String::new();
    for slot in SLOTS {
        for operation in OPERATIONS {
            let signature = match operation {
                Op::SampleGrad => {
                    "input:XorSurfaceInput,uv:vec2<f32>,dx:vec2<f32>,dy:vec2<f32>,custom:u32)->vec4<f32>{return vec4<f32>(0.0);}"
                }
                Op::SampleLod => {
                    "input:XorSurfaceInput,uv:vec2<f32>,lod:f32,custom:u32)->vec4<f32>{return vec4<f32>(0.0);}"
                }
                Op::LoadChecked => {
                    "coord:vec2<i32>,level:i32)->XorTextureLoad{return XorTextureLoad(vec4<f32>(0.0),false);}"
                }
                Op::Size => "level:i32)->vec2<u32>{return vec2<u32>(0u);}",
                Op::Levels => ")->u32{return 0u;}",
            };
            source.push_str(&format!("\nfn {}({signature}\n", symbol(slot, operation)));
        }
    }
    source
}
