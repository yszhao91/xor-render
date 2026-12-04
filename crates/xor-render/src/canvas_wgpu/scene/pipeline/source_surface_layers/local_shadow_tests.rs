//! 真Main局部影lookup ABI和与新增表面层/AO的共同源码；不冒充真实设备图像。
use super::compose;
use crate::production::SpecularAaMode;
use wgpu::naga::{self, TypeInner};
#[test]
fn e82_actual_main_local_shadow_sources_share_source_index_and_view_lookup_abi() {
    for storage in [false, true] {
        for full in [false, true] {
            for (family, layers, ao, csm) in [(0, false, false, false), (7, true, true, true)] {
                let source = compose(
                    storage,
                    full,
                    csm,
                    SpecularAaMode::GeometricAndTexture,
                    family,
                    layers,
                    ao,
                    true,
                );
                let module = naga::front::wgsl::parse_str(&source)
                    .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&source)));
                naga::valid::Validator::new(
                    naga::valid::ValidationFlags::all(),
                    naga::valid::Capabilities::all(),
                )
                .validate(&module)
                .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&source)));
                let ty = module
                    .types
                    .iter()
                    .find(|(_, t)| t.name.as_deref() == Some("LocalShadowLookup"))
                    .unwrap()
                    .1;
                let TypeInner::Struct { span, members } = &ty.inner else {
                    panic!("真实lookup结构")
                };
                assert_eq!(*span, 3344);
                assert_eq!(
                    members.iter().map(|m| m.offset).collect::<Vec<_>>(),
                    [0, 3072, 3200, 3328]
                );
                for binding in [11, 12] {
                    assert!(module.global_variables.iter().any(
                        |(_, g)| g.binding == Some(naga::ResourceBinding { group: 2, binding })
                    ));
                }
                assert!(source.contains("*local_shadow_visibility(i,input.world_position,normal)"));
                if storage {
                    assert!(
                        source.contains(
                            "*local_shadow_visibility(index,input.world_position,normal)"
                        )
                    );
                }
                assert_eq!(
                    source.matches("fn local_shadow_visibility(").count(),
                    1,
                    "只能有唯一实际lookup消费入口"
                );
            }
            let old = compose(
                storage,
                full,
                false,
                SpecularAaMode::Disabled,
                0,
                false,
                false,
                false,
            );
            assert!(!old.contains("var local_shadow_depth"));
            assert_eq!(old.matches("fn local_shadow_visibility(").count(), 1);
        }
    }
}
