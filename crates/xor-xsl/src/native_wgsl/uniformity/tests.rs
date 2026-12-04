//! 使用独立WGSL IR夹具验证共同检查器；不借Native旧禁令制造负控通过。
use super::*;

const RESOURCES: &str = r#"
@group(0) @binding(0) var tex: texture_2d<f32>;
@group(0) @binding(1) var samp: sampler;
fn sample(uv: vec2<f32>) -> f32 { return textureSample(tex, samp, uv).x; }
"#;

fn check(source: &str) -> Result<()> {
    let module = naga::front::wgsl::parse_str(&format!("{RESOURCES}\n{source}"))
        .expect("独立夹具必须先通过WGSL解析");
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::empty(),
    )
    .validate(&module)
    .expect("独立夹具必须先通过Naga类型与阶段验证");
    let material = module
        .functions
        .iter()
        .find(|(_, f)| f.name.as_deref() == Some("material"))
        .unwrap()
        .0;
    validate(&module, material)
}

fn accepted(source: &str) {
    assert!(check(source).is_ok(), "{:?}", check(source));
}
fn rejected(source: &str) {
    let (span, message) = check(source).expect_err("非一致隐式导数必须拒绝");
    assert!(span.to_range().is_some(), "必须定位实际导数/采样表达式");
    assert!(message.contains("非一致控制流"), "{message}");
}

#[test]
fn constant_count_loop_and_actual_constant_helper_arguments_are_uniform() {
    accepted(
        r#"
fn guarded(flag: bool, uv: vec2<f32>) -> f32 {
    if flag { return sample(uv); } return 0.0;
}
fn material(uv: vec2<f32>) -> f32 {
    var result = guarded(true, uv);
    for (var i = 0u; i < 4u; i += 1u) { result += sample(uv); }
    return result;
}"#,
    );
}

#[test]
fn varying_if_reconverges_before_derivative() {
    accepted(
        r#"
fn material(uv: vec2<f32>) -> f32 {
    var value = 0.0;
    if uv.x > 0.0 { value = 1.0; } else { value = 2.0; }
    return dpdx(value) + sample(uv);
}"#,
    );
}

#[test]
fn explicit_grad_is_allowed_inside_varying_control() {
    accepted(
        r#"
fn material(uv: vec2<f32>) -> f32 {
    if uv.x > 0.0 {
        return textureSampleGrad(tex, samp, uv, vec2<f32>(1.0), vec2<f32>(0.0)).x;
    }
    return 0.0;
}"#,
    );
}

#[test]
fn varying_if_and_callsite_condition_propagate_to_helpers() {
    rejected(
        r#"
fn material(uv: vec2<f32>) -> f32 {
    if uv.x > 0.0 { return sample(uv); } return 0.0;
}"#,
    );
    rejected(
        r#"
fn guarded(flag: bool, uv: vec2<f32>) -> f32 {
    if flag { return sample(uv); } return 0.0;
}
fn material(uv: vec2<f32>) -> f32 { return guarded(uv.x > 0.0, uv); }
"#,
    );
}

#[test]
fn early_return_disrupts_current_function_but_helper_return_rejoins_caller() {
    rejected(
        r#"
fn material(uv: vec2<f32>) -> f32 {
    if uv.x > 0.0 { return 0.0; } return sample(uv);
}"#,
    );
    accepted(
        r#"
fn choose(uv: vec2<f32>) -> f32 {
    if uv.x > 0.0 { return 1.0; } return 2.0;
}
fn material(uv: vec2<f32>) -> f32 { return sample(uv) + choose(uv); }
"#,
    );
}

#[test]
fn varying_break_disrupts_next_iteration_but_normal_loop_exit_reconverges() {
    rejected(
        r#"
fn material(uv: vec2<f32>) -> f32 {
    var result = 0.0;
    for (var i = 0u; i < 4u; i += 1u) {
        result += sample(uv);
        if uv.x > f32(i) { break; }
    }
    return result;
}"#,
    );
    accepted(
        r#"
fn material(uv: vec2<f32>) -> f32 {
    for (var i = 0u; i < 4u; i += 1u) { if uv.x > f32(i) { break; } }
    return sample(uv);
}"#,
    );
}

#[test]
fn varying_continue_rejoins_at_continuing_but_not_remaining_body() {
    rejected(
        r#"
fn material(uv: vec2<f32>) -> f32 {
    var result = 0.0;
    for (var i = 0u; i < 4u; i += 1u) {
        if uv.x > 0.0 { continue; }
        result += sample(uv);
    }
    return result;
}"#,
    );
    accepted(
        r#"
fn material(uv: vec2<f32>) -> f32 {
    var i = 0u; var result = 0.0;
    loop {
        if i >= 4u { break; }
        if uv.x > 0.0 { continue; }
        continuing { result += sample(uv); i += 1u; }
    }
    return result;
}"#,
    );
}

#[test]
fn break_if_dependency_is_part_of_next_iteration_control() {
    rejected(
        r#"
fn material(uv: vec2<f32>) -> f32 {
    var i = 0u; var result = 0.0;
    loop {
        result += sample(uv);
        continuing { i += 1u; break if f32(i) > uv.x; }
    }
    return result;
}"#,
    );
}

#[test]
fn pointer_writeback_and_conditional_stores_update_dependencies() {
    rejected(
        r#"
fn assign(p: ptr<function, bool>, flag: bool) { *p = flag; }
fn material(uv: vec2<f32>) -> f32 {
    var flag = false;
    assign(&flag, uv.x > 0.0);
    if flag { return sample(uv); } return 0.0;
}"#,
    );
    accepted(
        r#"
fn assign(p: ptr<function, bool>, flag: bool) { *p = flag; }
fn material(uv: vec2<f32>) -> f32 {
    var flag = false; assign(&flag, true);
    if flag { return sample(uv); } return 0.0;
}"#,
    );
}

#[test]
fn composite_control_taint_reaches_nested_fields() {
    rejected(
        r#"
struct Flags { values: array<bool, 2>, }
fn material(uv: vec2<f32>) -> f32 {
    var flags = Flags(array<bool, 2>(false, false));
    if uv.x > 0.0 { flags = Flags(array<bool, 2>(true, false)); }
    if flags.values[0] { return sample(uv); } return 0.0;
}"#,
    );
}

#[test]
fn texture_load_and_mixed_vector_components_cannot_become_uniform() {
    rejected(
        r#"
fn material(uv: vec2<f32>) -> f32 {
    let v = textureLoad(tex, vec2<i32>(0), 0).x;
    if v > 0.0 { return sample(uv); } return 0.0;
}"#,
    );
    rejected(
        r#"
fn material(uv: vec2<f32>) -> f32 {
    let mixed = vec4<f32>(uv, 0.0, 0.0);
    if mixed.y > 0.0 { return sample(uv); } return 0.0;
}"#,
    );
}

#[test]
fn switch_selector_and_return_dependencies_are_preserved() {
    rejected(
        r#"
fn material(uv: vec2<f32>) -> f32 {
    switch i32(uv.x) { case 0: { return sample(uv); } default: { return 0.0; } }
}"#,
    );
    accepted(
        r#"
fn material(uv: vec2<f32>) -> f32 {
    switch 0 { case 0: {} default: {} }
    return sample(uv);
}"#,
    );
}
