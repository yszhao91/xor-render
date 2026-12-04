//! 分布seed来自稳定业务ID，不借GPU槽位/generation/设备scope充当对象身份。
use sha2::{Digest, Sha256};
pub(in crate::canvas_wgpu::scene) fn stable_seed(object_id: &str) -> [u32; 4] {
    let mut digest = Sha256::new();
    digest.update(b"xor-mask-area-hash-seed-v1\0");
    digest.update(object_id.as_bytes());
    let hash = digest.finalize();
    [
        u32::from_le_bytes(hash[..4].try_into().expect("固定摘要宽度")),
        u32::from_le_bytes(hash[4..8].try_into().expect("固定摘要宽度")),
        0,
        0,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mask_area_seed_same_business_identity_survives_order_or_new_allocation() {
        let first = stable_seed("actor:00001/cell:-2,3/instance:19");
        let copied = "actor:00001/cell:-2,3/instance:19".to_owned();
        assert_eq!(first, stable_seed(&copied));
        assert_ne!(first, stable_seed("actor:00001/cell:-2,3/instance:20"));
        assert_eq!(first[2..], [0, 0]);
    }
}
