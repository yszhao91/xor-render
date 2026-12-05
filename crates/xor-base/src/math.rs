//! `xor-base::math` 作为兼容门面，统一对外沿用 `xor-math`（RCMG 封装）。
//! 任何新代码请直接依赖 `xor-math` 或更底层的 `rcmg-*`。

pub use xor_math::{Quat, Vec3};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_vec3_alias() {
        let vec = Vec3::new(1.0, 2.0, 3.0);
        assert_eq!(vec.x, 1.0);
        assert_eq!(vec.y, 2.0);
        assert_eq!(vec.z, 3.0);
    }

    #[test]
    fn test_quat_alias() {
        let q = Quat::from_xyzw(0.0, 0.0, 0.0, 1.0);
        assert_eq!(q.x, 0.0);
        assert_eq!(q.y, 0.0);
        assert_eq!(q.z, 0.0);
        assert_eq!(q.w, 1.0);
    }
}
