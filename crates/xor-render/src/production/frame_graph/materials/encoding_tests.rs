//! 独立黄金容量与图身份拒绝合同；不代表GPU图像或物理VRAM验收。
use super::*;
use std::sync::Arc;

#[test]
fn bc7_graph_uses_actual_blocks_and_rejects_ambiguous_resource_identities() {
    let texture = MaterialGraphTexture {
        key: "architectural_albedo".into(),
        source_revision: 7,
        first_source_mip: 0,
        extent: [12, 8],
        mip_count: 4,
        format: MaterialGraphTextureFormat::Bc7RgbaUnormSrgb,
        derived_payload_digest: Some([19; 32]),
    };
    // 12×8/6×4/3×2/1×1分别为96/32/16/16B，末层仍收费整个块。
    assert_eq!(texture.logical_bytes(), Some(160));
    let raw = MaterialGraphTexture {
        format: MaterialGraphTextureFormat::Rgba8UnormSrgb,
        derived_payload_digest: None,
        ..texture.clone()
    };
    assert_eq!(raw.logical_bytes(), Some(508));
    let layout = |t| MaterialGraphLayout {
        textures: Arc::from([t]),
        ..Default::default()
    };
    assert!(validate(&layout(texture.clone())).is_ok());
    assert!(validate(&layout(raw.clone())).is_ok());
    assert!(validate(&layout(MaterialGraphTexture {
        derived_payload_digest: None,
        ..texture.clone()
    }))
    .is_err());
    assert!(validate(&layout(MaterialGraphTexture {
        derived_payload_digest: Some([19; 32]),
        ..raw
    }))
    .is_err());
    assert!(validate(&layout(MaterialGraphTexture {
        extent: [12, 7],
        ..texture.clone()
    }))
    .is_err());
    let changed = MaterialGraphTexture {
        derived_payload_digest: Some([20; 32]),
        ..texture.clone()
    };
    assert_ne!(texture, changed);
    let mut a = crate::RenderGraph::new();
    let mut b = crate::RenderGraph::new();
    imports::import(&mut a, &layout(texture));
    imports::import(&mut b, &layout(changed));
    assert_ne!(
        a.resources().next().unwrap().name,
        b.resources().next().unwrap().name
    );
}
