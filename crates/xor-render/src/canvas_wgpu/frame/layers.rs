//! 每帧权威快照决定唯一相机层掩码，不把它缓存到保留视姿的OrbitCamera。
use crate::canvas_scene::{CanvasLayerMask, CanvasSceneSnapshot};

pub(super) fn cull_mask(snapshot: &CanvasSceneSnapshot) -> u32 {
    snapshot.camera.as_ref().map_or_else(
        || CanvasLayerMask::default_camera().bits(),
        |camera| camera.cull_mask.bits(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_layers_camera_zero_high_bit_and_removal_keep_authoritative_mask() {
        let mut snapshot = CanvasSceneSnapshot::default();
        assert_eq!(cull_mask(&snapshot), u32::MAX);
        snapshot.camera = Some(
            serde_json::from_value(serde_json::json!({
                "position":[0.0,0.0,8.0],"rotation_degrees":[0.0,0.0,0.0],
                "projection":{"Perspective":{"vertical_fov_degrees":60.0,"near":0.1,"far":100.0}},
                "cull_mask":0
            }))
            .unwrap(),
        );
        assert_eq!(cull_mask(&snapshot), 0);
        snapshot.camera.as_mut().unwrap().cull_mask = CanvasLayerMask::from_bits(1 << 31);
        assert_eq!(cull_mask(&snapshot), 1 << 31);
        snapshot.camera = None;
        assert_eq!(cull_mask(&snapshot), u32::MAX);
    }
}
