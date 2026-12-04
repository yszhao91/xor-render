//! 只读CPU冷Host导出；沿原Main/AOV纯装配，不建Device或改生产链接/计时算法。
use super::*;
use sha2::{Digest, Sha256};
use std::{fs, io::Write, path::Path};
use web_time::Instant;
use xor_xsl::{native_wgsl::SurfaceHostBindings, shader_module::ShaderModuleTarget};

// 原capacity/programs::compile(1,false)的逐字Python源码；不借GPU夹具重建材质算法。
const FRONTEND: &str = "def material():\n    return surface(emissive=vec3(0.1328125,0.2734375,0.53125),roughness=0.375)\n";
fn write(root: &Path, name: &str, bytes: &[u8]) -> serde_json::Value {
    let path = root.join(name);
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .unwrap();
    file.write_all(bytes).unwrap();
    serde_json::json!({"path":path,"bytes":bytes.len(),"sha256":format!("{:x}",Sha256::digest(bytes))})
}
fn bindings(value: &SurfaceHostBindings) -> serde_json::Value {
    serde_json::json!({
        "material_bridge":value.material_bridge,
        "textures":value.textures.iter().map(|v|serde_json::json!({
            "slot":v.slot.ordinal(),"operation":format!("{:?}",v.operation),"name":v.name
        })).collect::<Vec<_>>(),
        "parameters":value.parameters.iter().map(|v|serde_json::json!({
            "parameter_name":v.parameter_name,"slot":v.slot,
            "value_type":v.value_type.wgsl_type_name(),"name":v.name
        })).collect::<Vec<_>>()
    })
}
fn plan(
    program: &xor_asset::CompiledMaterialProgram,
    consumer: ProgramConsumer,
    wind: bool,
) -> ProgramShaderSource {
    let quality = crate::production::ProductionRendererConfig::default().specular_aa;
    let original = match consumer {
        ProgramConsumer::Main => {
            let source = super::super::super::pipeline::test_author_family_source(
                false, true, false, quality, 0, false, false, false,
            );
            super::super::append_sampling_bindings(source, 0)
        }
        ProgramConsumer::SurfaceRoughness => {
            super::super::super::surface_outputs::test_author_surface_source(
                false,
                true,
                false,
                crate::canvas::CanvasAuxiliaryOutputs {
                    depth: true,
                    normal_roughness: true,
                    object_id: true,
                    motion_vectors: false,
                },
                false,
                quality,
            )
        }
    };
    generate_one(program, consumer, 31)
        .unwrap()
        .apply(original, consumer, false)
        .unwrap()
        .map_host(|source| {
            let source = if wind {
                super::super::super::wind::shader::compose(source)
            } else {
                source
            };
            let source = if matches!(consumer, ProgramConsumer::Main) {
                super::super::super::fog::source::finalize(&source)
            } else {
                source
            };
            // 原alpha_coverage::source::compose对无此Storage声明的Attrs源必为原字节，
            // 无需猜真实Device的capable位；不声称本门捕获Storage Alpha开启族。
            assert!(!source.contains("var<storage, read> object_metadata:"));
            source
        })
}

