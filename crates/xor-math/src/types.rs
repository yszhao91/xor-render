//! RCMG 类型到 Xor 公共命名的集中映射。

pub use rcmg_core::{
    FloatScalar, Mat2, Mat3, Mat4, Quat, Scalar, SignedScalar, XY, XYA, XYZ, XYZA, XYZW,
};
pub use rcmg_game::{
    AABB, ClipDepthRange, Frustum, FrustumBuildError, NEG_X, NEG_Y, NEG_Z, OrthographicCamera,
    PerspectiveCamera, Plane, Ray, Transform,
};

pub type Vec2 = XY<f32>;
pub type Vec3 = XYZ<f32>;
pub type Vec4 = XYZW<f32>;
pub type Vec3A = XYZA<f32>;

pub type DVec2 = XY<f64>;
pub type DVec3 = XYZ<f64>;
pub type DVec4 = XYZW<f64>;

pub type IVec2 = XY<i32>;
pub type IVec3 = XYZ<i32>;
pub type UVec2 = XY<u32>;
pub type UVec3 = XYZ<u32>;
