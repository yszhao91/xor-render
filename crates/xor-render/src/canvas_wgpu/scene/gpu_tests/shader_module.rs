//! 语言产物实际GPU整数门；不代表生产Host、FrameGraph作者入口或Cook已完成。
mod execution;
mod fixture;
pub(super) mod language_support;
mod ownership;
mod report;
use std::sync::Arc;
use xor_xsl::shader_module::{CompiledShaderModule, ShaderModuleStage};

#[test]
#[ignore = "实际GPU专项：Native完整Module与独立u32 oracle"]
fn shader_module_native_compute_matches_integer_oracle() {
    let source = include_str!("shader_module/native.wgsl");
    let program = xor_xsl::shader_module::compile_shader_module(
        source,
        "native-module.wgsl",
        &Default::default(),
    )
    .unwrap();
    run("native", source, program);
}

#[test]
#[ignore = "实际GPU专项：Python声明Module与独立u32 oracle"]
fn shader_module_python_compute_matches_integer_oracle() {
    let source = include_str!("shader_module/python.xsl");
    let program =
        xor_xsl::frontend::compile_python_module(source, "python-module.xsl", &Default::default())
            .unwrap();
    run("python", source, program);
}

fn run(language: &str, author: &str, program: Arc<CompiledShaderModule>) {
    report::sources(language, author, &program);
    let context = fixture::context();
    let reflection = program.reflection();
    assert_eq!(reflection.entries.len(), 1);
    let entry = reflection
        .entries
        .iter()
        .find(|e| e.stage == ShaderModuleStage::Compute)
        .unwrap();
    assert_eq!(entry.workgroup_size, [8, 1, 1]);
    assert_eq!(entry.workgroup_size_overridable, [false; 3]);
    assert!(!entry.workgroup_storage_overridable);
    assert_eq!(entry.resources.len(), 3);
    assert_eq!(reflection.overrides.len(), 1);
    assert_eq!(reflection.overrides[0].id, Some(7));
    assert!(reflection.overrides[0].has_default);
    let entry_name = entry.name.clone();
    let counter = crate::canvas_wgpu::scene::material_programs::ProgramCounter::default();
    let programs = fixture::pipelines(&context, &program, &entry_name, &counter);
    assert_eq!(counter.live(), 2);
    let (budget, seed) =
        crate::canvas_wgpu::resource_budget::ResourceBudget::with_initial(1 << 20, 0);
    drop(seed);
    let mut rows = Vec::new();
    for (index, gain) in [3, 5].into_iter().enumerate() {
        let original = Arc::clone(&programs[index]);
        for count in [0, 1, 8, 19] {
            assert!(Arc::ptr_eq(&original, &programs[index]));
            rows.push(execution::case(
                language,
                &context,
                &budget,
                &programs[index],
                count,
                gain,
            ));
            assert_eq!(counter.live(), 2, "跨count只能复用两份真实特化PSO");
            assert_eq!(budget.used_bytes(), 0, "回读完成且全部实际读者释放后退款");
        }
    }
    drop(programs);
    assert_eq!(counter.live(), 0, "最后程序Owner释放原PSO数量票据");
    report::write(language, author, &program, &context, &entry_name, rows);
}
