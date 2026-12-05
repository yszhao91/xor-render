//! 阴影贴图系统：方向光、点光源和聚光灯。
use rcmg_core::Mat4;
use rcmg_game::Vec3;

/// 阴影贴图类型
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShadowMapType {
    /// 标准 2D 阴影贴图（方向光、聚光灯）
    Standard,
    /// 立方体阴影贴图（点光源）
    Cube,
    /// 级联阴影贴图（方向光）
    Cascaded,
}

/// 阴影贴图配置
#[derive(Debug, Clone)]
pub struct ShadowMapConfig {
    /// 阴影贴图分辨率
    pub resolution: u32,
    /// 阴影贴图类型
    pub map_type: ShadowMapType,
    /// 阴影偏移（防止阴影痤疮）
    pub bias: f32,
    /// 法线偏移
    pub normal_bias: f32,
    /// PCF 采样半径
    pub pcf_radius: f32,
}

impl Default for ShadowMapConfig {
    fn default() -> Self {
        Self {
            resolution: 1024,
            map_type: ShadowMapType::Standard,
            bias: 0.005,
            normal_bias: 0.01,
            pcf_radius: 1.0,
        }
    }
}

/// 阴影贴图
#[derive(Debug, Clone)]
pub struct ShadowMap {
    /// 配置
    config: ShadowMapConfig,
    /// 光源视图矩阵
    view_matrix: Mat4,
    /// 光源投影矩阵
    projection_matrix: Mat4,
    /// 视图投影矩阵
    view_projection_matrix: Mat4,
}

impl ShadowMap {
    /// 创建新的阴影贴图
    pub fn new(config: ShadowMapConfig) -> Self {
        let view_matrix = Mat4::IDENTITY;
        let projection_matrix = Mat4::IDENTITY;
        let view_projection_matrix = projection_matrix * view_matrix;

        Self {
            config,
            view_matrix,
            projection_matrix,
            view_projection_matrix,
        }
    }

    /// 更新光源变换
    pub fn update_light_transform(&mut self, light_pos: Vec3, light_dir: Vec3, light_up: Vec3) {
        self.view_matrix = Mat4::look_at_rh(light_pos, light_pos + light_dir, light_up);
        self.view_projection_matrix = self.projection_matrix * self.view_matrix;
    }

    /// 设置正交投影（方向光）
    pub fn set_orthographic_projection(
        &mut self,
        left: f32,
        right: f32,
        bottom: f32,
        top: f32,
        near: f32,
        far: f32,
    ) {
        self.projection_matrix = Mat4::orthographic_rh(left, right, bottom, top, near, far);
        self.view_projection_matrix = self.projection_matrix * self.view_matrix;
    }

    /// 设置透视投影（聚光灯）
    pub fn set_perspective_projection(&mut self, fov: f32, aspect: f32, near: f32, far: f32) {
        self.projection_matrix = Mat4::perspective_rh(fov, aspect, near, far);
        self.view_projection_matrix = self.projection_matrix * self.view_matrix;
    }

    /// 获取视图投影矩阵
    pub fn view_projection_matrix(&self) -> Mat4 {
        self.view_projection_matrix
    }

    /// 获取配置
    pub fn config(&self) -> &ShadowMapConfig {
        &self.config
    }
}

/// 级联阴影贴图
#[derive(Debug, Clone)]
pub struct CascadedShadowMap {
    /// 级联数量
    cascade_count: usize,
    /// 每个级联的阴影贴图
    cascades: Vec<ShadowMap>,
    /// 级联分割距离
    split_distances: Vec<f32>,
}

impl CascadedShadowMap {
    /// 创建新的级联阴影贴图
    pub fn new(cascade_count: usize, resolution: u32) -> Self {
        let config = ShadowMapConfig {
            resolution,
            map_type: ShadowMapType::Cascaded,
            ..Default::default()
        };

        let cascades = (0..cascade_count)
            .map(|_| ShadowMap::new(config.clone()))
            .collect();

        let split_distances = Self::calculate_split_distances(cascade_count, 0.1, 100.0);

        Self {
            cascade_count,
            cascades,
            split_distances,
        }
    }

