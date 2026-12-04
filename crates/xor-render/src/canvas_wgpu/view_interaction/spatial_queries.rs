//! 真实像素aperture到保守局部/世界AABB，唯一数学Owner仍在原Renderer。
use super::*;
use crate::canvas_scene::CanvasPixelQueryContext;
use xor_math::Mat4;
impl WgpuCanvasRenderer {
    /// 同一view的6px圆被其外接矩形覆盖，近远z仍为WebGPU`[0,1]`，不夹屏幕边缘。
    /// model_to_world提供时直接求VP*M逆投影，避免领域自行复制透视/逆变换算法。
    /// 沿原coarse条件/误差政策；未知数值域typed拒绝，不作空候选。
    pub fn query_view_pixel_aabb(
        &self,
        request: &RenderCanvasRequest,
        pixels: &CanvasPixelQueryContext,
        model_to_world: Option<Mat4>,
    ) -> Result<[[f32; 3]; 2], CanvasRenderError> {
        self.pixel_aabb(request, pixels, model_to_world, None)
    }
    /// 使用同次Source完整元素范围收紧BLAS查询深度；不改变像素半径、遮挡或预算。
    /// 调用者须提供与model_to_world相配的同Source/修订局部AABB。范围不能替代身份校验。
    /// w穿眼平面/数值不明时保守复用原全深度；无效AABB typed拒绝，不返回空候选。
    pub fn query_view_pixel_aabb_for_bounds(
        &self,
        request: &RenderCanvasRequest,
        pixels: &CanvasPixelQueryContext,
        model_to_world: Option<Mat4>,
        model_bounds: [[f32; 3]; 2],
    ) -> Result<[[f32; 3]; 2], CanvasRenderError> {
        self.pixel_aabb(request, pixels, model_to_world, Some(model_bounds))
    }
    fn pixel_aabb(
        &self,
        request: &RenderCanvasRequest,
        pixels: &CanvasPixelQueryContext,
        model_to_world: Option<Mat4>,
        model_bounds: Option<[[f32; 3]; 2]>,
    ) -> Result<[[f32; 3]; 2], CanvasRenderError> {
        if !pixels.matches_view(request) || request.profile == RenderCanvasProfile::Game {
            return Err(super::super::views::invalid(
                &request.id,
                "空间候选必须使用原view像素元数据",
            ));
        }
        if model_bounds.is_some_and(|b| {
            !(0..3).all(|i| b[0][i].is_finite() && b[1][i].is_finite() && b[0][i] <= b[1][i])
        }) {
            return Err(super::super::views::invalid(
                &request.id,
                "同源模型范围必须为有限有序AABB",
            ));
        }
        let pointer = pixels.pointer();
        let rect = pixels.rect();
        let radius = [
            f64::from(pixels.physical_radius()) / f64::from(rect.width),
            f64::from(pixels.physical_radius()) / f64::from(rect.height),
        ];
        let p = pointer.map(f64::from);
        let xy = [
            [(p[0] - radius[0]) * 2. - 1., 1. - (p[1] + radius[1]) * 2.],
            [(p[0] + radius[0]) * 2. - 1., 1. - (p[1] - radius[1]) * 2.],
        ];
        let camera = self.request_camera(request)?;
        let matrix = model_to_world.map_or(camera.view_projection(), |model| {
            camera.view_projection() * model
        });
        let depth = model_bounds
            .and_then(|bounds| {
                super::super::views::clip_bounds::model_depth_range(
                    camera.view_projection(),
                    model_to_world.unwrap_or(Mat4::IDENTITY),
                    bounds,
                )
            })
            .unwrap_or([0., 1.]);
        let bounds = super::super::views::clip_bounds::bounds_with_depth(matrix, xy, depth)
            .or_else(|| {
                (depth != [0., 1.])
                    .then(|| super::super::views::clip_bounds::bounds(matrix, xy))
                    .flatten()
            })
            .ok_or_else(|| {
                super::super::views::invalid(&request.id, "像素视域病态或无法保守反投影")
            })?;
        let result = [
            bounds[0].map(|v| (v as f32).next_down()),
            bounds[1].map(|v| (v as f32).next_up()),
        ];
        if result.iter().flatten().any(|v| !v.is_finite()) {
            return Err(super::super::views::invalid(
                &request.id,
                "像素视域超出有限f32范围",
            ));
        }
        Ok(result)
    }
    /// 整段指针轨迹的保守候选范围：原两个像素视锥的包围盒并集。
    /// 逆VP在原clip_bounds已证正w的域保持凸性，故覆盖端点孔径间扫过的胶囊；
    /// 这里只取候选，最终6px段距/真实Surface遮挡仍须窄相验证。
    pub fn query_view_stroke_aabb(
        &self,
        request: &RenderCanvasRequest,
        start: &CanvasPixelQueryContext,
        end: &CanvasPixelQueryContext,
        model_to_world: Option<Mat4>,
    ) -> Result<[[f32; 3]; 2], CanvasRenderError> {
        if !start.matches_view(request)
            || !end.matches_view(request)
            || start.scale_factor().to_bits() != end.scale_factor().to_bits()
            || start.physical_radius().to_bits() != end.physical_radius().to_bits()
        {
            return Err(super::super::views::invalid(
                &request.id,
                "扫掠轨迹像素单位/视口不一致",
            ));
        }
        let a = self.query_view_pixel_aabb(request, start, model_to_world)?;
        let b = self.query_view_pixel_aabb(request, end, model_to_world)?;
        Ok([
            std::array::from_fn(|i| a[0][i].min(b[0][i])),
            std::array::from_fn(|i| a[1][i].max(b[1][i])),
        ])
    }
    /// 对象TLAS适配复用原边界Owner的仿射乘法与误差余量；不生成第二份显示几何。
    pub fn transform_selection_aabb(
        bounds: [[f32; 3]; 2],
        matrix: Mat4,
        object_id: &str,
    ) -> Result<[[f32; 3]; 2], CanvasRenderError> {
        super::super::scene::selection_aabb(bounds, matrix, object_id)
    }
}
