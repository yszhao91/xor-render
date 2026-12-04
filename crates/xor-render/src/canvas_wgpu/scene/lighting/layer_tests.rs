//! 主光、四灯与实际64B行共享权威整数掩码，零掩码不得唤起默认照明。
use super::*;
use crate::canvas_scene::{CanvasLayerMask, CanvasSceneLight};

#[test]
fn light_layers_selected_direction_and_fallback_rows_preserve_independent_full_masks() {
    let mut low = CanvasSceneLight::new("low", CanvasLightKind::Directional);
    low.intensity = 1_000.0;
    let mut strongest = CanvasSceneLight::new("strong", CanvasLightKind::Directional);
    strongest.intensity = 20_000.0;
    strongest.illumination_mask = CanvasLayerMask::NONE;
    strongest.shadow_caster_mask = CanvasLayerMask::from_bits(1 << 31);
    let masks = [0, 1, 1 << 16, 1 << 31];
    let mut lights = vec![low, strongest];
    lights.extend(masks.into_iter().enumerate().map(|(index, mask)| {
        let mut lamp = CanvasSceneLight::new(index.to_string(), CanvasLightKind::Point);
        lamp.illumination_mask = CanvasLayerMask::from_bits(mask);
        lamp.shadow_caster_mask = CanvasLayerMask::from_bits(!mask);
        lamp
    }));
    let scene = CanvasSceneSnapshot {
        lights,
        ..Default::default()
    };
    let uniform = SceneLighting::from_snapshot(&scene, None);
    assert_eq!(uniform.directional_illumination_mask, 0);
    assert_eq!(uniform.directional_shadow_caster_mask, 1 << 31);
    assert_eq!(
        uniform.directional_radiance[0], 2.0,
        "掩码0仍选择原最强灯，不能回退另灯"
    );
    assert_eq!(uniform.local_illumination_masks, masks);
    let rows = super::super::light_tables::local_lights(&scene).unwrap();
    assert_eq!(rows.len(), 4);
    for (row, mask) in rows.iter().zip(masks) {
        assert_eq!(row.layer_masks, [mask, !mask, 0, 0]);
        assert_eq!(bytemuck::bytes_of(row).len(), 64);
        assert_eq!(
            u32::from_le_bytes(bytemuck::bytes_of(row)[48..52].try_into().unwrap()),
            mask
        );
    }
    assert_eq!(
        std::mem::offset_of!(super::super::light_tables::LocalLight, layer_masks),
        48
    );
    let default = SceneLighting::from_snapshot(&CanvasSceneSnapshot::default(), None);
    assert_eq!(default.directional_illumination_mask, u32::MAX);
    assert_eq!(default.directional_shadow_caster_mask, u32::MAX);
}
