use super::*;

pub(super) fn compiled(source: &str) -> Arc<xor_asset::CompiledMaterialProgram> {
    xor_xsl::compile_xsl(source, "actual-typed-python.xsl").unwrap()
}

pub(super) fn material(
    key: &str,
    surface: crate::production::RenderMaterialSurface,
    textures: RenderMaterialTextures,
    program: Arc<xor_asset::CompiledMaterialProgram>,
) -> RenderMaterialAsset {
    RenderMaterialAsset {
        named_parameters: Default::default(),
        key: key.into(),
        revision: 1,
        label: key.into(),
        surface,
        textures,
        program: Some(xor_asset::ReadyMaterialProgram::from_surface(program)),
    }
}

pub(super) fn bind(object: &mut CanvasSceneObject, key: &str) {
    object.material.use_inline = false;
    object.material.inline_graph = None;
    object.material.slots = vec![key.into()];
}

pub(super) fn visible(capture: &capture::Capture, count: usize) {
    let ids = capture.raw[2]
        .as_chunks::<4>()
        .0
        .iter()
        .map(|bytes| u32::from_le_bytes(*bytes))
        .filter(|id| *id != 0)
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(
        ids.len(),
        count,
        "所有参数/程序实例必须真正写入独立像素的AOV"
    );
}

pub(super) fn texture(
    key: &str,
    srgb: bool,
    width: u32,
    rgba: Vec<u8>,
) -> crate::production::RenderTextureAsset {
    crate::production::RenderTextureAsset {
        key: key.into(),
        revision: 1,
        srgb,
        cooked_bc7: None,
        mip_provenance: None,
        mips: vec![crate::production::RenderTextureMip {
            width,
            height: 1,
            rgba8: rgba.into(),
        }],
    }
}
