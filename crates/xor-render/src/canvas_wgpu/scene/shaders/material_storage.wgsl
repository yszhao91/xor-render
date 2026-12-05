// 对象表ABI v5：兼容资源组共享材质参数ABI4，每个绘制项通过flat索引选择数值。
@group(1) @binding(0)
var<storage, read> material_parameters: array<MaterialParams>;

// 边线只校验槽位，不读取PBR/发光数值；与表面和Alpha阴影共用有效性合同。
fn material_slot_valid(slot: u32) -> bool { return slot < arrayLength(&material_parameters); }

fn load_material(input: SceneOutput) -> MaterialParams { return load_material_slot(input.material_slot); }

fn load_material_slot(slot: u32) -> MaterialParams {
    if !material_slot_valid(slot) {
        discard;
        // DX12 FXC 要求 discard 路径仍具有返回值。
        return MaterialParams(vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0, 0.0, 1.0, 0.0),vec4<f32>(1.0),vec4<f32>(1.5,0.0,0.0,0.0),vec4<f32>(0.0),vec4<f32>(1.0,1.0,1.0,0.0),vec4<f32>(0.0,1.0,0.0,0.0),vec4<f32>(0.0),vec4<f32>(0.0),vec4<u32>(0u),vec4<u32>(0u));
    }
    return material_parameters[slot];
}
