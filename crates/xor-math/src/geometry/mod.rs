//! RCMG 三维几何查询的 Xor 稳定门面；Xor 空间长度统一以 m 传入，不拥有场景实体、拾取状态或空间索引。
mod batch;
mod mesh;
pub use batch::{
    RayQueryError, RayQueryLimits, RayTarget3, RayTargetHit, RayTargetKind, ray_query,
};
pub use mesh::{
    TriangleMeshRayHit, TriangleMeshRayQueryError, TriangleMeshRayQueryLimits, ray_triangle_mesh,
};
pub use rcmg_game::volume::sdf::{box_sdf, sphere as sphere_sdf};
pub use rcmg_geometry::ray_query::{
    Ray3, RayError, RayHit, ray_aabb, ray_plane, ray_sphere, ray_triangle,
};
pub use rcmg_geometry::{Capsule, SignedWinding, WindingError, winding_number};

#[cfg(test)]
#[path = "mesh_tests.rs"]
mod mesh_tests;
#[cfg(test)]
mod tests;
