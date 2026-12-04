//! E80新层producer实际源身份；仍原cache/receipt发布权威。
use sha2::{Digest, Sha256};
pub(super) fn feed(h: &mut Sha256) {
    // 冷几何完成与无贴图退化面算法属于真实 producer；修复后不得复用旧产物。
    h.update(include_bytes!(
        "../../model_importer/geometry/completion.rs"
    ));
    h.update(include_bytes!(
        "../../model_importer/geometry/untextured.rs"
    ));
    h.update(include_bytes!("../../../anisotropy.rs"));
    h.update(include_bytes!("../../../anisotropy/author.rs"));
    h.update(include_bytes!("../../../anisotropy/coordinates.rs"));
    h.update(include_bytes!("../../../anisotropy/parameters.rs"));
    h.update(include_bytes!("../../../anisotropy/samplers.rs"));
    h.update(include_bytes!("../../../anisotropy/textures.rs"));
    h.update(include_bytes!("../../../sheen.rs"));
    h.update(include_bytes!("../../../sheen/author.rs"));
    h.update(include_bytes!("../../../sheen/coordinates.rs"));
    h.update(include_bytes!("../../../sheen/parameters.rs"));
    h.update(include_bytes!("../../../sheen/samplers.rs"));
    h.update(include_bytes!("../../../sheen/textures.rs"));
    h.update(include_bytes!("../../model_importer/surface_layers.rs"));
    h.update(include_bytes!(
        "../../model_importer/surface_layers/anisotropy.rs"
    ));
    h.update(include_bytes!(
        "../../model_importer/surface_layers/common.rs"
    ));
    h.update(include_bytes!(
        "../../model_importer/surface_layers/sheen.rs"
    ));
    h.update(include_bytes!(
        "../../model_importer/types/surface_layers.rs"
    ));
    h.update(include_bytes!(
        "../../model_importer/payload/schema/surface_layers.rs"
    ));
    h.update(include_bytes!("../../material_payload/surface_layers.rs"));
}
