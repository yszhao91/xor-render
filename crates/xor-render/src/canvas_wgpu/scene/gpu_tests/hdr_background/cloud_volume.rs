//! 合成体，不在仓库引入任何第三方内容。真实天空与地物、预算回滚和旧帧保活同测。
use super::*;
use crate::canvas_scene::{
    CanvasAtmosphere, CanvasLightKind, CanvasSceneLight, CanvasSceneObject, CanvasSceneShape,
};
use crate::production::{RenderTextureAsset, RenderTextureMip};
mod filtering;
mod ground_channels;
mod solar_transport;
const KEY: &str = "synthetic-cloud-atlas";
fn assets(revision: u64, mut voxel: impl FnMut(u32, u32, u32) -> [u8; 4]) -> RenderAssetSnapshot {
    let mut data = vec![0u8; 131_072];
    for z in 0..32 {
        for y in 0..32 {
            for x in 0..32 {
                let offset = 4 * ((x + 32 * (z % 8)) + (y + 32 * (z / 8)) * 256) as usize;
                data[offset..offset + 4].copy_from_slice(&voxel(x, y, z));
            }
        }
    }
    RenderAssetSnapshot {
        textures: vec![RenderTextureAsset {
            key: KEY.into(),
            revision,
            srgb: false,
            mip_provenance: Some(
                xor_asset::TextureMipProvenance::for_recipe(
                    xor_asset::TextureMipRecipe::LinearData,
                )
                .unwrap(),
            ),
            cooked_bc7: None,
            mips: vec![RenderTextureMip {
                width: 256,
                height: 128,
                rgba8: data.into(),
            }],
        }],
        ..Default::default()
    }
}
#[test]
fn cloud_volume_rejects_missing_wrong_extent_and_color_mips() {
    let mut scene = CanvasSceneSnapshot::default();
    scene.environment.cloud_formation_texture = Some(KEY.into());
    let validate = crate::production::validate_render_scene_assets;
    assert!(validate(&scene, &Default::default()).is_ok());
    scene.environment.atmosphere = Some(CanvasAtmosphere::default());
    assert!(validate(&scene, &Default::default()).is_err());
    let a = assets(1, |_, _, _| [1, 2, 3, 4]);
    assert!(validate(&scene, &a).is_ok());
    let mut b = a.clone();
    b.textures[0].mip_provenance = None;
    assert!(validate(&scene, &b).is_err());
    let mut b = a.clone();
    let mip = &mut b.textures[0].mips[0];
    std::mem::swap(&mut mip.width, &mut mip.height);
    assert!(validate(&scene, &b).is_err());
    scene.environment.mode = EnvironmentMode::Disabled;
    assert!(validate(&scene, &Default::default()).is_ok());
}
#[test]
#[ignore = "真实GPU：同一32³体改变天空与地物直射，超预算拒绝、在途旧云和CAD隔离"]
fn one_owned_cloud_volume_changes_sky_and_ground_with_exact_budget() {
    let context = super::super::scene_msaa::fixture::context();
    let mut s = CanvasSceneSnapshot::default();
    let mut plane = CanvasSceneObject::new("receiver", CanvasSceneShape::Cube);
    plane.scale = [30., 1., 30.];
    s.objects.push(plane);
    let mut sun = CanvasSceneLight::new("sun", CanvasLightKind::Directional);
    sun.direction = [0., -1., 0.];
    sun.intensity = 50_000.;
    s.lights.push(sun);
    s.environment.atmosphere = Some(CanvasAtmosphere {
        sun_direction_world: [0., 1., 0.],
        cloud_coverage: 1.,
        cloud_density: 1.,
        cloud_base_height_m: 300.,
        cloud_thickness_m: 1200.,
        cloud_shadow_strength: 1.,
        ..Default::default()
    });
    let empty = assets(1, |_, _, _| [0, 255, 0, 100]);
    let full = assets(2, |_, _, _| [255, 0, 255, 155]);
    let mut r = fixture::renderer(&context, &s, &empty);
    let mut views = fixture::views();
    let sky = &mut views[0].view_camera.as_mut().unwrap().camera;
    sky.position = [0., 6., 3.];
    sky.target = Some([0., 7., 2.]);
    let ground = &mut views[1].view_camera.as_mut().unwrap().camera;
    ground.position = [0., 6., 3.];
    ground.target = Some([0., 0., 0.]);
    let _ = fixture::draw(&mut r, &context, &views, "cloud-no-authored-source");
    let budget = r.scene.environment.budget.clone();
    let fill = budget
        .reserve(budget.limit_bytes() - budget.used_bytes() - 131_071)
        .unwrap();
    s.environment.cloud_formation_texture = Some(KEY.into());
    r.set_scene(&s);
    let denied = super::super::scene_msaa::fixture::encode(
        &mut r,
        &context,
        fixture::EXTENT,
        &views,
        1,
        true,
        true,
    );
    assert!(matches!(
        denied,
        Err(
            crate::canvas_wgpu::CanvasRenderError::GpuResourceBudgetExceeded {
                requested_bytes: 131_072,
                ..
            }
        )
    ));
    assert!(r.scene.pipelines.cloud_volume.is_none());
    drop(fill);
    let a = fixture::encode(&mut r, &context, &views);
    let id = r.scene.graph.cloud_volume_allocation().unwrap();
    assert_eq!(
        r.scene
            .pipelines
            .cloud_volume
            .as_ref()
            .unwrap()
            .lease
            .bytes(),
        131_072
    );
    assert!(r.set_assets(&full));
    let b = fixture::encode(&mut r, &context, &views);
    let replacement = r.scene.graph.cloud_volume_allocation().unwrap();
    assert_ne!(replacement, id, "仅修改纹理时须发布新物理体");
    let clear = a.submit(&context);
    let cloud = b.submit(&context);
    let sky1 = reference::pixel(&clear.hdr, 8, 16);
    let sky2 = reference::pixel(&cloud.hdr, 8, 16);
    assert!(
        (sky1[1] - sky2[1]).abs() > 0.001,
        "天空不随云形变化 {sky1:?} {sky2:?}"
    );
    let lit = reference::pixel(&clear.hdr, 24, 16);
    let shadow = reference::pixel(&cloud.hdr, 24, 16);
    assert!(
        lit[1] > 1.25 * shadow[1],
        "地面直射未受到同一云形的衰减 {lit:?} {shadow:?}"
    );
    assert_eq!(
        reference::pixel(&clear.hdr, 40, 16),
        reference::pixel(&cloud.hdr, 40, 16)
    );
    let mut unrelated = full.clone();
    let mut extra = empty.textures[0].clone();
    extra.key = "unused-cloud-texture".into();
    unrelated.textures.push(extra);
    assert!(r.set_assets(&unrelated));
    let stable = fixture::encode(&mut r, &context, &views).submit(&context);
    assert_eq!(r.scene.graph.cloud_volume_allocation(), Some(replacement));
    assert_eq!(stable.hdr, cloud.hdr);
}

