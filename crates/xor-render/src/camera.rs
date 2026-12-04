/// 相机系统
///
/// 提供透视相机、正交相机和视图矩阵计算
use serde::{Deserialize, Serialize};

/// 相机投影类型
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum ProjectionType {
    /// 透视投影
    Perspective,
    /// 正交投影
    Orthographic,
}

/// 透视相机参数
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct PerspectiveParams {
    /// 垂直视场角（弧度）
    pub fov_y: f32,
    /// 宽高比
    pub aspect_ratio: f32,
    /// 近裁剪面
    pub near: f32,
    /// 远裁剪面
    pub far: f32,
}

impl Default for PerspectiveParams {
    fn default() -> Self {
        Self {
            fov_y: std::f32::consts::FRAC_PI_4, // 45 度
            aspect_ratio: 16.0 / 9.0,
            near: 0.1,
            far: 1000.0,
        }
    }
}

/// 正交相机参数
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct OrthographicParams {
    /// 左边界
    pub left: f32,
    /// 右边界
    pub right: f32,
    /// 下边界
    pub bottom: f32,
    /// 上边界
    pub top: f32,
    /// 近裁剪面
    pub near: f32,
    /// 远裁剪面
    pub far: f32,
}

impl Default for OrthographicParams {
    fn default() -> Self {
        Self {
            left: -10.0,
            right: 10.0,
            bottom: -10.0,
            top: 10.0,
            near: 0.1,
            far: 1000.0,
        }
    }
}

/// 相机
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Camera {
    /// 相机位置
    pub position: [f32; 3],
    /// 相机目标点
    pub target: [f32; 3],
    /// 上方向
    pub up: [f32; 3],
    /// 投影类型
    pub projection_type: ProjectionType,
    /// 透视参数
    pub perspective: PerspectiveParams,
    /// 正交参数
    pub orthographic: OrthographicParams,
}

impl Camera {
    /// 创建透视相机
    pub fn perspective(
        position: [f32; 3],
        target: [f32; 3],
        fov_y: f32,
        aspect_ratio: f32,
    ) -> Self {
        Self {
            position,
            target,
            up: [0.0, 1.0, 0.0],
            projection_type: ProjectionType::Perspective,
            perspective: PerspectiveParams {
                fov_y,
                aspect_ratio,
                ..Default::default()
            },
            orthographic: OrthographicParams::default(),
        }
    }

    /// 创建正交相机
    pub fn orthographic(position: [f32; 3], target: [f32; 3], width: f32, height: f32) -> Self {
        let half_width = width * 0.5;
        let half_height = height * 0.5;

        Self {
            position,
            target,
            up: [0.0, 1.0, 0.0],
            projection_type: ProjectionType::Orthographic,
            perspective: PerspectiveParams::default(),
            orthographic: OrthographicParams {
                left: -half_width,
                right: half_width,
                bottom: -half_height,
                top: half_height,
                ..Default::default()
            },
        }
    }

    /// 设置位置
    pub fn set_position(&mut self, position: [f32; 3]) {
        self.position = position;
    }

    /// 设置目标点
    pub fn set_target(&mut self, target: [f32; 3]) {
        self.target = target;
    }

    /// 设置宽高比
    pub fn set_aspect_ratio(&mut self, aspect_ratio: f32) {
        self.perspective.aspect_ratio = aspect_ratio;
    }

    /// 计算视图矩阵
    pub fn view_matrix(&self) -> [[f32; 4]; 4] {
        look_at(self.position, self.target, self.up)
    }

    /// 计算投影矩阵
    pub fn projection_matrix(&self) -> [[f32; 4]; 4] {
        match self.projection_type {
            ProjectionType::Perspective => perspective(
                self.perspective.fov_y,
                self.perspective.aspect_ratio,
                self.perspective.near,
                self.perspective.far,
            ),
            ProjectionType::Orthographic => orthographic(
                self.orthographic.left,
                self.orthographic.right,
                self.orthographic.bottom,
                self.orthographic.top,
                self.orthographic.near,
                self.orthographic.far,
            ),
        }
    }

    /// 计算视图投影矩阵
    pub fn view_projection_matrix(&self) -> [[f32; 4]; 4] {
        let view = self.view_matrix();
        let proj = self.projection_matrix();
        matrix_multiply(&proj, &view)
    }

    /// 获取前向向量
    pub fn forward(&self) -> [f32; 3] {
        let dir = [
            self.target[0] - self.position[0],
            self.target[1] - self.position[1],
            self.target[2] - self.position[2],
        ];
        normalize(dir)
    }

    /// 获取右向向量
    pub fn right(&self) -> [f32; 3] {
        let forward = self.forward();
        cross(forward, self.up)
    }

    /// 获取上向向量
    pub fn up_vector(&self) -> [f32; 3] {
        let forward = self.forward();
        let right = self.right();
        cross(right, forward)
    }
}

impl Default for Camera {
    fn default() -> Self {
        Self::perspective(
            [0.0, 0.0, 5.0],
            [0.0, 0.0, 0.0],
            std::f32::consts::FRAC_PI_4,
            16.0 / 9.0,
        )
    }
}

#[cfg(test)]
mod tests;

#[path = "camera/matrix.rs"]
mod matrix;
use matrix::cross;
use matrix::look_at;
use matrix::matrix_multiply;
use matrix::normalize;
use matrix::orthographic;
use matrix::perspective;
