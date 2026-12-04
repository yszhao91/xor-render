//! 两个纯 WGSL 库的同名函数、同名常量和真实消费闭包。
use super::*;
use crate::shader_module::control_flow;

const LIB_A: &str = include_str!("multi_library/library_a.wgsl");
const LIB_B: &str = include_str!("multi_library/library_b.wgsl");
const CONSUMER: &str = include_str!("multi_library/consumer.wgsl");
const A: [ShaderLibraryImport<'_>; 2] = [
    ShaderLibraryImport {
        placeholder: "import_a",
        export: "adjust",
    },
    ShaderLibraryImport {
        placeholder: "import_extra",
        export: "extra",
    },
];
const B: [ShaderLibraryImport<'_>; 1] = [ShaderLibraryImport {
    placeholder: "import_b",
    export: "adjust",
}];

fn compile_pair(options: &ShaderModuleOptions) -> (CompiledShaderLibrary, CompiledShaderLibrary) {
    let a = compile_shader_library(LIB_A, "库A.wgsl", &["adjust", "extra"], options).unwrap();
    let b = compile_shader_library(LIB_B, "库B.wgsl", &["adjust"], options).unwrap();
    (a, b)
}

fn calls(function: &naga::Function) -> Vec<naga::Handle<naga::Function>> {
    let mut result = Vec::new();
    control_flow::visit(&function.body, |statement| {
        if let naga::Statement::Call { function, .. } = statement {
            result.push(*function);
        }
    });
    result
}

fn has_u32(module: &naga::Module, function: naga::Handle<naga::Function>, expected: u32) -> bool {
    module.functions[function].expressions.iter().any(|(_, expression)| {
        let value = match expression {
            naga::Expression::Constant(constant) => {
                &module.global_expressions[module.constants[*constant].init]
            }
            value => value,
        };
        matches!(value, naga::Expression::Literal(naga::Literal::U32(value)) if *value == expected)
    })
}

#[test]
fn multi_library_uses_each_explicit_function_and_its_own_private_symbols() {
    let options = ShaderModuleOptions::default();
    let (a, b) = compile_pair(&options);
    let bindings = [
        ShaderLibraryBindings {
            library: &a,
            imports: &A,
        },
        ShaderLibraryBindings {
            library: &b,
            imports: &B,
        },
    ];
    let program =
        link_shader_libraries_compute_entry(CONSUMER, "消费者.wgsl", "main", &bindings, &options)
            .unwrap();
    let stage = specialize_shader_stage(&program, "main", &[], Default::default()).unwrap();
    let ir = stage.naga29_module();
    let [entry] = ir.entry_points.as_slice() else {
        panic!("保留唯一真实入口")
    };
    assert_eq!(entry.stage, naga::ShaderStage::Compute);
    assert_eq!(entry.workgroup_size, [1, 1, 1]);
    assert_eq!(stage.reflection().entries[0].resources.len(), 1);
    let [export_a, export_b, extra] = calls(&entry.function)
        .try_into()
        .expect("按原顺序调用三个导出");
    assert_ne!(export_a, export_b);
    assert_ne!(export_a, extra);
    let helper_a = calls(&ir.functions[export_a]);
    let helper_b = calls(&ir.functions[export_b]);
    assert_eq!(helper_a, calls(&ir.functions[extra]));
    assert_ne!(helper_a, helper_b);
    assert!(has_u32(ir, helper_a[0], 3));
    assert!(has_u32(ir, helper_b[0], 5));
    assert!(has_u32(ir, export_a, 7));
    assert!(has_u32(ir, export_b, 2));
    assert!(has_u32(ir, extra, 14));
    for sentinel in ["9001", "9002", "9003"] {
        assert!(!program.source().contains(sentinel));
    }
    let repeat =
        link_shader_libraries_compute_entry(CONSUMER, "消费者.wgsl", "main", &bindings, &options)
            .unwrap();
    assert_eq!(program.source(), repeat.source());
}

#[test]
fn multi_library_diagnostics_keep_the_consumer_span_and_explicit_library() {
    let options = ShaderModuleOptions::default();
    let (a, b) = compile_pair(&options);
    let check = |source: &str, imports_b: &[ShaderLibraryImport<'_>]| {
        link_shader_libraries_compute_entry(
            source,
            "消费者.wgsl",
            "main",
            &[
                ShaderLibraryBindings {
                    library: &a,
                    imports: &A,
                },
                ShaderLibraryBindings {
                    library: &b,
                    imports: imports_b,
                },
            ],
            &options,
        )
        .unwrap_err()
    };
    let duplicate = ShaderLibraryImport {
        placeholder: "import_a",
        ..B[0]
    };
    let error = check(CONSUMER, &[duplicate]);
    assert_eq!(error.kind, ShaderModuleDiagnosticKind::Reflection);
    assert_eq!((&*error.filename, error.line), ("消费者.wgsl", 1));
    assert!(error.message.contains("重复"));

    let dead = CONSUMER.replace(
        "output_words[1] = import_b(seed);",
        "output_words[1] = seed;",
    );
    let error = check(&dead, &B);
    assert_eq!(error.kind, ShaderModuleDiagnosticKind::Reflection);
    assert_eq!((&*error.filename, error.line), ("消费者.wgsl", 5));
    assert!(error.message.contains("调用闭包"));

    let wrong_library = ShaderLibraryImport {
        export: "extra",
        ..B[0]
    };
    let error = check(CONSUMER, &[wrong_library]);
    assert_eq!(error.kind, ShaderModuleDiagnosticKind::Reflection);
    assert_eq!((&*error.filename, error.line), ("消费者.wgsl", 5));
    assert!(error.message.contains("库B.wgsl"));
    assert!(error.message.contains("未显式导出"));

    let incompatible = CONSUMER
        .replace("import_b(value: u32)", "import_b(value: i32)")
        .replace("return value + 9002u;", "return u32(value) + 9002u;")
        .replace("import_b(seed)", "import_b(i32(seed))");
    let error = check(&incompatible, &B);
    assert_eq!(error.kind, ShaderModuleDiagnosticKind::Stage);
    assert_eq!((&*error.filename, error.line), ("消费者.wgsl", 5));
    assert!(error.message.contains("库B.wgsl"));
    assert!(error.message.contains("签名"));
}
