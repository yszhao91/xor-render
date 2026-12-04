//! 只读取固定生产捕获与原Python作者；不重写Host，不把writer输出当作者再解析。
use super::*;
use crate::native_wgsl::{self, SurfaceHostLimits};
use crate::shader_module::ShaderModuleTarget;
use serde_json::Value;
use std::{path::Path, sync::Arc};
const CAPTURE_SHA: &str = "72f012f899bdea317858fec0a25fc0830f1401a8c97438528872405845392009";
const DOMAINS: [&str; 4] = [
    "Storage/Main",
    "Storage/AOV",
    "Attributes/Main",
    "Attributes/AOV",
];
fn read(path: &Path, max: usize) -> Vec<u8> {
    assert!(path.metadata().unwrap().len() <= max as u64);
    let bytes = std::fs::read(path).unwrap();
    assert!(bytes.len() <= max);
    bytes
}
fn artifact(case: &Value, suffix: &str) -> String {
    let entries = case["artifacts"].as_array().unwrap();
    assert_eq!(entries.len(), 4);
    let matches = entries
        .iter()
        .filter(|row| row["path"].as_str().unwrap().ends_with(suffix))
        .collect::<Vec<_>>();
    assert_eq!(matches.len(), 1);
    let row = matches[0];
    let bytes = read(Path::new(row["path"].as_str().unwrap()), 1024 * 1024);
    assert_eq!(bytes.len() as u64, row["bytes"].as_u64().unwrap());
    assert_eq!(hash(&bytes), row["sha256"].as_str().unwrap());
    String::from_utf8(bytes).unwrap()
}
pub(super) fn snapshots() -> (String, Vec<Snapshot>) {
    let input = std::env::var_os(CAPTURE_ENV).expect("须设置真实捕获清单路径");
    let raw = read(Path::new(&input), 64 * 1024);
    let capture_sha = hash(&raw);
    assert_eq!(capture_sha, CAPTURE_SHA, "不能换toy输入冒真实生产Host");
    let capture: Value = serde_json::from_slice(&raw).unwrap();
    assert_eq!(capture["schema"], "XOR_OIL_DETERMINISM_CAPTURE_INPUTS_V1");
    let cases = capture["inputs"].as_array().unwrap();
    assert_eq!(cases.len(), 4);
    let python_path = std::env::var_os(PYTHON_ENV).expect("须设置原Python作者路径");
    let python = String::from_utf8(read(Path::new(&python_path), 64 * 1024)).unwrap();
    assert_eq!(
        hash(python.as_bytes()),
        "49d7c6fa95cccdcc7d2722652743ecd28fd99e949ec4acb2fc33784726642365",
        "原Python作者必须与捕获相符"
    );
    let mut snapshots = Vec::new();
    for (case, domain) in cases.iter().zip(DOMAINS) {
        assert_eq!(case["domain"], domain);
        let event = read(
            Path::new(case["link_event_path"].as_str().unwrap()),
            64 * 1024,
        );
        assert_eq!(hash(&event), case["link_event_sha256"].as_str().unwrap());
        let author = artifact(case, ".author.wgsl");
        let host = artifact(case, ".host.wgsl");
        let interface: Arc<crate::MaterialParameterInterface> =
            serde_json::from_str(&artifact(case, ".interface.json")).unwrap();
        let bindings: Value = serde_json::from_str(&artifact(case, ".bindings.json")).unwrap();
        assert_eq!(
            bindings,
            serde_json::json!({"material_bridge":"xsl_host_material_bridge","parameters":[],"textures":[]})
        );
        let bits = case["target_naga29_bits"].as_u64().unwrap();
        assert_eq!(bits, 268472320, "保原真实目标；CPU不冒设备资格");
        let target = ShaderModuleTarget::from_naga29_bits(bits).unwrap();
        let q = &case["limits"];
        let limits = SurfaceHostLimits {
            max_source_bytes: q["max_source_bytes"].as_u64().unwrap().try_into().unwrap(),
            max_ir_items: q["max_ir_items"].as_u64().unwrap().try_into().unwrap(),
            max_entry_points: q["max_entry_points"].as_u64().unwrap().try_into().unwrap(),
            max_resources: q["max_resources"].as_u64().unwrap().try_into().unwrap(),
        };
        assert_eq!(limits, SurfaceHostLimits::default());
        for language in ["native", "python"] {
            // 每轮、每case重新编译；原捕获program digest属于旧fingerprint，不能当新编译身份。
            let compiled = if language == "native" {
                Arc::new(crate::CompiledMaterialProgram::Wgsl(
                    native_wgsl::compile(
                        &author,
                        "stable-author.wgsl",
                        &native_wgsl::NativeWgslOptions {
                            interface: interface.clone(),
                            ..Default::default()
                        },
                    )
                    .unwrap(),
                ))
            } else {
                crate::compile_python(&python, "stable-author.xsl").unwrap()
            };
            let program = compiled.as_wgsl().unwrap();
            assert_eq!(
                program.author_source(),
                author,
                "Python必须重建实际捕获作者原字节"
            );
            let iface = native_wgsl::host_interface(program).unwrap();
            assert_eq!(
                iface.bindings.material_bridge,
                bindings["material_bridge"].as_str().unwrap()
            );
            assert!(iface.bindings.parameters.is_empty() && iface.bindings.textures.is_empty());
            let rebuilt = host.clone();
            let linked =
                native_wgsl::link_host(program, &rebuilt, &iface.bindings, target, limits).unwrap();
            let ir = format!("{linked:#?}");
            let wgsl =
                native_wgsl::link_host_wgsl(program, &rebuilt, &iface.bindings, target, limits)
                    .unwrap();
            snapshots.push(Snapshot {
                case_index: snapshots.len(),
                domain: domain.into(),
                language: language.into(),
                target_naga_bits: bits,
                author_sha256: hash(author.as_bytes()),
                frontend_source_sha256: hash(if language == "python" {
                    python.as_bytes()
                } else {
                    author.as_bytes()
                }),
                host_sha256: hash(rebuilt.as_bytes()),
                ir,
                wgsl,
            });
        }
    }
    (capture_sha, snapshots)
}
