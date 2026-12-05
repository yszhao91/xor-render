//! 两个有限资源GPU合同；独立Native与Python均对规范定义的CPU oracle，不冒生产Host。
mod capture;
mod fixture;
mod graphics;
mod report;
mod storage_image;
use std::sync::Arc;
use xor_xsl::shader_module::CompiledShaderModule;

const GRAPHICS_PYTHON: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../xor-xsl/src/python/lowering/tests/module/resources/graphics.xsl"
));
const STORAGE_PYTHON: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../xor-xsl/src/python/lowering/tests/module/resources/storage_image.xsl"
));

fn compile(language: &str, author: &str) -> Arc<CompiledShaderModule> {
    if language == "python" {
        xor_xsl::frontend::compile_python_module(author, "resource-author.xsl", &Default::default())
            .unwrap()
    } else {
        xor_xsl::shader_module::compile_shader_module(
            author,
            "resource-author.wgsl",
            &Default::default(),
        )
        .unwrap()
    }
}

#[test]
#[ignore = "真实GPU：Native Vertex/Fragment纹理到附件"]
fn shader_resources_native_graphics_matches_texture_oracle() {
    graphics::run("native", include_str!("shader_resources/graphics.wgsl"));
}
#[test]
#[ignore = "真实GPU：Python Vertex/Fragment纹理到附件"]
fn shader_resources_python_graphics_matches_texture_oracle() {
    graphics::run("python", GRAPHICS_PYTHON);
}
#[test]
#[ignore = "真实GPU：Native整数StorageImage与边界guard"]
fn shader_resources_native_storage_image_matches_integer_oracle() {
    storage_image::run(
        "native",
        include_str!("shader_resources/storage_image.wgsl"),
    );
}
#[test]
#[ignore = "真实GPU：Python整数StorageImage与边界guard"]
fn shader_resources_python_storage_image_matches_integer_oracle() {
    storage_image::run("python", STORAGE_PYTHON);
}
