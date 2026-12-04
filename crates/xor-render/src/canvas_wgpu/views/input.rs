//! UI原区域与实际裁剪区域的像素同源映射；不猜测错误aspect。
use super::FrameView;

impl FrameView {
    pub(in crate::canvas_wgpu) fn original_to_clipped(
        self,
        normalized: [f32; 2],
    ) -> Option<[f32; 2]> {
        if !normalized
            .into_iter()
            .all(|v| v.is_finite() && (0.0..=1.0).contains(&v))
        {
            return None;
        }
        let original = self.original_rect;
        let rect = self.rect;
        let out = [
            ((f64::from(original.x) + f64::from(normalized[0]) * f64::from(original.width)
                - f64::from(rect.x))
                / f64::from(rect.width)) as f32,
            ((f64::from(original.y) + f64::from(normalized[1]) * f64::from(original.height)
                - f64::from(rect.y))
                / f64::from(rect.height)) as f32,
        ];
        out.into_iter()
            .all(|v| (0.0..=1.0).contains(&v))
            .then_some(out)
    }
    pub(in crate::canvas_wgpu) fn clipped_to_original(self, normalized: [f32; 2]) -> [f32; 2] {
        let original = self.original_rect;
        let rect = self.rect;
        [
            ((f64::from(rect.x) + f64::from(normalized[0]) * f64::from(rect.width)
                - f64::from(original.x))
                / f64::from(original.width)) as f32,
            ((f64::from(rect.y) + f64::from(normalized[1]) * f64::from(rect.height)
                - f64::from(original.y))
                / f64::from(original.height)) as f32,
        ]
    }
}
