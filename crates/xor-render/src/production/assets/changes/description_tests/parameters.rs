//! 七层真实参数的每个数值、外层声明及实例字段的显式重置都进入冷分类。
use super::*;

fn parameters() -> Value {
    json!({
        "base_color":[0.25,0.25,0.25,0.25], "metallic":0.25, "roughness":0.25,
        "emissive_color":[0.25,0.25,0.25], "emissive_strength":0.25, "normal_scale":0.25,
        "occlusion_strength":0.25, "unlit":false, "double_sided":false,
        "alpha_mode":"OPAQUE", "alpha_cutoff":0.25, "mask_coverage":"hard_cutoff",
        "clearcoat":{"factor":0.25,"roughness":0.25,"normal_scale":0.25},
        "specular":{"factor":0.25,"color":[0.25,0.25,0.25]}, "ior":1.5,
        "transmission":{"factor":0.25},
        "volume":{"thickness":0.25,"attenuation_distance":2.0,"attenuation_color":[0.25,0.25,0.25]},
        "anisotropy":{"strength":0.25,"rotation":0.25},
        "sheen":{"color":[0.25,0.25,0.25],"roughness":0.25}
    })
}

#[test]
fn every_current_surface_and_override_numeric_leaf_classifies_at_same_revision() {
    let baseline = input();
    let before = parameters();
    let mut paths = Vec::new();
    leaves(&before, "", &mut paths);
    for instance in [false, true] {
        let old = source(&baseline, before.clone(), json!({}), instance);
        for path in &paths {
            let Some(number) = before.pointer(path).unwrap().as_f64() else {
                continue;
            };
            let mut next = before.clone();
            *next.pointer_mut(path).unwrap() = json!(number + 0.125);
            let next = source(&baseline, next, json!({}), instance);
            assert_change(&old, &next, path);
        }
    }
}

#[test]
fn each_layer_presence_and_each_instance_explicit_default_preserves_author_intent() {
    let baseline = input();
    for instance in [false, true] {
        let old = source(&baseline, json!({}), json!({}), instance);
        for layer in [
            "clearcoat",
            "specular",
            "transmission",
            "volume",
            "anisotropy",
            "sheen",
        ] {
            let next = source(&baseline, json!({layer:{}}), json!({}), instance);
            assert_change(&old, &next, layer);
        }
        let next = source(&baseline, json!({"ior":1.5}), json!({}), instance);
        assert_change(&old, &next, "ior");
    }

    let value = parameters();
    let mut paths = Vec::new();
    optional_fields(&value, "", &mut paths);
    for path in &paths {
        let mut before = value.clone();
        *before.pointer_mut(path).unwrap() = Value::Null;
        let old = source(&baseline, before, json!({}), true);
        let next = source(&baseline, value.clone(), json!({}), true);
        assert_change(&old, &next, path);
    }
}

#[test]
fn every_float_leaf_preserves_signed_zero_while_volume_distance_preserves_its_variant() {
    let baseline = input();
    let value = parameters();
    let mut paths = Vec::new();
    leaves(&value, "", &mut paths);
    for instance in [false, true] {
        for path in &paths {
            if path.ends_with("/attenuation_distance") || !value.pointer(path).unwrap().is_number()
            {
                continue;
            }
            let mut positive = value.clone();
            *positive.pointer_mut(path).unwrap() = json!(0.0);
            let mut negative = positive.clone();
            *negative.pointer_mut(path).unwrap() = json!(-0.0);
            let old = source(&baseline, positive, json!({}), instance);
            let next = source(&baseline, negative, json!({}), instance);
            assert_change(&old, &next, path);
        }
        let before = source(
            &baseline,
            json!({"volume":{"attenuation_distance":2.0}}),
            json!({}),
            instance,
        );
        let after = source(
            &baseline,
            json!({"volume":{"attenuation_distance":"infinite"}}),
            json!({}),
            instance,
        );
        assert_change(&before, &after, "Finite/Infinite");
    }
}

// 每个Option字段独立变化，数组是一个完整有类型值，不用非法null分量代替Option。
fn optional_fields(value: &Value, prefix: &str, paths: &mut Vec<String>) {
    match value {
        Value::Object(fields) => {
            for (key, value) in fields {
                optional_fields(value, &format!("{prefix}/{key}"), paths);
            }
        }
        _ => paths.push(prefix.into()),
    }
}

#[test]
fn ordinary_surface_flags_and_infinite_override_declaration_are_not_omitted() {
    let baseline = input();
    let old = source(&baseline, json!({}), json!({}), false);
    for parameters in [
        json!({"unlit":true}),
        json!({"double_sided":true}),
        json!({"alpha_mode":"MASK"}),
        json!({"alpha_mode":"BLEND"}),
    ] {
        assert_change(
            &old,
            &source(&baseline, parameters, json!({}), false),
            "surface flags",
        );
    }
    // 覆盖描述在MASK作者域内独立变化；概率纹理的Ready配方由原场景准入另验。
    let mask = source(&baseline, json!({"alpha_mode":"MASK"}), json!({}), false);
    let area = source(
        &baseline,
        json!({"alpha_mode":"MASK","mask_coverage":"area_hash"}),
        json!({}),
        false,
    );
    assert_change(&mask, &area, "mask_coverage");
    let implicit = source(&baseline, json!({"volume":{}}), json!({}), true);
    let explicit = source(
        &baseline,
        json!({"volume":{"attenuation_distance":"infinite"}}),
        json!({}),
        true,
    );
    assert_change(&implicit, &explicit, "None/Some(Infinite)");
}
