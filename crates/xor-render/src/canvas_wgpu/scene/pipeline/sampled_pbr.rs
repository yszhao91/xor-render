//! 内置PBR按模式插值UV或完整表面，沿用原材质的采样、着色与裁切函数。
use crate::production::SceneMsaaMode;

pub(in crate::canvas_wgpu::scene) fn source(
    device: &wgpu::Device,
    source: &str,
    mode: SceneMsaaMode,
) -> String {
    let mut source = super::finalize_surface_source(device, source);
    if mode.uses_sample_shading() {
        sample_surface_varyings(&mut source, mode == SceneMsaaMode::Msaa4xSampleShading);
    }
    source
}

fn sample_surface_varyings(source: &mut String, full_surface: bool) {
    // 顶点输入、阴影及调试输出也会声明 UV。只修改主表面的跨阶段接口。
    let start = source
        .find("struct SceneOutput {")
        .expect("缺少内置 PBR 表面接口");
    let end = start + source[start..].find('}').expect("表面接口未闭合");
    let mut fields = source[start..end].to_owned();
    // 完整表面必须在同一采样位置计算view/N/T/B，避免UV逐样本而高光仍重复像素中心。
    // 整数材质身份和光照层保持flat；不改顶点输入、阴影或其它输出的ABI。
    let locations: &[u32] = if full_surface {
        &[0, 1, 2, 3, 4, 6]
    } else {
        &[2]
    };
    for location in locations {
        let tag = format!("@location({location}) ");
        assert_eq!(fields.matches(&tag).count(), 1, "缺少唯一的内置PBR插值字段");
        fields = fields.replace(&tag, &format!("{tag}@interpolate(perspective, sample) "));
    }
    source.replace_range(start..end, &fields);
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
            sample_surface_varyings(&mut sampled, false);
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
    #[test]
    fn full_sample_shading_keeps_float_attributes_coherent_and_integer_ids_flat() {
        for storage in [false, true] {
            let mut source = super::super::source::shader_source(storage);
            sample_surface_varyings(&mut source, true);
            let module = naga::front::wgsl::parse_str(&source).unwrap();
            naga::valid::Validator::new(
                naga::valid::ValidationFlags::all(),
                naga::valid::Capabilities::all(),
            )
            .validate(&module)
            .unwrap();
            let (_, ty) = module
                .types
                .iter()
                .find(|(_, ty)| ty.name.as_deref() == Some("SceneOutput"))
                .unwrap();
            let naga::TypeInner::Struct { members, .. } = &ty.inner else {
                panic!("缺少表面接口")
            };
            for member in members {
                if let Some(naga::Binding::Location {
                    location,
                    interpolation,
                    sampling,
                    ..
                }) = member.binding
                {
                    if [0, 1, 2, 3, 4, 6].contains(&location) {
                        assert_eq!(
                            sampling,
                            Some(naga::Sampling::Sample),
                            "{:?}必须与UV在同一样本处插值",
                            member.name
                        );
                    } else {
                        assert_eq!(
                            interpolation,
                            Some(naga::Interpolation::Flat),
                            "身份/层必须保真"
                        );
                    }
                }
            }
        }
    }
}
