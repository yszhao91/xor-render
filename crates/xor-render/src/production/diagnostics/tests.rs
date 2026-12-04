use super::*;

#[test]
fn scene_resource_queries_distinguish_stable_and_upload_frames() {
    let stable = ProductionFrameDiagnostics::default();
    assert_eq!(stable.scene_upload_bytes(), 0);
    assert!(!stable.has_scene_resource_updates());

    let upload = ProductionFrameDiagnostics {
        scene_mesh_rebuilt: true,
        uploaded_vertex_bytes: 128,
        uploaded_index_bytes: 32,
        uploaded_instance_bytes: 256,
        uploaded_material_parameter_bytes: 64,
        scene_buffer_reallocations: 1,
        ..ProductionFrameDiagnostics::default()
    };
    assert_eq!(upload.scene_upload_bytes(), 480);
    assert!(upload.has_scene_resource_updates());
}

#[test]
fn local_light_rows_count_as_scene_upload_and_legacy_reports_default_to_zero() {
    let mut frame = ProductionFrameDiagnostics::default();
    frame.local_lighting.uploaded_light_bytes = 64;
    assert_eq!(frame.scene_upload_bytes(), 64);
    assert!(frame.has_scene_resource_updates());
    let mut legacy = serde_json::to_value(&frame).unwrap();
    legacy.as_object_mut().unwrap().remove("scene_programs");
    legacy.as_object_mut().unwrap().remove("local_lighting");
    legacy
        .as_object_mut()
        .unwrap()
        .remove("frame_target_memory");
    legacy
        .as_object_mut()
        .unwrap()
        .remove("resident_texture_memory");
    legacy
        .as_object_mut()
        .unwrap()
        .remove("geometry_buffer_memory");
    let restored: ProductionFrameDiagnostics = serde_json::from_value(legacy).unwrap();
    assert!(
        !restored.scene_programs.recorded,
        "旧报告不能冒充已测的零创建帧"
    );
    assert_eq!(
        restored.local_lighting,
        super::super::LocalLightingDiagnostics::default()
    );
    assert_eq!(restored.scene_upload_bytes(), 0);
    assert_eq!(
        restored.frame_target_memory,
        super::super::FrameTargetMemory::default()
    );
    assert_eq!(
        restored.resident_texture_memory,
        super::super::ResidentTextureMemory::default()
    );
    assert_eq!(
        restored.geometry_buffer_memory,
        super::super::GeometryBufferMemory::default()
    );
}
