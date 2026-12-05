//! 无设备恢复布局合同：空基线容量也验证，不借此前已扩容实例缓冲。
use super::*;
use crate::canvas_wgpu::scene::mesh::SceneInstance;

fn budget() -> crate::canvas_wgpu::resource_budget::ResourceBudget {
    crate::canvas_wgpu::resource_budget::ResourceBudget::with_initial(u64::MAX, 0).0
}

fn mesh(count: usize) -> SceneMesh {
    SceneMesh {
        instances: vec![SceneInstance::new(rcmg_core::Mat4::IDENTITY, [1.0; 4]); count],
        ..Default::default()
    }
}

#[test]
fn attributes_seed_and_every_nonempty_record_are_admitted_from_144_bytes() {
    let scene = CanvasSceneSnapshot::default();
    let bounds = SceneBounds::default();
    let mut limits = wgpu::Limits {
        max_buffer_size: 127,
        ..Default::default()
    };
    assert!(matches!(
        InstanceBuffers::plan_initial(&limits, false, false, &scene, &mesh(0), &bounds, &budget()),
        Err(CanvasRenderError::SceneBufferCapacityExceeded {
            required_bytes: 144,
            max_bytes: 127,
            ..
        })
    ));
    limits.max_buffer_size = 450;
    let empty =
        InstanceBuffers::plan_initial(&limits, false, false, &scene, &mesh(0), &bounds, &budget())
            .unwrap();
    assert_eq!(empty.staging_bytes().unwrap(), 0);
    let one =
        InstanceBuffers::plan_initial(&limits, false, false, &scene, &mesh(1), &bounds, &budget())
            .unwrap();
    let InstanceBufferPlan::Attributes(one) = one else {
        panic!("非空属性必须完整计划")
    };
    let one = one.upload.expect("非空属性必须完整上传计划");
    assert_eq!(one.required, 144);
    assert_eq!(one.new_capacity, None);
    let three =
        InstanceBuffers::plan_initial(&limits, false, false, &scene, &mesh(3), &bounds, &budget())
            .unwrap();
    assert_eq!(three.staging_bytes().unwrap(), 440);
    let InstanceBufferPlan::Attributes(three) = three else {
        panic!("完整属性计划")
    };
    let three = three.upload.expect("完整属性上传计划");
    assert_eq!(three.required, 432);
    assert_eq!(
        three.new_capacity,
        Some(450),
        "next-power-of-two按非2幂设备上限夹紧"
    );
    assert!(
        InstanceBuffers::plan_initial(&limits, false, false, &scene, &mesh(4), &bounds, &budget())
            .is_err()
    );
}

#[test]
fn empty_storage_still_rejects_seed_descriptor_outside_buffer_or_binding_limit() {
    let scene = CanvasSceneSnapshot::default();
    let bounds = SceneBounds::default();
    let mesh = SceneMesh::default();
    for binding in [false, true] {
        let limits = if binding {
            wgpu::Limits {
                max_storage_buffer_binding_size: 111,
                ..Default::default()
            }
        } else {
            wgpu::Limits {
                max_buffer_size: 111,
                ..Default::default()
            }
        };
        assert!(matches!(
            InstanceBuffers::plan_initial(&limits, true, true, &scene, &mesh, &bounds, &budget()),
            Err(CanvasRenderError::SceneBufferCapacityExceeded {
                required_bytes: 112,
                max_bytes: 108,
                ..
            })
        ));
    }
    let plan = InstanceBuffers::plan_initial(
        &wgpu::Limits::default(),
        true,
        true,
        &scene,
        &mesh,
        &bounds,
        &budget(),
    )
    .unwrap();
    assert_eq!(
        plan.staging_bytes().unwrap(),
        0,
        "没有有效行不会伪造暂存上传"
    );
}

#[test]
fn attribute_padding_overflow_is_structured_before_any_upload() {
    let plan = InstanceBufferPlan::Attributes(
        super::super::budget::AttributeBufferPlan::admit(
            Some(super::super::super::resources::buffers::BufferUploadPlan {
                required: u64::MAX,
                new_capacity: None,
            }),
            &budget(),
            false,
        )
        .unwrap(),
    );
    assert!(matches!(
        plan.staging_bytes(),
        Err(CanvasRenderError::SceneBufferCapacityExceeded {
            resource: "场景上传暂存算术",
            ..
        })
    ));
}
