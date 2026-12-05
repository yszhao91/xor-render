//! 重复纹理来源的真实生产Fragment、有限暂存与稳定帧上传合同。
use super::*;
use crate::production::RenderMaterialAsset;

const STEADY_BYTES: u64 = super::super::parameters::SCENE_PARAMS_SIZE + 48;

#[test]
#[ignore = "真实GPU：128KiB池只上传duplicate末项，材质修订0纹理Copy，末项非法使用fallback"]
fn duplicate_texture_keys_use_only_last_revision_in_production_frames() {
    let (device, queue) = device(false);
    let mut config = super::texture_uploads::config();
    config.upload_staging_budget_bytes = 131072;
    let mut scene = super::texture_uploads::scene();
    scene.objects[0].material.slots = vec!["named".into()];
    let mut final_assets = super::texture_uploads::assets([30, 20, 180, 255], 2, [37, 19]);
    final_assets.materials = vec![RenderMaterialAsset {
        named_parameters: Default::default(),
        program: None,
        key: "named".into(),
        revision: 1,
        label: "命名材质".into(),
        surface: scene.objects[0].material.inline_surface.clone(),
        textures: scene.objects[0].material.inline_textures.clone(),
    }];
    let mut duplicates = final_assets.clone();
    let obsolete = super::texture_uploads::assets([180, 30, 20, 255], 1, [257, 257]);
    duplicates.textures.insert(0, obsolete.textures[0].clone());
    let mut renderer = WgpuCanvasRenderer::with_config(&device, FORMAT, 1, config);
    renderer.set_scene(&scene);
    renderer.set_assets(&duplicates);
    let first = pixels(&mut renderer, &device, &queue);
    assert_eq!(
        first,
        super::texture_uploads::reference(&final_assets, &device, &queue)
    );
    assert_eq!(renderer.diagnostics().resident_textures, 1);
    assert_frame_bytes(&renderer, 256 * 19);
    assert!(renderer.diagnostics().frame_staging_capacity_bytes <= 131072);
    super::image::save("texture-duplicate-last-valid", "rgba", &first);

    let stable = pixels(&mut renderer, &device, &queue);
    assert_eq!(stable, first);
    assert_steady(&renderer);
    // 相同duplicate纹理快照，仅修改实际被对象绑定的材质资产修订和显示名。
    duplicates.materials[0].revision += 1;
    duplicates.materials[0].label = "材质修订后的显示名".into();
    assert!(renderer.set_assets(&duplicates));
    let edited = pixels(&mut renderer, &device, &queue);
    assert_eq!(edited, first);
    assert_steady(&renderer);
    assert!(renderer.diagnostics().material_bind_groups_created > 0);
    final_assets.materials.clone_from(&duplicates.materials);
    assert_eq!(
        edited,
        super::texture_uploads::reference(&final_assets, &device, &queue)
    );
    super::image::save("texture-duplicate-material-only", "rgba", &edited);

    // 末项无效时，大图和此前有效的小图都不能进入GPU上传计划。
    let mut invalid = final_assets.textures[0].clone();
    invalid.revision = 3;
    invalid.mips.clear();
    duplicates.textures.push(invalid.clone());
    assert!(renderer.set_assets(&duplicates));
    let missing = pixels(&mut renderer, &device, &queue);
    let mut final_invalid = final_assets.clone();
    final_invalid.textures = vec![invalid];
    assert_eq!(
        missing,
        super::texture_uploads::reference(&final_invalid, &device, &queue)
    );
    assert_ne!(missing, first, "末项非法必须实际切换生产Fragment回退采样");
    assert_eq!(renderer.diagnostics().resident_textures, 0);
    assert_frame_bytes(&renderer, 0);
    assert!(renderer
        .diagnostics()
        .capabilities
        .degradations
        .iter()
        .any(|entry| entry.starts_with("纹理资产验证失败：1 个")));
    super::image::save("texture-duplicate-last-invalid", "rgba", &missing);
    assert_eq!(pixels(&mut renderer, &device, &queue), missing);
    assert_steady(&renderer);

    // 删除非法末项后，最终有效修订恢复，不信任被删除缓存的旧revision。
    duplicates.textures.pop();
    assert!(renderer.set_assets(&duplicates));
    let restored = pixels(&mut renderer, &device, &queue);
    assert_eq!(restored, edited);
    assert_frame_bytes(&renderer, 256 * 19);
    assert_eq!(renderer.diagnostics().resident_textures, 1);
    super::image::save("texture-duplicate-restored", "rgba", &restored);
}

fn pixels(
    renderer: &mut WgpuCanvasRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) -> Vec<u8> {
    super::image::pixels(&render_frame(renderer, device, queue), device, queue)
}

fn assert_frame_bytes(renderer: &WgpuCanvasRenderer, texture_bytes: u64) {
    let stats = renderer.diagnostics();
    // 属性路径参数通过创建时映射初始化，不能把这80B误算作本帧暂存Copy。
    let mapped_material_bytes = if renderer.scene.pipelines.storage_instances {
        0
    } else {
        stats.uploaded_material_parameter_bytes
    };
    assert_eq!(
        stats.frame_upload_bytes,
        STEADY_BYTES + stats.scene_upload_bytes() - mapped_material_bytes + texture_bytes,
        "纹理Copy必须逐帧等于最终修订的padded行字节，废弃版本为0B"
    );
}

fn assert_steady(renderer: &WgpuCanvasRenderer) {
    assert_frame_bytes(renderer, 0);
    let stats = renderer.diagnostics();
    let mapped_material_bytes = if renderer.scene.pipelines.storage_instances {
        0
    } else {
        stats.uploaded_material_parameter_bytes
    };
    assert_eq!(stats.scene_upload_bytes(), mapped_material_bytes);
    assert_eq!(renderer.diagnostics().frame_upload_bytes, STEADY_BYTES);
    assert_eq!(renderer.diagnostics().frame_upload_copy_commands, 2);
}
