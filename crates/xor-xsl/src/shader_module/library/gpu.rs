//! 将已验证链接结果交根代理有界保存。GPU 仍沿 xsl 正常 App / Runtime 入口。
use super::*;
use std::io::Write;

#[test]
#[ignore = "由根代理对本次真实构建产物显式执行并保存生成WGSL；本测试不启动GPU"]
fn export_linked_workspace_fixture() {
    let dir = std::env::var_os("XOR_SHADER_LIBRARY_FIXTURE_DIR").expect("显式设置新证据目录");
    let dir = std::path::PathBuf::from(dir);
    assert!(dir.is_absolute() && dir.is_dir());
    let library_source = "fn triple(value: u32) -> u32 { return value * 3u + 7u; }";
    let consumer = "fn imported(value:u32)->u32 { return value + 9009u; }\n@group(0) @binding(0) var<storage,read_write> output:array<u32>;\n@compute @workgroup_size(1) fn main() { output[0]=imported(output[0]); }";
    let options = ShaderModuleOptions::default();
    let library = compile_shader_library(library_source, "库.wgsl", &["triple"], &options).unwrap();
    let imports = [ShaderLibraryImport {
        placeholder: "imported",
        export: "triple",
    }];
    let program =
        link_shader_library(consumer, "消费者.wgsl", &library, &imports, &options).unwrap();
    let mut source = std::fs::File::create_new(dir.join("linked-library.wgsl")).unwrap();
    source.write_all(program.source().as_bytes()).unwrap();
}
