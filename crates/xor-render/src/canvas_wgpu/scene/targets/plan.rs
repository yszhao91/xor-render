//! D2生产附件的纯CPU布局；不创建GPU对象，也不修改预算或渲染器。
use crate::canvas_wgpu::CanvasRenderError;
use crate::production::SceneMsaaMode;

/// 固定HDR8B、Depth4B；显式4×只增加主图颜色并替换深度，不伪造深度resolve。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::canvas_wgpu) struct FrameTargetLayout {
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) bloom_enabled: bool,
    pub(super) hdr_bytes: u64,
    pub(super) depth_bytes: u64,
    pub(super) bloom_bytes: u64,
    pub(super) spatial_aa_bytes: u64,
    pub(super) scene_sample_count: u32,
    pub(super) msaa_color_bytes: u64,
    pub(super) auxiliary_outputs: crate::canvas::CanvasAuxiliaryOutputs,
    pub(super) temporal_aa: bool,
    pub(super) screen_ao: bool,
    pub(super) surface_memo: bool,
    pub(in crate::canvas_wgpu::scene) split: bool,
    pub(in crate::canvas_wgpu::scene) deferred: bool,
    logical_bytes: u64,
}

impl FrameTargetLayout {
    /// 输出轴按原值预检；独立阴影已迁到同账本的family计划。
    #[cfg(test)]
    pub(in crate::canvas_wgpu) fn new(
        limits: &wgpu::Limits,
        [width, height]: [u32; 2],
        bloom: bool,
    ) -> Result<Self, CanvasRenderError> {
        Self::new_with_aa(limits, [width, height], bloom, false)
    }

    /// AA的感知颜色附件仅显式启用时纳入同一整批准入及旧版本峰值。
    #[cfg(test)]
    pub(in crate::canvas_wgpu) fn new_with_aa(
        limits: &wgpu::Limits,
        [width, height]: [u32; 2],
        bloom: bool,
        spatial_aa: bool,
    ) -> Result<Self, CanvasRenderError> {
        Self::new_with_sampling(
            limits,
            [width, height],
            bloom,
            spatial_aa,
            SceneMsaaMode::Disabled,
        )
    }

    /// 构造入口已验证同一Device能力；此纯计划只描述全部新增容量和轴限制。
    pub(in crate::canvas_wgpu) fn new_with_sampling(
        limits: &wgpu::Limits,
        [width, height]: [u32; 2],
        bloom: bool,
        spatial_aa: bool,
        scene_msaa: SceneMsaaMode,
    ) -> Result<Self, CanvasRenderError> {
        if width == 0
            || height == 0
            || width > limits.max_texture_dimension_2d
            || height > limits.max_texture_dimension_2d
        {
            return Err(CanvasRenderError::InvalidFrameTargetExtent {
                width,
                height,
                shadow_resolution: 0,
                max_dimension: limits.max_texture_dimension_2d,
            });
        }
        let pixels = multiply(u64::from(width), u64::from(height))?;
        let hdr_bytes = multiply(pixels, 8)?;
        let scene_sample_count = scene_msaa.sample_count();
        let depth_bytes = multiply(multiply(pixels, 4)?, u64::from(scene_sample_count))?;
        let msaa_color_bytes = if scene_sample_count > 1 {
            multiply(hdr_bytes, u64::from(scene_sample_count))?
        } else {
            0
        };
        let bloom_bytes = if bloom { hdr_bytes } else { 8 };
        let spatial_aa_bytes = if spatial_aa { multiply(pixels, 4)? } else { 0 };
        let mut logical_bytes = add(add(hdr_bytes, depth_bytes)?, bloom_bytes)?;
        if bloom {
            logical_bytes = add(logical_bytes, bloom_bytes)?;
        }
        logical_bytes = add(logical_bytes, spatial_aa_bytes)?;
        logical_bytes = add(logical_bytes, msaa_color_bytes)?;
        Ok(Self {
            width,
            height,
            bloom_enabled: bloom,
            hdr_bytes,
            depth_bytes,
            bloom_bytes,
            spatial_aa_bytes,
            scene_sample_count,
            msaa_color_bytes,
            auxiliary_outputs: crate::canvas::CanvasAuxiliaryOutputs::NONE,
            temporal_aa: false,
            screen_ao: false,
            surface_memo: false,
            split: false,
            deferred: false,
            logical_bytes,
        })
    }

    #[cfg(test)]
    pub(in crate::canvas_wgpu) fn logical_bytes(self) -> u64 {
        self.logical_bytes
    }
    pub(in crate::canvas_wgpu) fn extent(self) -> [u32; 2] {
        [self.width, self.height]
    }
    pub(in crate::canvas_wgpu) fn temporal_aa(self) -> bool {
        self.temporal_aa
    }
    pub(in crate::canvas_wgpu) fn sample_count(self) -> u32 {
        self.scene_sample_count
    }

