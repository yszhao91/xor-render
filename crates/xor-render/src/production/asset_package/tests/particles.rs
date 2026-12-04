//! 粒子作者门槛只扩原运行包版本；停止项和非法目录也不能被旧Reader吞掉。
use super::*;
use crate::canvas_scene::{
    CanvasLayerMask, CanvasParticleEmitter, CanvasParticleParameters, CanvasSceneSnapshot,
};

#[test]
fn e98_particle_v30_cold_gate_preserves_banks_and_rejects_dormant_invalid_author() {
    let (assets, options) = fixture::package();
    let original = encode_render_asset_package(&assets, &options, Default::default()).unwrap();
    let mut scene = CanvasSceneSnapshot::default();
    let unchanged =
        encode_render_asset_package_for_scene(&assets, &options, &scene, Default::default())
            .unwrap();
    assert_eq!(unchanged.metadata(), original.metadata());
    assert_eq!(unchanged.payload(), original.payload());
    scene.particle_emitters.push(CanvasParticleEmitter {
        id: "particle-author".into(),
        position: [0.0; 3],
        rotation_degrees: [0.0; 3],
        scale: [1.0; 3],
        layers: CanvasLayerMask::DEFAULT_OBJECT,
        parameters: CanvasParticleParameters {
            playing: false,
            ..Default::default()
        },
    });
    assert!(validate_render_scene_package_version(&scene, 29).is_err());
    validate_render_scene_package_version(&scene, crate::production::RENDER_ASSET_PACKAGE_VERSION)
        .unwrap();
    let encoded =
        encode_render_asset_package_for_scene(&assets, &options, &scene, Default::default())
            .unwrap();
    assert_eq!(encoded.payload(), original.payload());
    let loaded =
        decode_render_asset_package(encoded.metadata(), encoded.payload(), Default::default())
            .unwrap();
    assert_eq!(
        loaded.package_version,
        crate::production::RENDER_ASSET_PACKAGE_VERSION
    );
    assert_eq!(loaded.options, options);
    scene.particle_emitters[0].parameters.capacity = 0;
    assert!(
        encode_render_asset_package_for_scene(&assets, &options, &scene, Default::default())
            .is_err()
    );
    assert!(validate_render_scene_package_version(&scene, 30).is_err());
    scene.particle_emitters[0].parameters = Default::default();
    scene
        .particle_emitters
        .push(scene.particle_emitters[0].clone());
    assert!(validate_render_scene_package_version(&scene, 30).is_err());
    scene.particle_emitters.pop();
    scene.particle_emitters[0].position[0] = f32::NAN;
    assert!(
        encode_render_asset_package_for_scene(&assets, &options, &scene, Default::default())
            .is_err()
    );
}
