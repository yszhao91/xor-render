use super::*;

#[test]
fn anonymous_helper_arguments_and_returns_remain_an_explicit_language_extension_gap() {
    let prefix = "source:array[f32]=storage(group=0,binding=0,access=\"read\")\noutput:array[f32]=storage(group=0,binding=1,access=\"read_write\")\n";
    reject(
        &format!(
            "{prefix}def helper(parts):\n    return parts.fract\n@compute(workgroup_size=(1,1,1))\ndef main()->None:\n    output[0]=helper(modf(source[0]))\n"
        ),
        "WGSL签名",
    );
    reject(
        &format!(
            "{prefix}def helper(value:f32):\n    return modf(value)\n@compute(workgroup_size=(1,1,1))\ndef main()->None:\n    value=helper(source[0])\n    output[0]=value.fract\n"
        ),
        "helper返回类型",
    );
}

#[test]
fn new_branch_and_loop_local_results_cannot_escape_their_actual_lexical_scope() {
    let prefix = "source:array[f32]=storage(group=0,binding=0,access=\"read\")\noutput:array[f32]=storage(group=0,binding=1,access=\"read_write\")\n@compute(workgroup_size=(1,1,1))\ndef main()->None:\n";
    for body in [
        "    if source[0]>0.0:\n        result=modf(source[0])\n    else:\n        result=modf(-source[0])\n    output[0]=result.fract\n",
        "    for i in range(1):\n        result=modf(source[0])\n    output[0]=result.fract\n",
    ] {
        reject(&format!("{prefix}{body}"), "跨作用域合流");
    }
}

#[test]
fn bad_shape_field_and_assignment_types_are_not_silently_coerced() {
    let prefix = "source:array[f32]=storage(group=0,binding=0,access=\"read\")\n@compute(workgroup_size=(1,1,1))\ndef main()->None:\n";
    for body in [
        "    result=modf(i32(1))\n",
        "    result=frexp(source[0])\n    result.missing=1.0\n",
        "    result=frexp(source[0])\n    result.exp=1.5\n",
    ] {
        assert!(
            compile_python_module(
                &format!("{prefix}{body}"),
                "匿名负控.xsl",
                &Default::default()
            )
            .is_err()
        );
    }
}
