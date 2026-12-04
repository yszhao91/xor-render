//! 有效IR的阶段分测；ignored且不改生产路径，不把短源码等同于更快或GPU帧时。
use super::*;
use sha2::{Digest, Sha256};
use std::time::Instant;

#[test]
#[ignore = "有限CPU归因：同图Root单进程执行并保原始stdout；不是GPU性能验收"]
fn valid_dag_and_long_function_measure_naga_and_uniformity_separately() {
    for depth in [4, 6, 8, 10, 12] {
        for fanout in [1, 2] {
            measure(
                &format!("dag-depth{depth}-fanout{fanout}"),
                &dag(depth, fanout),
            );
        }
    }
    for writes in [32, 128, 512] {
        measure(
            &format!("long-function-writes{writes}"),
            &long_function(writes),
        );
    }
}
fn measure(label: &str, source: &str) {
    let started = Instant::now();
    let module = naga_core::parse(source, naga::valid::Capabilities::empty()).unwrap();
    let parse_ns = started.elapsed().as_nanos();
    let started = Instant::now();
    let info = naga_core::validate(&module, naga::valid::Capabilities::empty()).unwrap();
    let naga_validate_ns = started.elapsed().as_nanos();
    std::hint::black_box(&info);
    let started = Instant::now();
    let result = crate::shader_module::uniformity::validate_module(&module);
    let uniformity_ns = started.elapsed().as_nanos();
    println!(
        "{}",
        serde_json::json!({
            "label":label,"source_bytes":source.len(),
            "source_sha256":format!("{:x}",Sha256::digest(source.as_bytes())),
            "ir_items":ir::ir_items(&module),"functions":module.functions.len(),
            "entry_points":module.entry_points.len(),"target_naga29_bits":ShaderModuleTarget::baseline().naga29_bits(),
            "parse_ns":parse_ns,"naga_validate_ns":naga_validate_ns,"uniformity_ns":uniformity_ns,
            "uniformity_ok":result.is_ok(),"error":result.as_ref().err().map(|(_,e)|e),
            "scope":"same validated IR; cold CPU microbenchmark, no WGPU/driver/PSO timing",
        })
    );
    result.unwrap();
}
fn dag(depth: usize, fanout: usize) -> String {
    let mut source = "fn helper0(v:u32)->u32{return v+1u;}\n".to_string();
    for i in 1..=depth {
        let previous = i - 1;
        source.push_str(&format!(
            "fn helper{i}(v:u32)->u32{{let a=helper{previous}(v);"
        ));
        if fanout == 2 {
            source.push_str(&format!("let b=helper{previous}(v+1u);return a+b;}}\n"));
        } else {
            source.push_str("return a+(v+1u); }\n");
        }
    }
    source.push_str(&format!("@compute @workgroup_size(8) fn main(@builtin(local_invocation_index) lane:u32){{let result=helper{depth}(lane);workgroupBarrier();}}"));
    source
}
fn long_function(writes: usize) -> String {
    let mut source = "@compute @workgroup_size(8) fn main(@builtin(local_invocation_index) lane:u32){var value=lane;\n".to_string();
    for i in 0..writes {
        source.push_str(&format!("value=value+{}u;\n", i + 1));
    }
    source.push_str("workgroupBarrier();}");
    source
}

#[test]
#[ignore = "真实Attrs导出CPU重放：Root同图单进程运行；不建Device、不重写link/计时生产算法"]
fn actual_exported_hosts_measure_core_phases() {
    let root = std::path::PathBuf::from(
        std::env::var_os("XOR_XSL_HOST_REPLAY_DIR").expect("必须指定C已导出且保持只读的4Host目录"),
    );
    let report = std::fs::read_to_string(root.join("report.json")).unwrap();
    let report: serde_json::Value = serde_json::from_str(&report).unwrap();
    assert_eq!(report["schema"], "XOR_NATIVE_SURFACE_HOST_CPU_EXPORT_V1");
    assert_eq!(
        report["common"]["target_naga29_bits"],
        ShaderModuleTarget::baseline().naga29_bits()
    );
    let max_bytes = 1_048_576usize;
    for name in [
        "main-windfalse",
        "main-windtrue",
        "aov-windfalse",
        "aov-windtrue",
    ] {
        // 只重放固定诊断快照；额外读一个字节检出超额，不进入公开作者64KiB准入路径。
        use std::io::Read;
        let file = std::fs::File::open(root.join(format!("{name}.wgsl"))).unwrap();
        let mut source = String::new();
        file.take(max_bytes as u64 + 1)
            .read_to_string(&mut source)
            .unwrap();
        assert!(source.len() <= max_bytes, "Host超过原内部1MiB额度");
        let case = report["cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|v| v["name"] == name)
            .unwrap();
        assert_eq!(case["host"]["bytes"], source.len());
        assert_eq!(
            case["host"]["sha256"],
            format!("{:x}", Sha256::digest(source.as_bytes()))
        );
        measure(&format!("actual-host-{name}"), &source);
    }
}
