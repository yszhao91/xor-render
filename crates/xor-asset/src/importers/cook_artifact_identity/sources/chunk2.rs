//! E78真实玻璃/源metric/十二槽及拆分叶加入同一producer源码摘要。
use sha2::{Digest, Sha256};
pub(super) fn feed(h: &mut Sha256) {
    h.update(include_bytes!("../../material_payload/layers.rs"));
    h.update(include_bytes!("../../material_payload/textures.rs"));
    h.update(include_bytes!("../../model_importer/glass.rs"));
    h.update(include_bytes!("../../model_importer/glass/raw.rs"));
    h.update(include_bytes!(
        "../../model_importer/payload/schema/glass.rs"
    ));
    h.update(include_bytes!(
        "../../model_importer/payload/schema/material.rs"
    ));
    h.update(include_bytes!("../../model_importer/types/glass.rs"));
    h.update(include_bytes!("../../model_importer/types/layers.rs"));
    h.update(include_bytes!("../../../transmission.rs"));
    h.update(include_bytes!("../../../transmission/coordinates.rs"));
    h.update(include_bytes!("../../../transmission/parameters.rs"));
    h.update(include_bytes!("../../../transmission/samplers.rs"));
    h.update(include_bytes!("../../../transmission/textures.rs"));
    h.update(include_bytes!("../../../volume.rs"));
    h.update(include_bytes!("../../../volume/author.rs"));
    h.update(include_bytes!("../../../volume/coordinates.rs"));
    h.update(include_bytes!("../../../volume/distance.rs"));
    h.update(include_bytes!("../../../volume/parameters.rs"));
    h.update(include_bytes!("../../../volume/samplers.rs"));
    h.update(include_bytes!("../../../volume/textures.rs"));
    h.update(include_bytes!("../../../volume/transform.rs"));
}
