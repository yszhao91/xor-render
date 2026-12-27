//! 仅将具有完整输入合同的材质延后。覆盖和接收面偏移依赖原始梯度，须在光栅阶段完成。
use super::super::cloud_volume;

const FIELDS: &str = "struct SurfaceValues { @location(6) surface_color:vec4<f32>, @location(7) surface_response:vec4<f32>,";
const LIGHT: &str = include_str!("../shaders/scene_surface.wgsl");

/// 原始模板的直接光接收规则保留层掩码、正背面及薄片。接收面 PCF 仍取原三角形梯度。
pub(in crate::canvas_wgpu::scene) fn producer(
    src: String,
    final_receiver: bool,
    late: bool,
) -> String {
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
    // 只在原光照层、正背面和薄片判定全部通过时搬运接收法线，保留三角形导数。
    let gate = if final_receiver {
        let (prefix, sample) = gate
            .split_once("            let receiver_visibility =")
            .unwrap();
        format!(
            "{prefix}{}\n            let receiver_visibility ={sample}",
            include_str!("final_shadow.wgsl").replace(
                "// XOR_LATE_WRITE",
                if late {
                    include_str!("late_write.wgsl")
                } else {
                    ""
                }
            )
        )
    } else {
        gate.to_owned()
    };
    let direct =
        format!("{gate}            shadow_weight = receiver_visibility;\n        }}\n    }}");
    let entry = "var lit = indirect_environment(";
    let emit = if final_receiver {
        include_str!("final_write.wgsl")
    } else {
        include_str!("visible_write.wgsl")
    }
    .replace("// XOR_DIRECT_WEIGHT", &direct);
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
pub(in crate::canvas_wgpu::scene) fn receiver(
    source: &str,
    limits: &wgpu::Limits,
    final_receiver: bool,
    late: bool,
) -> String {
    let indirect = &LIGHT[LIGHT.find("var lit = indirect_environment(").unwrap()
        ..LIGHT.find("    lit += emissive;").unwrap()];
    let shader = include_str!("visible_read.wgsl").replace("// XOR_INDIRECT", indirect);
    let shader = if final_receiver {
        // 复用同一间接光、太阳、云层和输出核。只有响应解码和阴影的求值位置不同。
        let (header, body) = shader.split_once("    let metallic=color.w;").unwrap();
        let (_, lighting) = body.split_once("    ground_exposure=shelter.x;").unwrap();
        let lighting = lighting
            .replace("response.x", "visibility")
            .replace("response.w", "thin");
        let decode = include_str!("final_read.wgsl").replace(
            "// XOR_LATE_READ",
            if late {
                include_str!("late_read.wgsl")
            } else {
                ""
            },
        );
        format!("{header}{decode}{lighting}")
    } else {
        shader
    };
    let mut all = format!("{source}\n{shader}");
    if !source.contains("fn sun_grid_direct(") {
        all.push_str("\n// XOR_SUN_GRID\n");
        all = cloud_volume::solar_receiver(all, limits);
    }
    if late {
        return share_sun(all);
    }
    all
}

/// 相同接收位置的直射光与间接光读取同一组四个纹素，两个通道的积分与回退仍独立。
pub(super) fn share_sun(all: String) -> String {
    all.replace("// XOR_SUN_SHARED", include_str!("shared_sun.wgsl"))
        .replace(
            "let a=sun_grid_value(at,lane);",
            "sun_prefetch(at); let a=sun_grid_value(at,lane);",
        )
        .replace("let v=textureLoad(sun_grid,p,0);", "let v=sun_cached(p);")
}
