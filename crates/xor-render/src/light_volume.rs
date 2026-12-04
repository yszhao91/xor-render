use xor_math::Quat;
/// 光照体积系统
///
/// 用于优化光照计算和剔除
use xor_math::Vec3;

/// 光照体积形状
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LightVolumeShape {
    /// 球形体积
    Sphere { radius: f32 },
    /// 圆锥体积（聚光灯）
    Cone { radius: f32, height: f32 },
    /// 盒形体积
    Box { half_extents: Vec3 },
}

/// 光照体积
#[derive(Debug, Clone)]
pub struct LightVolume {
    /// 体积形状
    shape: LightVolumeShape,
    /// 中心位置
    position: Vec3,
    /// 旋转（用于圆锥和盒形）
    rotation: Quat,
}

impl LightVolume {
    /// 创建球形光照体积
    pub fn sphere(position: Vec3, radius: f32) -> Self {
        Self {
            shape: LightVolumeShape::Sphere { radius },
            position,
            rotation: Quat::IDENTITY,
        }
    }

    /// 创建圆锥形光照体积
    pub fn cone(position: Vec3, rotation: Quat, radius: f32, height: f32) -> Self {
        Self {
            shape: LightVolumeShape::Cone { radius, height },
            position,
            rotation,
        }
    }

    /// 创建盒形光照体积
    pub fn box_volume(position: Vec3, rotation: Quat, half_extents: Vec3) -> Self {
        Self {
            shape: LightVolumeShape::Box { half_extents },
            position,
            rotation,
        }
    }

    /// 检查点是否在体积内
    pub fn contains_point(&self, point: Vec3) -> bool {
        match self.shape {
            LightVolumeShape::Sphere { radius } => self.position.distance(point) <= radius,
            LightVolumeShape::Cone { radius, height } => {
                // 将点转换到圆锥局部空间
                let local_point = self.rotation.inverse() * (point - self.position);

                // 检查高度
                if local_point.y < 0.0 || local_point.y > height {
                    return false;
                }

                // 检查半径（线性插值）
                let t = local_point.y / height;
                let cone_radius = radius * (1.0 - t);
                let distance =
                    (local_point.x * local_point.x + local_point.z * local_point.z).sqrt();

                distance <= cone_radius
            }
            LightVolumeShape::Box { half_extents } => {
                // 将点转换到盒子局部空间
                let local_point = self.rotation.inverse() * (point - self.position);

                local_point.x.abs() <= half_extents.x
                    && local_point.y.abs() <= half_extents.y
                    && local_point.z.abs() <= half_extents.z
            }
        }
    }

    /// 检查球体是否与体积相交
    pub fn intersects_sphere(&self, center: Vec3, radius: f32) -> bool {
        match self.shape {
            LightVolumeShape::Sphere {
                radius: light_radius,
            } => self.position.distance(center) <= light_radius + radius,
            LightVolumeShape::Cone { .. } | LightVolumeShape::Box { .. } => {
                // 简化：检查球心是否在扩展体积内
                let expanded_radius = radius;
                match self.shape {
                    LightVolumeShape::Cone {
                        radius: r,
                        height: h,
                    } => {
                        let local_point = self.rotation.inverse() * (center - self.position);
                        if local_point.y < -expanded_radius || local_point.y > h + expanded_radius {
                            return false;
                        }
                        let t = (local_point.y / h).clamp(0.0, 1.0);
                        let cone_radius = r * (1.0 - t) + expanded_radius;
                        let distance =
                            (local_point.x * local_point.x + local_point.z * local_point.z).sqrt();
                        distance <= cone_radius
                    }
                    LightVolumeShape::Box { half_extents } => {
                        let local_point = self.rotation.inverse() * (center - self.position);
                        let expanded = half_extents + Vec3::splat(expanded_radius);
                        local_point.x.abs() <= expanded.x
                            && local_point.y.abs() <= expanded.y
                            && local_point.z.abs() <= expanded.z
                    }
                    _ => false,
                }
            }
        }
    }

