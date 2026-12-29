//! 互斥的表面光照与可见性实验，所有附件同一批做容量预检。
use super::{add, multiply, CanvasRenderError, FrameTargetLayout};
impl FrameTargetLayout {
    /// 两个 RGBA32F 系数附件，合计 32 B/像素，互斥于三附件试验。
    pub(in crate::canvas_wgpu) fn with_split(
        mut self,
        enabled: bool,
    ) -> Result<Self, CanvasRenderError> {
        assert!(!enabled || !self.surface_memo);
        assert!(enabled || !self.deferred);
        if self.split != enabled {
            let bytes = multiply(self.hdr_bytes, 4)?;
            self.logical_bytes = if enabled {
                add(self.logical_bytes, bytes)?
            } else {
                self.logical_bytes - bytes
            };
            self.split = enabled;
        }
        Ok(self)
    }

    /// 可见面着色增加两张全精度材质纹理，不使用半精度近似原输入。
    pub(in crate::canvas_wgpu) fn with_deferred(
        mut self,
        enabled: bool,
    ) -> Result<Self, CanvasRenderError> {
        assert!(!enabled || self.split);
        assert!(enabled || !(self.wind_ids || self.direct_history));
        if self.deferred != enabled {
            let bytes = multiply(self.hdr_bytes, 4)?;
            self.logical_bytes = if enabled {
                add(self.logical_bytes, bytes)?
            } else {
                self.logical_bytes - bytes
            };
            self.deferred = enabled;
        }
        Ok(self)
    }

    /// 运动 8 B、预测深度 4 B 都由表面直接提供，避免创建两张同格式同尺寸的副本。
    pub(in crate::canvas_wgpu) fn with_direct_history(
        mut self,
        active: bool,
    ) -> Result<Self, CanvasRenderError> {
        assert!(!active || self.temporal_aa && self.scene_sample_count == 1 && self.deferred);
        assert!(active || !self.direct_id);
        if active != self.direct_history {
            let bytes = multiply(self.hdr_bytes / 2, 3)?;
            self.logical_bytes = if active {
                self.logical_bytes - bytes
            } else {
                add(self.logical_bytes, bytes)?
            };
            self.direct_history = active;
        }
        Ok(self)
    }

    /// 单样本直接写最终 R32Uint 拾取编号。法线解析仍按该编号判断远面覆盖。
    pub(in crate::canvas_wgpu) fn with_direct_id(
        mut self,
        active: bool,
    ) -> Result<Self, CanvasRenderError> {
        assert!(!active || self.direct_history && self.auxiliary_outputs.object_id);
        if active != self.direct_id {
            let bytes = self.hdr_bytes / 2;
            self.logical_bytes = if active {
                self.logical_bytes - bytes
            } else {
                add(self.logical_bytes, bytes)?
            };
            self.direct_id = active;
        }
        Ok(self)
    }

    /// RG32Uint 存实例和图元。与单采样 HDR 同为每像素八字节，独立驻留和计费。
    pub(in crate::canvas_wgpu) fn with_wind_ids(
        mut self,
        active: bool,
    ) -> Result<Self, CanvasRenderError> {
        assert!(!active || self.deferred);
        if active != self.wind_ids {
            self.logical_bytes = if active {
                add(self.logical_bytes, self.hdr_bytes)?
            } else {
                self.logical_bytes - self.hdr_bytes
            };
            self.wind_ids = active;
        }
        Ok(self)
    }
}
