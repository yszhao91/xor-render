//! 新三有效输出保原始读取与每字段连接身份，不以编译桩证明光学启用。
use super::*;
use naga::{Expression as E, Literal};

fn connected(program: &CompiledMaterialProgram) -> Vec<u32> {
    let emission = program.as_wgsl().unwrap().emission().unwrap();
    let module = naga::front::wgsl::parse_str(&emission.source).unwrap();
    let surface = module
        .types
        .iter()
        .find(|(_, ty)| ty.name.as_ref() == Some(&emission.exports.surface))
        .unwrap()
        .0;
    fn literal(
        expressions: &naga::Arena<E>,
        at: naga::Handle<E>,
        module: &naga::Module,
    ) -> Option<u32> {
        match expressions[at] {
            E::Literal(Literal::U32(value)) => Some(value),
            E::Constant(value) => literal(
                &module.global_expressions,
                module.constants[value].init,
                module,
            ),
            _ => None,
        }
    }
    let mut bits = Vec::new();
    for expressions in std::iter::once(&module.global_expressions).chain(
        module
            .functions
            .iter()
            .map(|(_, function)| &function.expressions),
    ) {
        for (_, expression) in expressions.iter() {
            match expression {
                E::Compose { ty, components } if *ty == surface => {
                    bits.push(literal(expressions, components[9], &module).unwrap())
                }
                E::ZeroValue(ty) if *ty == surface => bits.push(0),
                _ => (),
            }
        }
    }
    bits.sort_unstable();
    bits.dedup();
    bits
}
#[test]
fn all_eight_optical_connection_subsets_read_raw_parameters_and_keep_exact_bits() {
    for mask in 0..8 {
        let names = ["specular_factor", "specular_color", "ior"];
        let arguments = names
            .iter()
            .enumerate()
            .filter(|(index, _)| mask & (1 << index) != 0)
            .map(|(_, name)| format!("{name}=param(\"{name}\")"))
            .collect::<Vec<_>>()
            .join(",");
        let program = compile(&format!(
            "def material():\n    return surface({arguments})\n"
        ));
        assert_eq!(connected(&program), [mask << 6]);
        let restored =
            crate::compile_material_program(&program.artifact(), "optics-cold.wgsl").unwrap();
        assert_eq!(program.digest(), restored.digest());
        assert_eq!(program.texture_mask(), 0, "原始参数读取不制造贴图需求");
    }
}
#[test]
fn raw_and_effective_field_types_keep_semantics_and_finite_illegal_domains_compile() {
    compile(
        "def material():\n    return surface(specular_factor=-0.25,specular_color=vec3(-1.0,2.0,3.0),ior=0.5)\n",
    );
    compile(
        "def shade()->Surface:\n    return surface(specular_factor=param(\"specular_factor\"),specular_color=param(\"specular_color\"),ior=param(\"ior\"))\ndef material():\n    s=shade()\n    return surface(specular_factor=s.specular_factor,specular_color=s.specular_color,ior=s.ior)\n",
    );
    for (source, error) in [
        (
            "def material():\n    return surface(specular_color=param(\"base_color\"))",
            "类型不匹配",
        ),
        (
            "def material():\n    return surface(specular_factor=vec3(1.0))",
            "类型不匹配",
        ),
        (
            "def material():\n    return surface(ior=True)",
            "类型不匹配",
        ),
        (
            "def material():\n    return surface(base_color=param(\"named_parameters\"))",
            "未知材质参数",
        ),
        (
            "A=param(\"ior\")\ndef material():\n    return surface()",
            "定义期",
        ),
    ] {
        reject(source, error);
    }
}
#[test]
fn new_raw_parameters_remain_instance_varying_for_shared_derivative_analysis() {
    let source = "def material():\n    value=0.0\n    if param(\"ior\")>1.0:\n        value=dpdx(uv().x)\n    return surface(roughness=value)\n";
    let error = crate::compile_python(source, "ior-effect.xsl").unwrap_err();
    assert!(error.message.contains("非一致控制流"), "{error}");
    assert_eq!(error.line, 4);
}
