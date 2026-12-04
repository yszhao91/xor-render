//! 作者森林/旧快照综合合同；来源更新会在同一合同中追加冷证明验证。
use super::*;
use crate::canvas_scene::CanvasSceneSnapshot;

pub(super) fn group(id: &str, proxy: &str, fine: &[&str], children: &[&str]) -> CanvasHlodGroup {
    CanvasHlodGroup {
        id: id.into(),
        proxy_object: proxy.into(),
        fine_objects: fine.iter().map(|id| (*id).into()).collect(),
        children: children.iter().map(|id| (*id).into()).collect(),
        switch_distance: 100.0,
        source_proof: None,
    }
}

pub(crate) fn hlod_author_forest_requires_atomic_membership_and_preserves_legacy_scene() {
    let old = CanvasSceneSnapshot::default();
    let json = serde_json::to_value(&old).unwrap();
    assert!(json.get("hlod_groups").is_none());
    assert_eq!(
        serde_json::from_value::<CanvasSceneSnapshot>(json).unwrap(),
        old
    );
    let mut scene = old.clone();
    scene.hlod_groups = vec![
        group("leaf-a", "proxy-a", &["source-a", "source-b"], &[]),
        group("leaf-b", "proxy-b", &["source-c"], &[]),
        group("root", "proxy-root", &[], &["leaf-a", "leaf-b"]),
    ];
    validate_hlod_groups(&scene).unwrap();
    assert!(old.changes_to(&scene).mesh);
    // 缺失源/proof并非结构伪证，真实冷资格必须fine，不由结构门将它升级为可用proxy。
    assert!(scene.objects.is_empty());
    assert!(scene.hlod_groups.iter().all(|g| g.source_proof.is_none()));
    let encoded = serde_json::to_value(&scene.hlod_groups[0]).unwrap();
    assert!(encoded.get("source_proof").is_none());
    let mut unknown = encoded;
    unknown["user_digest"] = serde_json::json!("不能绕过原作者捕获流程");
    assert!(serde_json::from_value::<CanvasHlodGroup>(unknown).is_err());
    for distance in [0.0, -1.0, f32::NAN, f32::INFINITY] {
        let mut bad = scene.clone();
        bad.hlod_groups[0].switch_distance = distance;
        assert!(validate_hlod_groups(&bad).is_err());
    }
    let mut bad = scene.clone();
    bad.hlod_groups[1].fine_objects.push("source-a".into());
    assert!(validate_hlod_groups(&bad).is_err());
    let mut bad = scene.clone();
    bad.hlod_groups[0].fine_objects.push("proxy-root".into());
    assert!(validate_hlod_groups(&bad).is_err());
    let mut bad = scene.clone();
    bad.hlod_groups[0].children.push("root".into());
    assert!(validate_hlod_groups(&bad).is_err());
    let mut bad = scene.clone();
    bad.hlod_groups[2].children.push("leaf-a".into());
    assert!(validate_hlod_groups(&bad).is_err());
    let mut bad = scene.clone();
    bad.hlod_groups[2].children.push("missing".into());
    assert!(validate_hlod_groups(&bad).is_err());
    let mut bad = scene.clone();
    bad.hlod_groups[1].proxy_object = "proxy-a".into();
    assert!(validate_hlod_groups(&bad).is_err());
    let mut bad = scene.clone();
    bad.hlod_groups[0].source_proof = Some(CanvasHlodSourceProof {
        version: 2,
        digest: [0; 32],
    });
    assert!(validate_hlod_groups(&bad).is_err());
    let mut chain = Vec::new();
    for i in 0..32 {
        chain.push(group(
            &format!("g{i}"),
            &format!("p{i}"),
            if i == 0 { &["fine"] } else { &[] },
            &[],
        ));
        if i != 0 {
            chain[i].children.push(format!("g{}", i - 1));
        }
    }
    validate_groups(&chain).unwrap();
    chain.push(group("g32", "p32", &[], &["g31"]));
    assert!(validate_groups(&chain).is_err());
    assert!(validate_groups(&vec![group("g", "p", &["s"], &[]); 4097]).is_err());
}
