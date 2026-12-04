// Reverse-Z最近覆盖取max；保留合法far=0数值，不从它猜测对象覆盖。
struct GlassView{rect:vec4<u32>,extent_mips_flags:vec4<u32>};
@group(0) @binding(0) var source:DEPTH_TYPE;
@group(0) @binding(1) var<uniform> view:GlassView;
@fragment fn fs_main(@builtin(position) position:vec4<f32>)->@location(0) f32{
    let p=vec2<i32>(position.xy)+vec2<i32>(view.rect.xy);
    DEPTH_LOAD
}