    /// 计算级联分割距离（使用对数分割）
    fn calculate_split_distances(cascade_count: usize, near: f32, far: f32) -> Vec<f32> {
        let mut distances = Vec::with_capacity(cascade_count + 1);
        distances.push(near);

        let lambda = 0.5; // 对数/线性混合因子

        for i in 1..cascade_count {
            let p = i as f32 / cascade_count as f32;
            let log = near * (far / near).powf(p);
            let uniform = near + (far - near) * p;
            let distance = lambda * log + (1.0 - lambda) * uniform;
            distances.push(distance);
        }

        distances.push(far);
        distances
    }

    /// 更新级联
    pub fn update_cascades(
        &mut self,
        light_dir: Vec3,
        camera_pos: Vec3,
        camera_forward: Vec3,
        camera_up: Vec3,
    ) {
        for (i, cascade) in self.cascades.iter_mut().enumerate() {
            let near = self.split_distances[i];
            let far = self.split_distances[i + 1];

            // 计算级联的包围盒
            let center = camera_pos + camera_forward * (near + far) * 0.5;
            let radius = (far - near) * 0.5;

            // 更新光源变换
            cascade.update_light_transform(center - light_dir * radius, light_dir, camera_up);

            // 设置正交投影
            cascade.set_orthographic_projection(
                -radius,
                radius,
                -radius,
                radius,
                0.0,
                radius * 2.0,
            );
        }
    }

    /// 获取级联数量
    pub fn cascade_count(&self) -> usize {
        self.cascade_count
    }

    /// 获取级联
    pub fn cascade(&self, index: usize) -> Option<&ShadowMap> {
        self.cascades.get(index)
    }

    /// 获取分割距离
    pub fn split_distances(&self) -> &[f32] {
        &self.split_distances
    }
}

/// 立方体阴影贴图（点光源）
#[derive(Debug, Clone)]
pub struct CubeShadowMap {
    /// 6 个面的阴影贴图
    faces: [ShadowMap; 6],
    /// 光源位置
    light_position: Vec3,
    /// 远平面距离
    far_plane: f32,
}

impl CubeShadowMap {
    /// 创建新的立方体阴影贴图
    pub fn new(resolution: u32, light_position: Vec3, far_plane: f32) -> Self {
        let config = ShadowMapConfig {
            resolution,
            map_type: ShadowMapType::Cube,
            ..Default::default()
        };

        // 6 个面的方向和上向量
        let directions = [
            (Vec3::X, Vec3::NEG_Y),     // +X
            (Vec3::NEG_X, Vec3::NEG_Y), // -X
            (Vec3::Y, Vec3::Z),         // +Y
            (Vec3::NEG_Y, Vec3::NEG_Z), // -Y
            (Vec3::Z, Vec3::NEG_Y),     // +Z
            (Vec3::NEG_Z, Vec3::NEG_Y), // -Z
        ];

        let mut faces = [
            ShadowMap::new(config.clone()),
            ShadowMap::new(config.clone()),
            ShadowMap::new(config.clone()),
            ShadowMap::new(config.clone()),
            ShadowMap::new(config.clone()),
            ShadowMap::new(config.clone()),
        ];

        // 初始化每个面
        for (i, (dir, up)) in directions.iter().enumerate() {
            faces[i].update_light_transform(light_position, *dir, *up);
            faces[i].set_perspective_projection(
                std::f32::consts::FRAC_PI_2, // 90度 FOV
                1.0,                         // 正方形纵横比
                0.1,
                far_plane,
            );
        }

        Self {
            faces,
            light_position,
            far_plane,
        }
    }

    /// 更新光源位置
    pub fn update_light_position(&mut self, position: Vec3) {
        self.light_position = position;

        let directions = [
            (Vec3::X, Vec3::NEG_Y),
            (Vec3::NEG_X, Vec3::NEG_Y),
            (Vec3::Y, Vec3::Z),
            (Vec3::NEG_Y, Vec3::NEG_Z),
            (Vec3::Z, Vec3::NEG_Y),
            (Vec3::NEG_Z, Vec3::NEG_Y),
        ];

        for (i, (dir, up)) in directions.iter().enumerate() {
            self.faces[i].update_light_transform(position, *dir, *up);
        }
    }

    /// 获取面
    pub fn face(&self, index: usize) -> Option<&ShadowMap> {
        self.faces.get(index)
    }

    /// 获取光源位置
    pub fn light_position(&self) -> Vec3 {
        self.light_position
    }

    /// 获取远平面距离
    pub fn far_plane(&self) -> f32 {
        self.far_plane
    }
}

#[cfg(test)]
mod tests;
