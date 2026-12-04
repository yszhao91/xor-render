//! 内置 PBR 主图可在真实硬件样本处插值纹理坐标，沿用原材质的采样与裁切函数。
use crate::production::SceneMsaaMode;

pub(in crate::canvas_wgpu::scene) fn source(
    device: &wgpu::Device,
    source: &str,
    mode: SceneMsaaMode,
) -> String {
    let mut source = super::finalize_surface_source(device, source);
    if mode == SceneMsaaMode::Msaa4xSampledPbr {
        sample_surface_uv(&mut source);
    }
    source
}

fn sample_surface_uv(source: &mut String) {
    // 顶点输入、阴影及调试输出也会声明 UV。只修改主表面的跨阶段接口。
    let start = source
        .find("struct SceneOutput {")
        .expect("缺少内置 PBR 表面接口");
    let (fields, _) = source[start..].split_once('}').expect("表面接口未闭合");
    let location = "@location(2) ";
    let uv = fields.find("@location(2) uv:").expect("缺少表面纹理坐标");
    source.insert_str(
        start + uv + location.len(),
        "@interpolate(perspective, sample) ",
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use wgpu::naga;

    #[test]
    fn sample_frequency_is_limited_to_the_surface_uv_varying() {
        for storage in [false, true] {
            let original = super::super::source::shader_source(storage);
            let mut sampled = original.clone();
            sample_surface_uv(&mut sampled);
            let qualifier = "@interpolate(perspective, sample) ";
            assert_eq!(sampled.matches(qualifier).count(), 1);
            assert_eq!(sampled.replace(qualifier, ""), original);
            let module = naga::front::wgsl::parse_str(&sampled).unwrap();
            let (_, interface) = module
                .types
                .iter()
                .find(|(_, ty)| ty.name.as_deref() == Some("SceneOutput"))
                .unwrap();
            let naga::TypeInner::Struct { members, .. } = &interface.inner else {
                panic!("缺少主表面结构")
            };
            let uv = members
                .iter()
                .find(|field| field.name.as_deref() == Some("uv"))
                .unwrap();
            assert!(matches!(
                uv.binding,
                Some(naga::Binding::Location {
                    sampling: Some(naga::Sampling::Sample),
                    ..
                })
            ));
        }
    }
}
