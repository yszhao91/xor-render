//! 原公开Surface绑定域合同按职责搬入小叶，断言与业务路径不变。
use super::tests::{ids, view};
use super::*;
use crate::production::{
    EnvironmentGraphState, MeshLodGraphState, OcclusionGraphState, ProductionPass,
};
use crate::{production::ProductionRendererConfig, AccessMode};
#[test]
fn surface_declares_all_bound_input_domains_without_inventing_allocations_or_capacities() {
    let all = CanvasAuxiliaryOutputs {
        depth: true,
        normal_roughness: true,
        object_id: true,
        motion_vectors: false,
    };
    for usage in [
        AuxiliaryGraphBufferUsage::Storage,
        AuxiliaryGraphBufferUsage::Vertex,
    ] {
        let config = ProductionRendererConfig {
            gpu_visibility: usage == AuxiliaryGraphBufferUsage::Storage,
            ..Default::default()
        };
        let source_ids = AuxiliaryGraphBuffer { usage, ..ids() };
        let layout = AuxiliaryGraphLayout::new(vec![view(0, 1, all)], Some(source_ids)).unwrap();
        let (graph, mapped) = super::super::assembly::scene::build_with_auxiliary_resources(
            config,
            EnvironmentGraphState::Legacy,
            None,
            OcclusionGraphState::Disabled,
            MeshLodGraphState::Disabled,
            &[],
            &[],
            &Default::default(),
            &Default::default(),
            &Default::default(),
            &Default::default(),
            &layout,
        );
        let producer = graph
            .get_pass(
                mapped
                    .iter()
                    .find(|(_, pass)| *pass == ProductionPass::ScreenSurface)
                    .unwrap()
                    .0,
            )
            .unwrap();
        // 姿态、外观、对象资格、参数及投影缺任何一个，都可能与主图不同或漏依赖。
        // Attributes打包在原实例属性中；语义域不能伪造六个独立收费owner。
        for name in [
            "surface_scene_instance_transforms",
            "surface_scene_instance_appearances",
            "surface_draw_object_refs",
            "surface_object_metadata",
            "surface_material_parameters",
            "surface_view_uniforms",
        ] {
            let resource = graph
                .resources()
                .find(|resource| resource.name == name)
                .unwrap();
            assert!(
                producer.inputs.contains(&(resource.id, AccessMode::Read)),
                "{name}"
            );
            assert_eq!(resource.resource_type, crate::ResourceType::Buffer);
            assert!(!resource.transient);
            assert_eq!(resource.size, None);
        }
        let identity = graph
            .resources()
            .find(|resource| {
                resource.name
                    == format!("surface_source_ids_{}_{usage:?}", source_ids.allocation_id)
            })
            .unwrap();
        assert!(producer.inputs.contains(&(identity.id, AccessMode::Read)));
        assert_eq!(identity.size, Some(source_ids.logical_bytes));
        graph.topological_sort().unwrap();
    }
}