    /// 全尺寸辅助atlas按有效view请求的并集收费；无请求没有隐藏附件。
    pub(in crate::canvas_wgpu) fn with_auxiliary(
        mut self,
        outputs: crate::canvas::CanvasAuxiliaryOutputs,
    ) -> Result<Self, CanvasRenderError> {
        if self.temporal_aa && !(outputs.depth && outputs.object_id && outputs.motion_vectors) {
            return Err(CanvasRenderError::InvalidCanvasView {
                view_id: String::new(),
                reason: "TAA需要同版depth、ID和motion有效附件",
            });
        }
        if self.screen_ao && !(outputs.depth && outputs.normal_roughness) {
            return Err(CanvasRenderError::InvalidCanvasView {
                view_id: String::new(),
                reason: "SSAO需要保留同版depth与normal有效附件",
            });
        }
        let previous = super::requests::auxiliary_bytes(self, self.auxiliary_outputs)?;
        let next = super::requests::auxiliary_bytes(self, outputs)?;
        self.logical_bytes = add(self.logical_bytes - previous, next)?;
        self.auxiliary_outputs = outputs;
        Ok(self)
    }

    /// 内部TAA附件沿原账本联合收费；必须先合并真实depth/ID/motion有效请求。
    pub(in crate::canvas_wgpu) fn with_temporal_aa(
        mut self,
        enabled: bool,
    ) -> Result<Self, CanvasRenderError> {
        if enabled
            && !(self.auxiliary_outputs.depth
                && self.auxiliary_outputs.object_id
                && self.auxiliary_outputs.motion_vectors)
        {
            return Err(CanvasRenderError::InvalidCanvasView {
                view_id: String::new(),
                reason: "TAA需要同版depth、ID和motion有效附件",
            });
        }
        let previous = super::requests::temporal_bytes(self, self.temporal_aa)?;
        let next = super::requests::temporal_bytes(self, enabled)?;
        self.logical_bytes = add(self.logical_bytes - previous, next)?;
        self.temporal_aa = enabled;
        Ok(self)
    }

    /// AO原始与保边结果各1B/像素。此时Surface必定在HDR之前，原生深度只分配一次。
    pub(in crate::canvas_wgpu) fn with_screen_ao(
        mut self,
        enabled: bool,
    ) -> Result<Self, CanvasRenderError> {
        if enabled && !(self.auxiliary_outputs.depth && self.auxiliary_outputs.normal_roughness) {
            return Err(CanvasRenderError::InvalidCanvasView {
                view_id: String::new(),
                reason: "SSAO需要同版resolved depth与normal",
            });
        }
        let bytes = multiply(multiply(u64::from(self.width), u64::from(self.height))?, 2)?;
        if self.screen_ao {
            self.logical_bytes = add(self.logical_bytes - bytes, self.depth_bytes)?;
        }
        if enabled {
            self.logical_bytes = add(self.logical_bytes - self.depth_bytes, bytes)?;
        }
        self.screen_ao = enabled;
        Ok(self)
    }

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

    /// 每个像素三份 RGBA32F，和帧附件一起核算新旧租约的峰值。
    pub(in crate::canvas_wgpu) fn with_surface_memo(
        mut self,
        active: bool,
    ) -> Result<Self, CanvasRenderError> {
        if self.surface_memo != active {
            let bytes = multiply(self.hdr_bytes, 6)?;
            self.logical_bytes = if active {
                add(self.logical_bytes, bytes)?
            } else {
                self.logical_bytes - bytes
            };
            self.surface_memo = active;
        }
        Ok(self)
    }

    /// 关闭Bloom只分配一个黑fallback，其两个采样槽是同allocation的别名。
    pub(in crate::canvas_wgpu) fn resource_count(self) -> u32 {
        (if self.bloom_enabled { 4 } else { 3 })
            + u32::from(self.spatial_aa_bytes != 0)
            + u32::from(self.msaa_color_bytes != 0)
            + if self.auxiliary_outputs.is_empty() {
                0
            } else {
                1 + 2 * u32::from(self.auxiliary_outputs.normal_roughness)
                    + 2 * u32::from(self.auxiliary_outputs.object_id)
                    + u32::from(self.auxiliary_outputs.depth)
                    + 2 * u32::from(self.auxiliary_outputs.motion_vectors)
            }
            + 3 * u32::from(self.surface_memo)
            + 2 * (u32::from(self.split) + u32::from(self.deferred))
            + u32::from(self.screen_ao)
            + if self.temporal_aa {
                3 + u32::from(self.scene_sample_count > 1)
            } else {
                0
            }
    }

    /// 非AO图中辅助表面可能位于HDR之后，不能覆盖主深度。
    pub(in crate::canvas_wgpu) fn shared_surface_depth(self) -> bool {
        self.screen_ao
    }

    #[cfg(test)]
    pub(in crate::canvas_wgpu) fn bloom_fallback_shared(self) -> bool {
        !self.bloom_enabled
    }
}

fn multiply(left: u64, right: u64) -> Result<u64, CanvasRenderError> {
    left.checked_mul(right)
        .ok_or(CanvasRenderError::FrameTargetCapacityOverflow)
}

fn add(left: u64, right: u64) -> Result<u64, CanvasRenderError> {
    left.checked_add(right)
        .ok_or(CanvasRenderError::FrameTargetCapacityOverflow)
}
