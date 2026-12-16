use super::*;
use rcmg_spatial::tile_hierarchy::{TileProjection, TileView};
use serde_json::json;

fn source() -> serde_json::Value {
    json!({"asset":{"version":"1.1"},"geometricError":10,
        "root":{"boundingVolume":{"sphere":[0,0,0,10]},"geometricError":10,"refine":"REPLACE",
        "transform":[2,0,0,0,0,2,0,0,0,0,2,0,1737400,0,0,1],
        "children":[{"boundingVolume":{"box":[0,0,0,1,0,0,0,2,0,0,0,3]},"geometricError":1,
        "transform":[1,0,0,0,0,1,0,0,0,0,1,0,5,0,0,1],"content":{"uri":"fine.glb"}}]}})
}
fn parse(value: &serde_json::Value) -> Result<ImportedTileset, String> {
    ImportedTileset::from_json(&serde_json::to_vec(value).unwrap())
}

#[test]
fn transforms_bounds_and_errors_use_double_precision_and_inheritance() {
    let result = parse(&source()).unwrap();
    let child = &result.hierarchy.nodes()[1];
    assert_eq!(child.center, [1_737_410., 0., 0.]);
    assert!((child.geometric_error - 2.).abs() < 1e-12);
    assert!((child.radius - 56.0_f64.sqrt()).abs() < 1e-12);
    assert!((result.hierarchy.nodes()[0].radius - 20.).abs() < 1e-12);
}

#[test]
fn rejects_unsupported_semantics_and_unsafe_content_uris() {
    for (key, value) in [
        ("refine", json!("ADD")),
        ("implicitTiling", json!({})),
        ("contents", json!([])),
        ("viewerRequestVolume", json!({})),
    ] {
        let mut input = source();
        input["root"][key] = value;
        assert!(parse(&input).is_err(), "{key}");
    }
    for uri in [
        "../escape.glb",
        "C:/x.glb",
        "/x.glb",
        "a%2fb.glb",
        "x.glb?query",
        "x.b3dm",
        "a\\b.glb",
    ] {
        let mut input = source();
        input["root"]["children"][0]["content"]["uri"] = json!(uri);
        assert!(parse(&input).is_err(), "{uri}");
    }
    let mut input = source();
    input["extensionsRequired"] = json!(["unknown"]);
    assert!(parse(&input).is_err());
    input = source();
    input["root"]["boundingVolume"]["region"] = json!([0, 0, 1, 1, 0, 1]);
    assert!(parse(&input).is_err());
}

/// 纯程序生成的米制测试树：根、两半球、八分块、三十二叶片。
/// 只覆盖通用元数据/层次切换合同，不代表实际月球资产、精度或画质验收。
fn generated_two_hemisphere_source() -> serde_json::Value {
    let hemispheres: Vec<_> = [-1, 1]
        .into_iter()
        .map(|side| {
            let quadrants: Vec<_> = (0..4)
                .map(|quadrant| {
                    let y = if quadrant & 1 == 0 { -10 } else { 10 };
                    let z = if quadrant & 2 == 0 { -10 } else { 10 };
                    let leaves: Vec<_> = (0..4)
                        .map(|leaf| {
                            let dy = if leaf & 1 == 0 { -5 } else { 5 };
                            let dz = if leaf & 2 == 0 { -5 } else { 5 };
                            json!({"boundingVolume":{"sphere":[side * 50,y + dy,z + dz,5]},
                                "geometricError":1,
                                "content":{"uri":format!("{side}/{quadrant}/{leaf}.glb")}})
                        })
                        .collect();
                    json!({"boundingVolume":{"sphere":[side * 50,y,z,20]},
                        "geometricError":5,"content":{"uri":format!("{side}/{quadrant}.glb")},
                        "children":leaves})
                })
                .collect();
            json!({"boundingVolume":{"sphere":[side * 50,0,0,50]},"geometricError":20,
                "content":{"uri":format!("{side}.glb")},"children":quadrants})
        })
        .collect();
    json!({"asset":{"version":"1.1"},"geometricError":50,
        "root":{"boundingVolume":{"sphere":[0,0,0,100]},"geometricError":50,
        "refine":"REPLACE","children":hemispheres}})
}

#[test]
fn generated_tileset_selects_32_leaves_and_retains_two_hemispheres_while_loading() {
    let data = parse(&generated_two_hemisphere_source()).unwrap();
    assert!(data.reference.is_none());
    assert_eq!(data.hierarchy.nodes().len(), 43);
    assert_eq!(
        data.hierarchy
            .nodes()
            .iter()
            .filter(|node| node.children.is_empty())
            .count(),
        32
    );
    let view = TileView {
        position: [0., 0., 200.],
        height_pixels: 1080,
        projection: TileProjection::Orthographic {
            vertical_size: 100.,
        },
        maximum_error_pixels: 2.0,
    };
    let fine = data
        .hierarchy
        .select(&[view], Default::default(), |_| true, |_, _| true)
        .unwrap();
    assert!(fine.complete);
    assert_eq!(fine.selected.len(), 32);
    // 每叶误差为 1 米，正交 100 米覆盖 1080 像素：10.8 像素大于 2 像素。
    assert_eq!(fine.unresolved_leaves, 32);
    let hemispheres = &data.hierarchy.nodes()[0].children;
    assert_eq!(hemispheres.len(), 2);
    let pending = data
        .hierarchy
        .select(
            &[view],
            Default::default(),
            |i| hemispheres.contains(&i),
            |_, _| true,
        )
        .unwrap();
    assert!(pending.complete);
    assert_eq!(&pending.selected, hemispheres);
    assert_eq!(pending.requests.len(), 40);
}

#[test]
fn explicit_reference_is_retained_without_alias_or_unit_guessing() {
    assert!(parse(&source()).unwrap().reference.is_none());
    let mut input = source();
    input["extras"] = json!({"frame":"MOON_ME_DE421","unit":"m","body":"Moon"});
    let reference = parse(&input).unwrap().reference.unwrap();
    assert_eq!(reference.frame, "MOON_ME_DE421");
    assert_eq!(reference.unit, "m");
    input["extras"]["frame"] = json!("ME_DE421");
    assert_eq!(parse(&input).unwrap().reference.unwrap().frame, "ME_DE421");
}

#[test]
fn malformed_or_partial_reference_is_not_accepted_as_legacy() {
    for extras in [
        json!({"frame":"MOON_ME_DE421"}),
        json!({"unit":"m"}),
        json!({"frame":"", "unit":"m"}),
        json!({"frame":"MOON\nME", "unit":"m"}),
        json!({"frame":"MOON_ME_DE421", "unit":"cm"}),
        json!({"frame":123, "unit":"m"}),
        json!({"frame":null, "unit":null}),
    ] {
        let mut input = source();
        input["extras"] = extras;
        assert!(parse(&input).is_err(), "{input}");
    }
}
