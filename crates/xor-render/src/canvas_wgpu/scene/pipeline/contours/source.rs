//! 在基础族最终组合后装配专用轮廓入口；普通Game/图材质源字节不变。
use super::super::ScenePipelines;

pub(super) fn create(device: &wgpu::Device, p: &ScenePipelines) -> wgpu::ShaderModule {
    let source = &p.contours.base_source;
    device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("Xor certified author-contour Surface source"),
        source: wgpu::ShaderSource::Wgsl(decorate(source).into()),
    })
}

/// 只作用于本能力专用module。精确接点缺失必须硬失败，不能发布假轮廓PSO。
pub(super) fn decorate(source: &str) -> String {
    let mut source = source.replace("\r\n", "\n");
    let start = source
        .find("struct SceneOutput {")
        .expect("轮廓须沿原Surface输出");
    let close = start + source[start..].find('}').expect("Surface输出声明闭合");
    source.insert_str(
        close,
        "    @location(10) @interpolate(linear) author_barycentric:vec3<f32>,\n",
    );
    // AlphaCoverage可按原能力增加独立字段；给同一最终类型所有构造补零。
    let mut cursor = 0;
    while let Some(relative) = source[cursor..].find("SceneOutput(") {
        let begin = cursor + relative + "SceneOutput".len();
        let end = matching(&source, begin, '(', ')');
        source.insert_str(end, ",vec3<f32>(0.0)");
        cursor = end + ",vec3<f32>(0.0)".len() + 1;
    }
    let vertex = "fn vs_scene(input: SceneInput) -> SceneOutput {\n    return scene_vertex(input, input.instance_slot);\n}";
    assert_eq!(
        source.matches(vertex).count(),
        1,
        "必须复用原真实Surface位置函数"
    );
    let contour_vertex = r#"fn vs_scene(input: SceneInput, @builtin(vertex_index) corner: u32) -> SceneOutput {
    var output = scene_vertex(input, input.instance_slot);
    output.author_barycentric[corner % 3u] = 1.0;
    return output;
}"#;
    source = source.replace(vertex, contour_vertex);
    // 将原片元入口变为普通着色函数，保留所有早退及 discard；轮廓导数在分支之前计算。
    let entry = "@fragment\nfn fs_scene(input: SceneOutput, @builtin(front_facing) front: bool) -> @location(0) vec4<f32>";
    assert_eq!(
        source.matches(entry).count(),
        1,
        "需要唯一的基础 PBR 片元入口"
    );
    source = source.replace(
        entry,
        "fn shade_contour_surface(input: SceneOutput, front: bool) -> vec4<f32>",
    );
    source.push_str(include_str!("surface.wgsl"));
    source
}

fn matching(source: &str, start: usize, open: char, close: char) -> usize {
    let mut depth = 0;
    for (offset, ch) in source[start..].char_indices() {
        if ch == open {
            depth += 1;
        } else if ch == close {
            depth -= 1;
            if depth == 0 {
                return start + offset;
            }
        }
    }
    panic!("原Surface组合源括号未闭合")
}

#[cfg(test)]
mod tests;
