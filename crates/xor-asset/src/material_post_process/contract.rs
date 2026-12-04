//! ScenePost固定资源资格；实际格式、布局、设备能力及使用范围由原Graphics Host复验。
use super::PostProcessMaterialArtifact;
use xor_base::XorResult;
use xor_xsl::shader_module::{
    ShaderBufferAddressSpace, ShaderModuleReflection, ShaderModuleResourceKind as K,
    ShaderModuleStage, ShaderScalarKind, ShaderTextureClass, ShaderTextureDimension,
};

pub(super) fn validate(r: &ShaderModuleReflection, vertex: &str, fragment: &str) -> XorResult<()> {
    let fail = crate::shader_module_asset::wire::fail;
    PostProcessMaterialArtifact::validate_entries(vertex, fragment)?;
    let vs = r
        .entries
        .iter()
        .find(|e| e.name == vertex && e.stage == ShaderModuleStage::Vertex)
        .ok_or_else(|| fail("ScenePost缺实际Vertex入口"))?;
    let fs = r
        .entries
        .iter()
        .find(|e| e.name == fragment && e.stage == ShaderModuleStage::Fragment)
        .ok_or_else(|| fail("ScenePost缺实际Fragment入口"))?;
    // override准入由所选真实Stage特化决定；未选入口的无默认声明不能污染本域。
    if !vs.resources.is_empty() {
        return Err(fail("ScenePost全屏VS不能读取作者资源"));
    }
    for used in &fs.resources {
        if used.write || used.atomic {
            return Err(fail("ScenePost仅允许只读输入"));
        }
        let resource = &r.resources[used.resource_index];
        let valid = resource.group == 0
            && match (&resource.kind, resource.binding) {
                (
                    K::Texture {
                        dimension: ShaderTextureDimension::D2,
                        arrayed: false,
                        class:
                            ShaderTextureClass::Sampled {
                                kind: ShaderScalarKind::Float,
                                multisampled: false,
                            },
                    },
                    0 | 1,
                ) => true,
                (
                    K::Buffer {
                        address_space: ShaderBufferAddressSpace::Uniform,
                        layout,
                    },
                    2,
                ) => {
                    layout.minimum_size == Some(super::SCENE_POST_VIEW_BYTES)
                        && layout.runtime_array_stride.is_none()
                }
                _ => false,
            };
        if !valid {
            return Err(fail(
                "ScenePost仅接受G0的Color0/Depth1二维f32输入与48B View2 Uniform",
            ));
        }
    }
    if !fs.sampling_pairs.is_empty() {
        return Err(fail("当前ScenePost使用textureLoad，不提供Sampler"));
    }
    Ok(())
}
