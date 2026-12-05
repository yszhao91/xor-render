//! GPU 顶点与属性实例布局：层与投影整数行保持144B与14属性。

use bytemuck::{Pod, Zeroable};
use rcmg_core::Mat4;

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub(in crate::canvas_wgpu::scene) struct SceneVertex {
    pub(in crate::canvas_wgpu::scene) position: [f32; 3],
    pub(in crate::canvas_wgpu::scene) normal: [f32; 3],
    pub(in crate::canvas_wgpu::scene) uv: [f32; 2],
    pub(in crate::canvas_wgpu::scene) uv1: [f32; 2],
    pub(in crate::canvas_wgpu::scene) color: [f32; 4],
    pub(in crate::canvas_wgpu::scene) tangent: [f32; 4],
}

impl SceneVertex {
    pub(in crate::canvas_wgpu::scene) const ATTRIBUTES: [wgpu::VertexAttribute; 5] = wgpu::vertex_attr_array![
        0 => Float32x3,
        1 => Float32x3,
        2 => Float32x4,
        3 => Float32x4,
        4 => Float32x4
    ];
}

/// 每个对象独立变化的数据；资产顶点保持局部坐标并由 GPU 实例化。
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub(in crate::canvas_wgpu::scene) struct SceneInstance {
    pub(in crate::canvas_wgpu::scene) model: [[f32; 4]; 4],
    pub(in crate::canvas_wgpu::scene) normal: [[f32; 4]; 3],
    pub(in crate::canvas_wgpu::scene) tint: [f32; 4],
    /// x可见层、y光照层、z主隐藏/投影政策、w保留零；不参与浮点finite检查。
    pub(in crate::canvas_wgpu::scene) layer_data: [u32; 4],
}

impl SceneInstance {
    pub(in crate::canvas_wgpu::scene) const ATTRIBUTES: [wgpu::VertexAttribute; 9] = wgpu::vertex_attr_array![
        5 => Float32x4,
        6 => Float32x4,
        7 => Float32x4,
        8 => Float32x4,
        9 => Float32x4,
        10 => Float32x4,
        11 => Float32x4,
        12 => Float32x4,
        13 => Uint32x4
    ];

    pub(in crate::canvas_wgpu::scene) fn mirrored(&self) -> bool {
        self.normal[0][3] < 0.0
    }

    pub(in crate::canvas_wgpu::scene) fn with_layers(mut self, layers: u32) -> Self {
        self.layer_data[0] = layers;
        self
    }

    pub(in crate::canvas_wgpu::scene) fn layers(&self) -> u32 {
        self.layer_data[0]
    }

    /// 光照所属层独立变化，不清可见层或改变业务颜色。
    pub(in crate::canvas_wgpu::scene) fn with_lighting_layers(mut self, layers: u32) -> Self {
        self.layer_data[1] = layers;
        self
    }

    pub(in crate::canvas_wgpu::scene) fn lighting_layers(&self) -> u32 {
        self.layer_data[1]
    }

    /// 政策只写独立整数位；可见层、光照层与交互载荷保持原值。
    pub(in crate::canvas_wgpu::scene) fn with_shadow_flags(mut self, flags: u32) -> Self {
        self.layer_data[2] = flags;
        self
    }

    pub(in crate::canvas_wgpu::scene) fn shadow_flags(&self) -> u32 {
        self.layer_data[2]
    }

    /// 交互合同：bit0悬停、bit1选择、bit2内部工具；normal_1.w保持原属性通道。
    pub(in crate::canvas_wgpu::scene) fn with_interaction(
        mut self,
        selected: bool,
        hovered: bool,
    ) -> Self {
        self.normal[1][3] = ((self.interaction_flags() & 4)
            | u32::from(hovered)
            | (u32::from(selected) << 1)) as f32;
        self
    }

    /// 仅内部工具实例使用bit2；两条真实顶点入口消费同一身份，不占新ABI行。
    pub(in crate::canvas_wgpu::scene) fn with_debug_passthrough(mut self) -> Self {
        self.normal[1][3] = (self.interaction_flags() | 4) as f32;
        self
    }

    pub(in crate::canvas_wgpu::scene) fn interaction_flags(&self) -> u32 {
        self.normal[1][3] as u32
    }

    pub(in crate::canvas_wgpu::scene) fn new(transform: Mat4, tint: [f32; 4]) -> Self {
        let normal = transform.inverse().transpose();
        let mut normal_0 = normal.x_axis.to_array();
        // f64避免有限f32变换的行列式乘积溢出；符号与整数层行相互独立。
        let columns = matrix_columns(transform).map(|v| v.map(f64::from));
        let [x, y, z, _] = columns;
        let determinant = x[0] * (y[1] * z[2] - y[2] * z[1]) - y[0] * (x[1] * z[2] - x[2] * z[1])
            + z[0] * (x[1] * y[2] - x[2] * y[1]);
        normal_0[3] = if determinant < 0.0 { -1.0 } else { 1.0 };
        let mut normal_1 = normal.y_axis.to_array();
        // 逆转置4x4的w可能含平移；法线只消费xyz，该通道显式初始化为交互零状态。
        normal_1[3] = 0.0;
        Self {
            model: matrix_columns(transform),
            normal: [normal_0, normal_1, normal.z_axis.to_array()],
            tint,
            layer_data: [1, 1, 0, 0],
        }
    }
}

fn matrix_columns(matrix: Mat4) -> [[f32; 4]; 4] {
    [
        matrix.x_axis.to_array(),
        matrix.y_axis.to_array(),
        matrix.z_axis.to_array(),
        matrix.w_axis.to_array(),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn integer_layer_pair_keeps_stride_attribute_count_and_independent_setters() {
        let base = SceneInstance::new(Mat4::IDENTITY, [1.0; 4]);
        assert_eq!(base.layer_data, [1, 1, 0, 0]);
        let a = base
            .with_lighting_layers(0x80000003)
            .with_layers(0)
            .with_shadow_flags(7);
        let b = base
            .with_shadow_flags(7)
            .with_layers(0)
            .with_lighting_layers(0x80000003);
        assert_eq!(a, b, "任一setter不能清掉另一个权威整数字段");
        assert_eq!(a.layers(), 0);
        assert_eq!(a.lighting_layers(), 0x80000003);
        assert_eq!(a.shadow_flags(), 7);
        assert_eq!(a.layer_data[3], 0);
        assert_eq!(a.model, base.model);
        assert_eq!(a.normal, base.normal);
        assert_eq!(a.tint, base.tint);
        assert_eq!(std::mem::size_of::<SceneInstance>(), 144);
        assert_eq!(std::mem::offset_of!(SceneInstance, layer_data), 128);
        assert_eq!(
            SceneInstance::ATTRIBUTES.len() + SceneVertex::ATTRIBUTES.len(),
            14
        );
        let attribute = SceneInstance::ATTRIBUTES.last().unwrap();
        assert_eq!(attribute.shader_location, 13);
        assert_eq!(attribute.offset, 128);
        assert_eq!(attribute.format, wgpu::VertexFormat::Uint32x4);
        assert_eq!(attribute.format.size(), 16);
    }
}
