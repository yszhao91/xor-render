//! 共同核按独立WGSL控制依赖情景验收，不把Naga接受误当合法性oracle。
use super::*;

fn source(declarations: &str, body: &str) -> String {
    format!(
        "{declarations}\n@compute @workgroup_size(8) fn main(@builtin(local_invocation_index) lane:u32,@builtin(global_invocation_id) id:vec3<u32>,@builtin(workgroup_id) group:vec3<u32>) {{ {body} }}"
    )
}
fn reject(declarations: &str, body: &str) {
    let error = compile_shader_module(
        &source(declarations, body),
        "uniformity.wgsl",
        &Default::default(),
    )
    .unwrap_err();
    assert_eq!(
        error.kind,
        ShaderModuleDiagnosticKind::Validation,
        "{error}"
    );
    assert!(
        error.message.contains("非一致") || error.message.contains("一致的指针"),
        "{error}"
    );
}

#[test]
fn entry_seed_readonly_storage_and_helper_writes_preserve_true_control_dependency() {
    compile(&source("", "if group.x==0u {workgroupBarrier();}"));
    let readonly = "@group(0) @binding(0) var<storage,read> flags:array<u32>;";
    compile(&source(readonly, "if flags[0]==0u {workgroupBarrier();}"));
    reject(readonly, "if flags[lane]==0u {workgroupBarrier();}");
    reject(
        "fn write_flag(p:ptr<function,bool>,value:bool){*p=value;}",
        "var flag=false;write_flag(&flag,lane==0u);if flag {workgroupBarrier();}",
    );
    reject(
        "fn wait(flag:bool){if flag {return;} workgroupBarrier();}",
        "wait(lane==0u);",
    );
    compile(&source(
        "fn choose(flag:bool)->u32 {if flag{return 0u;} return 1u;}",
        "let value=choose(lane==0u);workgroupBarrier();",
    ));
}

#[test]
fn ordinary_writable_global_load_is_not_washed_uniform_by_constant_store() {
    for (declarations, place) in [
        (
            "@group(0) @binding(0) var<storage,read_write> flags:array<u32>;",
            "flags[0]",
        ),
        ("var<workgroup> flag:u32;", "flag"),
        ("var<private> flag:u32;", "flag"),
    ] {
        compile(&source(
            declarations,
            &format!("{place}=0u;workgroupBarrier();"),
        ));
        reject(
            declarations,
            &format!("{place}=0u;if {place}==0u {{workgroupBarrier();}}"),
        );
    }
}

#[test]
fn uniform_load_requires_uniform_control_and_pointer_then_returns_uniform_dependency() {
    let declarations = "var<workgroup> flags:array<u32,8>;";
    compile(&source(
        declarations,
        "let value=workgroupUniformLoad(&flags[0]);if value==0u {workgroupBarrier();}",
    ));
    reject(
        declarations,
        "if lane==0u {let value=workgroupUniformLoad(&flags[0]);}",
    );
    reject(
        declarations,
        "let value=workgroupUniformLoad(&flags[lane]);",
    );
}

#[test]
fn loop_next_exit_reconverges_but_next_iteration_and_varying_return_still_diverge() {
    compile(&source(
        "",
        "for(var i=0u;i<2u;i++){if lane==i {break;}} workgroupBarrier();",
    ));
    reject(
        "",
        "for(var i=0u;i<2u;i++){workgroupBarrier();if lane==i {break;}}",
    );
    reject(
        "",
        "for(var i=0u;i<2u;i++){if lane==i {continue;}workgroupBarrier();}",
    );
    reject(
        "",
        "loop {workgroupBarrier();continuing {break if lane==0u;}}",
    );
    reject("", "loop {if lane==0u{return;}break;}workgroupBarrier();");
}

#[test]
fn derivative_filter_does_not_disable_synchronization_and_lexical_error_overrides_off() {
    reject(
        "diagnostic(off,derivative_uniformity);",
        "if lane==0u {workgroupBarrier();}",
    );
    let fragment = "diagnostic(off,derivative_uniformity); @fragment fn main(@builtin(position) p:vec4<f32>)->@location(0) vec4<f32> {var x=0.0;if p.x>0.0 {x=dpdx(p.x);}return vec4<f32>(x);}";
    compile(fragment);
    let error = compile_shader_module(
        &fragment.replace(
            "@fragment",
            "@diagnostic(error,derivative_uniformity) @fragment",
        ),
        "filter.wgsl",
        &Default::default(),
    )
    .unwrap_err();
    assert_eq!(error.kind, ShaderModuleDiagnosticKind::Validation);
}

#[test]
fn subgroup_scope_remains_explicitly_unsupported_even_with_known_target_capability() {
    let options = ShaderModuleOptions {
        target: ShaderModuleTarget::from_naga29_bits(naga::valid::Capabilities::SUBGROUP.bits())
            .unwrap(),
        ..Default::default()
    };
    for body in [
        "let value=subgroupAdd(lane);",
        "if lane==0u {let value=subgroupAdd(lane);}",
    ] {
        let error =
            compile_shader_module(&source("", body), "subgroup-scope.wgsl", &options).unwrap_err();
        assert_eq!(error.kind, ShaderModuleDiagnosticKind::Validation);
        assert!(
            error.message.contains("子组scope一致性分析尚未实现"),
            "{error}"
        );
    }
}
