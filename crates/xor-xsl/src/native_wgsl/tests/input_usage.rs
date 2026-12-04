//! UV1取决于真实输入的可达使用，不取决于ABI里是否声明该字段。
use super::*;

fn uv1(source: &str) -> bool {
    compile(source, "uv1.wgsl", &Default::default())
        .unwrap()
        .reflection()
        .uses_uv1
}

#[test]
fn uv0_only_and_uncalled_uv1_helper_do_not_require_uv1() {
    assert!(!uv1(SIMPLE));
    let source = format!("fn unused(i:XorSurfaceInput)->vec2<f32>{{return i.uv1;}}\n{SIMPLE}");
    assert!(!uv1(&source));
}

#[test]
fn direct_uv1_and_both_gradients_require_real_uv1() {
    for field in ["uv1", "uv1_dx", "uv1_dy"] {
        assert!(uv1(
            &SIMPLE.replace("p.roughness;", &format!("input.{field}.x;"))
        ));
    }
}

#[test]
fn follows_local_pointer_load_helper_return_and_struct_transfer() {
    let source = r#"
struct Holder { source:XorSurfaceInput }
fn copy(i:ptr<function,XorSurfaceInput>)->XorSurfaceInput {return *i;}
fn read(h:Holder)->f32 {return h.source.uv1_dx.x;}
fn material(input:XorSurfaceInput,p:XorMaterialParameters)->XorSurface {
    var saved=input;
    let forwarded=copy(&saved);
    let holder=Holder(forwarded);
    var r=XorSurface();r.roughness=read(holder);r.connected=4u;return r;
}"#;
    assert!(uv1(source));
}

#[test]
fn follows_helper_pointer_store_back_into_caller_local() {
    let source = r#"
fn copy(destination:ptr<function,XorSurfaceInput>,source:XorSurfaceInput) {*destination=source;}
fn material(input:XorSurfaceInput,p:XorMaterialParameters)->XorSurface {
    var saved=XorSurfaceInput();
    copy(&saved,input);
    var r=XorSurface();r.roughness=saved.uv1_dy.x;r.connected=4u;return r;
}"#;
    assert!(uv1(source));
}

#[test]
fn synthetic_input_and_unrelated_wrapper_member_do_not_require_mesh_uv1() {
    let source = r#"
struct Holder { real:XorSurfaceInput, synthetic:XorSurfaceInput }
fn zero()->XorSurfaceInput {return XorSurfaceInput();}
fn material(input:XorSurfaceInput,p:XorMaterialParameters)->XorSurface {
    let wrapped=Holder(input,zero());
    var r=XorSurface();r.roughness=wrapped.synthetic.uv1.x;r.connected=4u;return r;
}"#;
    assert!(!uv1(source));
}

#[test]
fn same_helper_calls_keep_distinct_input_origins() {
    let source = r#"
fn forward_input(i:XorSurfaceInput)->XorSurfaceInput {return i;}
fn material(input:XorSurfaceInput,p:XorMaterialParameters)->XorSurface {
    let unused=forward_input(input);
    let synthetic=forward_input(XorSurfaceInput());
    var r=XorSurface();r.roughness=synthetic.uv1.x;r.connected=4u;return r;
}"#;
    assert!(!uv1(source));
    assert!(uv1(&source.replace("synthetic.uv1.x", "unused.uv1.x")));
}

fn uses_time(source: &str) -> bool {
    compile(source, "time-usage.wgsl", &Default::default())
        .unwrap()
        .reflection()
        .uses_time_seconds
}

#[test]
fn time_usage_follows_direct_read_helpers_and_returned_input() {
    assert!(!uses_time(SIMPLE), "ABI类型声明本身不能产生时间需求");
    assert!(uses_time(
        &SIMPLE.replace("p.roughness;", "input.time_seconds;")
    ));
    let helper = format!(
        "fn clock(i:XorSurfaceInput)->f32{{return i.time_seconds;}}\n{}",
        SIMPLE.replace("p.roughness;", "clock(input);")
    );
    assert!(uses_time(&helper));
    let returned = r#"
struct Holder { source:XorSurfaceInput }
fn forward(i:XorSurfaceInput)->XorSurfaceInput {return i;}
fn read(h:Holder)->f32 {return h.source.time_seconds;}
fn material(input:XorSurfaceInput,p:XorMaterialParameters)->XorSurface {
    let holder=Holder(forward(input));
    var r=XorSurface();r.roughness=read(holder);r.connected=4u;return r;
}"#;
    assert!(uses_time(returned));
}

#[test]
fn time_usage_follows_original_input_through_pointer_load_and_store() {
    let source = r#"
fn read(i:ptr<function,XorSurfaceInput>)->f32 {return (*i).time_seconds;}
fn copy(destination:ptr<function,XorSurfaceInput>,source:XorSurfaceInput) {*destination=source;}
fn material(input:XorSurfaceInput,p:XorMaterialParameters)->XorSurface {
    var saved=XorSurfaceInput();
    copy(&saved,input);
    var r=XorSurface();r.roughness=read(&saved);r.connected=4u;return r;
}"#;
    assert!(uses_time(source));
}

#[test]
fn dead_helper_and_same_typed_synthetic_input_never_enable_host_clock() {
    let unused = format!("fn unused(i:XorSurfaceInput)->f32{{return i.time_seconds;}}\n{SIMPLE}");
    assert!(!uses_time(&unused));
    let source = r#"
fn forward(i:XorSurfaceInput)->XorSurfaceInput {return i;}
fn material(input:XorSurfaceInput,p:XorMaterialParameters)->XorSurface {
    let real=forward(input);
    let synthetic=forward(XorSurfaceInput());
    var r=XorSurface();r.roughness=synthetic.time_seconds;r.connected=4u;return r;
}"#;
    assert!(!uses_time(source));
    assert!(uses_time(
        &source.replace("synthetic.time_seconds", "real.time_seconds")
    ));
}
