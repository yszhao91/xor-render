// 属性降级仍按完整材质分组，每组以一个 Uniform 提供相同数值合同。
@group(1) @binding(0)
var<uniform> material_parameters: MaterialParams;

// 属性入口每组只有当前Uniform，逻辑记录的材质槽固定为零。
fn material_slot_valid(_slot: u32) -> bool { return true; }

fn load_material(_input: SceneOutput) -> MaterialParams {
    return load_material_slot(0u);
}
fn load_material_slot(_slot: u32) -> MaterialParams { return material_parameters; }
