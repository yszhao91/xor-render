//! 网格目录按共享bank身份与子槽描述比较；不调用Arc<[u32]>的深比较。
use crate::production::{RenderMeshAsset, RenderSubmesh};
use std::sync::Arc;

pub(super) fn same(a: &RenderMeshAsset, b: &RenderMeshAsset) -> bool {
    a.key == b.key
        && a.revision == b.revision
        && Arc::ptr_eq(&a.vertices, &b.vertices)
        && Arc::ptr_eq(&a.indices, &b.indices)
        && optional_owner_same(&a.uv1, &b.uv1)
        && optional_owner_same(&a.animation, &b.animation)
        && super::same(&a.submeshes, &b.submeshes, submesh_same)
}
fn submesh_same(a: &RenderSubmesh, b: &RenderSubmesh) -> bool {
    a.primitive == b.primitive
        && a.index_start == b.index_start
        && a.index_count == b.index_count
        && a.material_slot == b.material_slot
        && a.uv1_available == b.uv1_available
        && a.tangent_tex_coord == b.tangent_tex_coord
        && a.volume_transform == b.volume_transform
        && a.default_material == b.default_material
        && optional_owner_same(&a.edge_indices, &b.edge_indices)
}
fn optional_owner_same<T: ?Sized>(a: &Option<Arc<T>>, b: &Option<Arc<T>>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => Arc::ptr_eq(a, b),
        (None, None) => true,
        _ => false,
    }
}