    /// 获取体积的包围球半径
    pub fn bounding_sphere_radius(&self) -> f32 {
        match self.shape {
            LightVolumeShape::Sphere { radius } => radius,
            LightVolumeShape::Cone { radius, height } => {
                // 圆锥的包围球半径
                (radius * radius + height * height).sqrt()
            }
            LightVolumeShape::Box { half_extents } => {
                // 盒子的包围球半径
                half_extents.length()
            }
        }
    }

    /// 获取位置
    pub fn position(&self) -> Vec3 {
        self.position
    }

    /// 设置位置
    pub fn set_position(&mut self, position: Vec3) {
        self.position = position;
    }

    /// 获取旋转
    pub fn rotation(&self) -> Quat {
        self.rotation
    }

    /// 设置旋转
    pub fn set_rotation(&mut self, rotation: Quat) {
        self.rotation = rotation;
    }

    /// 获取形状
    pub fn shape(&self) -> LightVolumeShape {
        self.shape
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sphere_volume() {
        let volume = LightVolume::sphere(Vec3::ZERO, 5.0);

        assert!(volume.contains_point(Vec3::ZERO));
        assert!(volume.contains_point(Vec3::new(3.0, 0.0, 0.0)));
        assert!(!volume.contains_point(Vec3::new(6.0, 0.0, 0.0)));
    }

    #[test]
    fn test_sphere_intersection() {
        let volume = LightVolume::sphere(Vec3::ZERO, 5.0);

        assert!(volume.intersects_sphere(Vec3::new(3.0, 0.0, 0.0), 1.0));
        assert!(volume.intersects_sphere(Vec3::new(6.0, 0.0, 0.0), 2.0));
        assert!(!volume.intersects_sphere(Vec3::new(10.0, 0.0, 0.0), 1.0));
    }

    #[test]
    fn test_cone_volume() {
        let volume = LightVolume::cone(Vec3::ZERO, Quat::IDENTITY, 5.0, 10.0);

        assert!(volume.contains_point(Vec3::new(0.0, 5.0, 0.0)));
        assert!(!volume.contains_point(Vec3::new(0.0, -1.0, 0.0)));
        assert!(!volume.contains_point(Vec3::new(0.0, 11.0, 0.0)));
    }

    #[test]
    fn test_box_volume() {
        let volume = LightVolume::box_volume(Vec3::ZERO, Quat::IDENTITY, Vec3::new(5.0, 5.0, 5.0));

        assert!(volume.contains_point(Vec3::ZERO));
        assert!(volume.contains_point(Vec3::new(4.0, 4.0, 4.0)));
        assert!(!volume.contains_point(Vec3::new(6.0, 0.0, 0.0)));
    }

    #[test]
    fn test_bounding_sphere_radius() {
        let sphere = LightVolume::sphere(Vec3::ZERO, 5.0);
        assert_eq!(sphere.bounding_sphere_radius(), 5.0);

        let cone = LightVolume::cone(Vec3::ZERO, Quat::IDENTITY, 3.0, 4.0);
        assert_eq!(cone.bounding_sphere_radius(), 5.0); // 3-4-5 triangle

        let box_vol = LightVolume::box_volume(Vec3::ZERO, Quat::IDENTITY, Vec3::new(1.0, 1.0, 1.0));
        assert!((box_vol.bounding_sphere_radius() - 1.732).abs() < 0.01);
    }

    #[test]
    fn test_volume_transform() {
        let mut volume = LightVolume::sphere(Vec3::ZERO, 5.0);

        volume.set_position(Vec3::new(10.0, 0.0, 0.0));
        assert_eq!(volume.position(), Vec3::new(10.0, 0.0, 0.0));

        let rotation = Quat::from_rotation_y(std::f32::consts::PI);
        volume.set_rotation(rotation);
        assert_eq!(volume.rotation(), rotation);
    }
}
