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

#[test]
fn closed_surface_needs_a_reference_and_plausible_metric_bounds() {
    let mut doc = source();
    assert!(parse(&doc).unwrap().closed_surface.is_none());
    doc["root"]["transform"][12] = json!(0);
    let surface = json!({"opaque_radius_m":15,"keep_near_m":4,"max_shadow_distance_m":2, "shadow_extents":[1], "leaf_spheres_m":{"1":[[1,2,3,4]]}});
    doc["extras"] = json!({"xor_closed_surface_v1":surface});
    assert!(parse(&doc).is_err());
    doc["extras"]["frame"] = json!("fixed");
    doc["extras"]["unit"] = json!("m");
    assert_eq!(
        parse(&doc).unwrap().closed_surface.unwrap().opaque_radius_m,
        15.
    );
    for (key, value) in [
        ("opaque_radius_m", 0),
        ("opaque_radius_m", 21),
        ("keep_near_m", 1),
        ("max_shadow_distance_m", -1),
    ] {
        let mut bad = doc.clone();
        bad["extras"]["xor_closed_surface_v1"][key] = json!(value);
        assert!(parse(&bad).is_err());
    }
    for (key, value) in [
        ("shadow_extents", json!([0])),
        ("shadow_extents", json!([1, 1])),
        ("leaf_spheres_m", json!({"0":[[1,2,3,4]]})),
        ("leaf_spheres_m", json!({"1":[[1,2,3,-1]]})),
        ("leaf_spheres_m", json!({"5":[]})),
    ] {
        let mut bad = doc.clone();
        bad["extras"]["xor_closed_surface_v1"][key] = value;
        assert!(parse(&bad).is_err());
    }
    doc["extras"]["xor_closed_surface_v1"] = json!(null);
    assert!(parse(&doc).is_err());
}

#[test]
fn paged_entry_and_subtree_enforce_bounds_counts_frame_and_location() {
    let mut page = source();
    page["extras"] = json!({"frame":"test","unit":"m"});
    page["root"].as_object_mut().unwrap().remove("transform");
    let mut top = source();
    top["extras"] = page["extras"].clone();
    top["root"]["content"] = json!({"uri":"coarse.glb"});
    let body = serde_json::to_vec(&page).unwrap();
    let uri = format!("pg-{}.json", "a".repeat(64));
    top["root"]["children"] = json!([{
        "boundingVolume":{"sphere":[0,0,0,10]},"geometricError":10,
        "content":{"uri":uri,"extras":{"xor_page_v1":{"bytes":body.len(),"nodes":1}}}
    }]);
    let cold = parse(&top).unwrap();
    let expanded = cold.with_verified_page(1, &body).unwrap();
    assert_eq!(expanded.hierarchy.nodes()[1].center, [1_737_410., 0., 0.]);
    assert!(expanded.page(1).is_none());
    assert!(expanded.with_verified_page(1, &body).is_err());
    assert!(cold.with_verified_page(1, &body[..body.len() - 1]).is_err());
    for (pointer, value) in [
        ("/content/uri", json!(format!("../{uri}"))),
        ("/content/uri", json!("pg-bad.json")),
        ("/content/extras/xor_page_v1/bytes", json!(1_048_577)),
        ("/content/extras/xor_page_v1/nodes", json!(100_000)),
        ("/boundingVolume/sphere/3", json!(9)),
        ("/geometricError", json!(1)),
    ] {
        let mut bad = top.clone();
        *bad["root"]["children"][0].pointer_mut(pointer).unwrap() = value;
        assert!(parse(&bad).is_err(), "{pointer}");
    }
    for (pointer, value) in [
        ("/extras/frame", json!("Moon")),
        ("/root/geometricError", json!(11)),
        ("/root/boundingVolume/sphere/3", json!(11)),
    ] {
        let mut bad = page.clone();
        *bad.pointer_mut(pointer).unwrap() = value;
        let input = serde_json::to_vec(&bad).unwrap();
        assert_eq!(input.len(), body.len());
        assert!(cold.with_verified_page(1, &input).is_err(), "{pointer}");
    }
    top["root"]["children"][0]["content"]["extras"]["xor_page_v1"]["nodes"] = json!(2);
    assert!(parse(&top).unwrap().with_verified_page(1, &body).is_err());
}
