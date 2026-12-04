//! 发布包保存共同WGSL程序；Python作者与XMT路径不构成运行时解码依赖。
use super::*;

#[test]
fn current_typed_python_keeps_control_and_imports_without_author_files() {
    let source = String::from(
        r#"
def accumulate(count: int) -> float:
    result = 0.0
    for index in range(count):
        if index > 1:
            result += float(index) * 0.125
    return result

def material():
    count = int(param("roughness") * 4.0)
    value = texture("base_color").rgb * accumulate(count) + vec3(time_seconds() * 0.125)
    return surface(emissive=value, roughness=texture("sheen_roughness").a)
"#,
    );
    let program = xor_xsl::compile_xsl(&source, "author-source-that-does-not-exist.xsl").unwrap();
    assert!(program.as_wgsl().unwrap().reflection().has_loops);
    assert!(program.uses_time_seconds());
    let expected_digest = program.digest();
    let generated = program.as_wgsl().unwrap().author_source().to_owned();
    let assets = RenderAssetSnapshot {
        materials: vec![material_program::base("typed-python", program.clone())],
        ..Default::default()
    };
    let limits = RenderAssetPackageLimits::default();
    let encoded = encode_render_asset_package(&assets, &Default::default(), limits).unwrap();
    assert_eq!(
        u32::from_le_bytes(encoded.metadata()[8..12].try_into().unwrap()),
        crate::production::RENDER_ASSET_PACKAGE_VERSION
    );
    assert_eq!(
        &encoded.metadata()[12..16],
        &[0; 4],
        "没有伪造新feature flag"
    );
    drop(source);
    drop(program);
    drop(assets);
    // 无作者/项目输入、无可信IR反序列化；Reader按同一ABI+源码预算冷编译包内Artifact。
    let decoded =
        decode_render_asset_package(encoded.metadata(), encoded.payload(), limits).unwrap();
    let restored = decoded.assets.materials[0].surface_program().unwrap();
    assert_eq!(restored.digest(), expected_digest);
    assert_eq!(restored.texture_mask(), 1 | (1 << 14));
    assert!(
        restored.uses_time_seconds(),
        "包内重新编译必须保真实时间消费资格"
    );
    assert!(
        restored.as_graph().is_none(),
        "Python不能在包内重新退回旧DAG"
    );
    let module = restored.as_wgsl().unwrap();
    assert!(module.reflection().has_loops);
    assert_eq!(module.author_source(), generated);
    assert_eq!(
        decoded.stats.decoded_unique_payload_bytes,
        encoded.stats().decoded_unique_payload_bytes
    );
    let again = encode_render_asset_package(&decoded.assets, &decoded.options, limits).unwrap();
    assert_eq!(again.metadata(), encoded.metadata());
    assert_eq!(again.payload(), encoded.payload());
}