#[test]
#[ignore = "CPU诊断导出：真实Attrs Main/AOV最终纯Host和原作者/接口；不是GPU/性能优化门"]
fn export_actual_native_surface_hosts_for_core_phase_measurement() {
    let root = std::path::PathBuf::from(
        std::env::var_os("XOR_XSL_HOST_EXPORT_DIR")
            .expect("需指定全新CPU诊断输出目录，禁止覆盖原验收"),
    );
    fs::create_dir(&root).unwrap();
    let program = xor_xsl::compile_xsl(FRONTEND, "actual-typed-python.xsl").unwrap();
    let native = program
        .as_wgsl()
        .expect("原Python程序必须实际降低为Native Surface IR");
    let interface = xor_xsl::native_wgsl::host_interface(native).unwrap();
    assert!(interface.bindings.textures.is_empty());
    assert!(interface.bindings.parameters.is_empty());
    let target = ShaderModuleTarget::baseline();
    let limits = xor_xsl::native_wgsl::SurfaceHostLimits::default();
    let common = serde_json::json!({
        "frontend":write(&root,"frontend.xsl",FRONTEND.as_bytes()),
        "author":write(&root,"author.wgsl",native.author_source().as_bytes()),
        "parameter_interface":write(&root,"interface.json",&serde_json::to_vec_pretty(native.parameter_interface()).unwrap()),
        "host_bindings":write(&root,"bindings.json",&serde_json::to_vec_pretty(&bindings(&interface.bindings)).unwrap()),
        "program_digest":program.digest(),"native_digest":native.digest(),
        "author_ir_items":native.reflection().ir_items,
        "compiler_fingerprint":xor_xsl::shader_module::compiler_fingerprint(),
        "target_naga29_bits":target.naga29_bits(),"naga_version":xor_xsl::shader_module::NAGA_VERSION,
        "target_scope":"显式baseline资格，非Adapter实际能力测量",
        "profile":{"storage":false,"full_environment":true,"shadow_cascades":false,
            "family":0,"layers":false,"ao":false,"local_shadows":false,
            "probes":false,"lightmaps":false,"specular_aa":"原ProductionRendererConfig::default"},
        "surface_host_limits":{"max_source_bytes":limits.max_source_bytes,"max_ir_items":limits.max_ir_items,
            "max_entry_points":limits.max_entry_points,"max_resources":limits.max_resources},
        "alpha_finalization":"原compose的无Storage object_metadata前置证明必为no-op；未复制Alpha算法"
    });
    let mut cases = Vec::new();
    for (name, consumer) in [
        ("main", ProgramConsumer::Main),
        ("aov", ProgramConsumer::SurfaceRoughness),
    ] {
        for wind in [false, true] {
            let name = format!("{name}-wind{wind}");
            let source = plan(&program, consumer, wind);
            let host = write(&root, &format!("{name}.wgsl"), source.host().as_bytes());
            // 在与真实工厂相同的SourcePlan终点调用同Core link；诊断不建ShaderModule。
            let started = Instant::now();
            let linked = source.into_gpu(Some(&program), Some(target)).unwrap();
            let elapsed = started.elapsed().as_nanos();
            let wgpu::ShaderSource::Naga(module) = linked else {
                panic!("CPU Native探针必须消费实际IR");
            };
            let module = module.into_owned();
            let snapshot = format!("{module:#?}");
            let ir = write(&root, &format!("{name}.ir-debug.txt"), snapshot.as_bytes());
            let resources = module
                .global_variables
                .iter()
                .filter_map(|(_, v)| v.binding.as_ref().map(|b| [b.group, b.binding]))
                .collect::<std::collections::BTreeSet<_>>();
            cases.push(serde_json::json!({
                "name":name,"wind":wind,"host":host,"linked_ir_debug":ir,
                "debug_scope":"单次真实IR观察，不是跨运行稳定身份/编译器摘要",
                "actual_link_cpu_ns":elapsed,"shader_module_created":false,
                "final_ir":{"types":module.types.len(),"functions":module.functions.len(),
                    "globals":module.global_variables.len(),"resources":resources,
                    "entry_points":module.entry_points.iter().map(|e|serde_json::json!({
                        "name":e.name,"stage":format!("{:?}",e.stage)
                    })).collect::<Vec<_>>()}
            }));
        }
    }
    write(&root,"report.json",&serde_json::to_vec_pretty(&serde_json::json!({
        "schema":"XOR_NATIVE_SURFACE_HOST_CPU_EXPORT_V1","common":common,"cases":cases,
        "scope":"原Attrs真实纯source装配/共同IR；无Device/PSO/GPU，无StorageAlpha或动态Motion来源声明",
        "measurement":"导出/格式化/文件写入在link计时之外；Link总窗不是Core各阶段归因"
    })).unwrap());
}
