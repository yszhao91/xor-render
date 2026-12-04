//! 三角网格算法与拓扑操作。

mod catmull_attributes;
mod catmull_clark;
mod primitives;
mod railway;
mod simplification;
mod subdivision;

pub use catmull_attributes::{
    CatmullClarkAttributeBudget, CatmullClarkAttributeError, CatmullClarkAttributeLimits,
    CatmullClarkAttributedResult, CatmullClarkAttributes, subdivide_catmull_clark_with_attributes,
};
pub use catmull_clark::{
    CatmullClarkError, CatmullClarkLimits, CatmullClarkOptions, CatmullClarkReport,
    CatmullClarkResult, IndexedPolygonMesh3, subdivide_catmull_clark,
};

pub use primitives::{
    CapsuleMesh, CapsuleMeshError, CapsuleMeshLimits, CapsuleMeshVertex, tessellate_capsule,
};
pub use railway::{
    RailwayTrackChunk, RailwayTrackError, RailwayTrackLimits, RailwayTrackMesh,
    RailwayTrackOptions, generate_railway_track,
};

pub use simplification::{
    IndexedTriangleMesh3, MeshSimplificationError, MeshSimplificationLimits,
    MeshSimplificationOptions, MeshSimplificationReport, MeshSimplificationResult,
    simplify_indexed_triangle_mesh,
};
pub use subdivision::{
    LoopSubdivisionError, LoopSubdivisionLimits, LoopSubdivisionOptions, LoopSubdivisionReport,
    LoopSubdivisionResult, subdivide_loop_triangles,
};
