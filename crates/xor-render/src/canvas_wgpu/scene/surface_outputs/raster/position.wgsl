
// 只有内建不透明风动批次可达。按原实例身份、图层与风配方计算相机裁剪位置。
// 直接在入口读取 instance_index，保留非零 first_instance 的后端补偿。
const culled_position = vec4<f32>(2.0, 2.0, 2.0, 1.0);
fn camera_wind_position(position: vec3<f32>, draw: u32) -> vec4<f32> {
    let instance = load_instance(SceneInput(), draw);
    if instance.valid == 0u || !main_visible(instance.layers, instance.shadow_flags, scene.light_counts.z) {
        return culled_position;
    }
    let model = model_matrix(instance);
    return scene_position(model, wind_current_position(position, model), scene.view_projection).clip;
}

@vertex fn vs_position(@location(0) position: vec3<f32>, @builtin(instance_index) slot: u32)
    -> @invariant @builtin(position) vec4<f32> {
    return camera_wind_position(position, slot);
}

@vertex fn vs_position_visible(@location(0) position: vec3<f32>, @builtin(instance_index) slot: u32)
    -> @invariant @builtin(position) vec4<f32> {
    let count = arrayLength(&visible_draw_refs);
    if slot >= count || visible_base.x >= count - slot { return culled_position; }
    return camera_wind_position(position, visible_draw_refs[visible_base.x + slot]);
}

// 同一渲染通道保留全部颜色附件且禁止写入，不读取 UV、材质表、运动历史或灯表。
@fragment fn fs_wind_depth() -> SurfaceValues { return SurfaceValues(); }