#[test]
#[ignore = "真实低限GPU：原存储槽数量为零，程序天气工作，显式体纹理的负控必须明确拒绝"]
fn procedural_clouds_remain_available_without_fragment_storage() {
    let context = super::super::data_layers::fixture::context(true);
    let mut scene = CanvasSceneSnapshot::default();
    scene.environment.atmosphere = Some(CanvasAtmosphere::default());
    let data = assets(1, |_, _, _| [255; 4]);
    let mut r = fixture::renderer(&context, &scene, &data);
    let views = fixture::views();
    let old = fixture::draw(&mut r, &context, &views, "cloud-limited-procedural");
    scene.environment.cloud_formation_texture = Some(KEY.into());
    r.set_scene(&scene);
    let denied = super::super::scene_msaa::fixture::encode(
        &mut r,
        &context,
        fixture::EXTENT,
        &views,
        1,
        true,
        true,
    );
    assert!(
        matches!(denied,Err(crate::canvas_wgpu::CanvasRenderError::InvalidEnvironment{reason}) if reason.contains("32³"))
    );
    scene.environment.cloud_formation_texture = None;
    r.set_scene(&scene);
    let again = fixture::draw(&mut r, &context, &views, "cloud-limited-procedural-again");
    assert_eq!(old.hdr, again.hdr);
}
