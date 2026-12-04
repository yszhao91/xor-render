//! 原15槽每条图片、Sampler及UV分量分别变更；不以resolved抹掉声明差异。
use super::*;

fn textures() -> Value {
    let sampler = json!({"wrap_s":"repeat", "wrap_t":"repeat",
        "mag_filter":"linear","min_filter":"linear_mipmap_linear"});
    let uv = json!({"tex_coord":0,"offset":[0.0,0.0],"rotation":0.0,"scale":[1.0,1.0]});
    let groups = [
        (
            "",
            vec![
                "base_color",
                "normal",
                "metallic_roughness",
                "occlusion",
                "emissive",
            ],
        ),
        ("clearcoat", vec!["factor", "roughness", "normal"]),
        ("specular", vec!["factor", "color"]),
        ("transmission", vec!["factor"]),
        ("volume", vec!["thickness"]),
        ("anisotropy", vec!["texture"]),
        ("sheen", vec!["color", "roughness"]),
    ];
    let mut result = json!({});
    for (group, slots) in groups {
        let target = if group.is_empty() {
            &mut result
        } else {
            result[group] = json!({});
            &mut result[group]
        };
        target["samplers"] = json!({});
        target["coordinates"] = json!({});
        for slot in slots {
            target[slot] = "image".into();
            target["samplers"][slot] = sampler.clone();
            target["coordinates"][slot] = uv.clone();
        }
    }
    result
}

#[test]
fn every_texture_name_sampler_and_uv_component_classifies_for_bases_and_instances() {
    let baseline = input();
    let original = textures();
    let mut paths = Vec::new();
    leaves(&original, "", &mut paths);
    for instance in [false, true] {
        let before = source(&baseline, json!({}), original.clone(), instance);
        for path in &paths {
            let value = original.pointer(path).unwrap();
            let replacement = match value.as_str() {
                Some("image") => json!("other-image"),
                Some("repeat") => json!("clamp_to_edge"),
                Some("linear") | Some("linear_mipmap_linear") => json!("nearest"),
                _ if path.ends_with("/tex_coord") => json!(1),
                _ => json!(value.as_f64().unwrap() + 0.25),
            };
            let mut next = original.clone();
            *next.pointer_mut(path).unwrap() = replacement;
            assert_change(&before, &source(&baseline, json!({}), next, instance), path);
        }
    }
}

#[test]
fn all_texture_groups_and_slot_reset_presence_are_distinct_author_descriptors() {
    let baseline = input();
    for instance in [false, true] {
        let before = source(&baseline, json!({}), json!({}), instance);
        for layer in [
            "clearcoat",
            "specular",
            "transmission",
            "volume",
            "anisotropy",
            "sheen",
        ] {
            assert_change(
                &before,
                &source(&baseline, json!({}), json!({layer:{}}), instance),
                layer,
            );
        }
    }
    let populated = textures();
    for instance in [false, true] {
        let complete = source(&baseline, json!({}), populated.clone(), instance);
        let mut group_paths = vec!["".to_string()];
        group_paths.extend(
            [
                "clearcoat",
                "specular",
                "transmission",
                "volume",
                "anisotropy",
                "sheen",
            ]
            .map(String::from),
        );
        for group in &group_paths {
            for domain in ["samplers", "coordinates"] {
                let prefix = if group.is_empty() {
                    format!("/{domain}")
                } else {
                    format!("/{group}/{domain}")
                };
                for slot in populated
                    .pointer(&prefix)
                    .unwrap()
                    .as_object()
                    .unwrap()
                    .keys()
                {
                    let path = format!("{prefix}/{slot}");
                    let mut empty = populated.clone();
                    *empty.pointer_mut(&path).unwrap() = Value::Null;
                    assert_change(
                        &source(&baseline, json!({}), empty, instance),
                        &complete,
                        &path,
                    );
                }
            }
        }
    }
}

#[test]
fn every_texture_uv_float_bit_preserves_signed_zero_without_new_texture_content() {
    let baseline = input();
    let original = textures();
    let mut paths = Vec::new();
    leaves(&original, "", &mut paths);
    for instance in [false, true] {
        for path in &paths {
            if !path.contains("/coordinates/") || path.ends_with("/tex_coord") {
                continue;
            }
            let mut positive = original.clone();
            *positive.pointer_mut(path).unwrap() = json!(0.0);
            let mut negative = positive.clone();
            *negative.pointer_mut(path).unwrap() = json!(-0.0);
            assert_change(
                &source(&baseline, json!({}), positive, instance),
                &source(&baseline, json!({}), negative, instance),
                path,
            );
        }
    }
}
