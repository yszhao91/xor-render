//! 仅将具有完整输入合同的材质延后。覆盖和接收面偏移依赖原始梯度，须在光栅阶段完成。
use super::super::cloud_volume;

const FIELDS: &str = "struct SurfaceValues { @location(6) surface_color:vec4<f32>, @location(7) surface_response:vec4<f32>,";
const LIGHT: &str = include_str!("../shaders/scene_surface.wgsl");

/// 原始模板的直接光接收规则保留层掩码、正背面及薄片。接收面 PCF 仍取原三角形梯度。
pub(in crate::canvas_wgpu::scene) fn producer(src: String) -> String {
    let src = src.replace("struct SurfaceValues {", FIELDS);
    if !src.contains("// XOR_SPLIT_LIGHT") {
        return src;
    }
    let gate = &LIGHT[LIGHT
        .find("    if (input.interaction_lighting.y &")
        .unwrap()
        ..LIGHT
            .find("            if receiver_visibility!=0.0")
            .unwrap()];
    let direct =
        format!("{gate}            shadow_weight = receiver_visibility;\n        }}\n    }}");
    let entry = "var lit = indirect_environment(";
    let emit = include_str!("visible_write.wgsl").replace("// XOR_DIRECT_WEIGHT", &direct);
    // 同一模块还包含前向入口。只在表面函数的深度标记之后插入，不能匹配前向的同名局部变量。
    let (head, body) = src
        .split_once("let hit_depth=")
        .expect("仅完整表面包含深度标记");
    assert!(head.contains("@fragment fn fs_surface("));
    let (before, lighting) = body.split_once(entry).expect("表面入口必须包含光照回退");
    format!(
        "{head}result.surface_response.w=-1.0; let hit_depth={before}{emit}\n    {entry}{lighting}"
    )
}

/// 从同一生产光照库构造全屏入口，保留天空传递、光照层、雨幕及 HDR 单位。
pub(in crate::canvas_wgpu::scene) fn receiver(source: &str, limits: &wgpu::Limits) -> String {
    let indirect = &LIGHT[LIGHT.find("var lit = indirect_environment(").unwrap()
        ..LIGHT.find("    lit += emissive;").unwrap()];
    let shader = include_str!("visible_read.wgsl").replace("// XOR_INDIRECT", indirect);
    let mut all = format!("{source}\n{shader}");
    if !source.contains("fn sun_grid_direct(") {
        all.push_str("\n// XOR_SUN_GRID\n");
        all = cloud_volume::solar_receiver(all, limits);
    }
    all
}
