//! 每次真正Render独占slab；旧命令/提交Prelude持有同paid owner直到最后读者释放。
use super::{abi::WindUniform, recipe::WindRecipe};
use crate::canvas_wgpu::{
    resource_budget::{ResourceBudget, ResourceBudgetError, ResourceLease},
    uploads::{DeferredStaging, DeferredStagingPlan, FrameUploads},
    CanvasRenderError,
};
use std::sync::Arc;
#[derive(Debug)]
pub(in crate::canvas_wgpu::scene) struct WindBank {
    pub buffer: wgpu::Buffer,
    pub lease: ResourceLease,
    pub stride: u64,
}
pub(in crate::canvas_wgpu) struct WindFramePlan {
    pub(super) recipes: Vec<WindRecipe>,
    rows: Vec<WindUniform>,
    bytes: Vec<u8>,
    pub(super) lease: Option<ResourceLease>,
    staging: Option<DeferredStagingPlan>,
    pub(super) stride: u64,
}
pub(in crate::canvas_wgpu::scene) struct WindCandidate {
    pub bank: Arc<WindBank>,
    pub snapshot: WindSnapshot,
    pub rows: Vec<WindUniform>,
    pub bytes: Vec<u8>,
    pub staging: Option<DeferredStaging>,
}
#[derive(Clone)]
pub(in crate::canvas_wgpu::scene) struct WindSnapshot {
    pub epoch: u64,
    pub raw_epoch: u64,
    pub weather_direction: Option<[f32; 2]>,
    pub entries: Arc<[([u32; 7], f32)]>,
}
impl WindFramePlan {
    /// 只处理已主动启用风动的配方。共用大气本帧已经求好的世界风速和原宿主相位。
    pub(in crate::canvas_wgpu) fn follow_weather(
        mut self,
        environment: &crate::canvas_scene::CanvasSceneEnvironment,
    ) -> Self {
        if environment.weather.is_none() || self.rows.is_empty() {
            return self;
        }
        let velocity = environment
            .atmosphere
            .as_ref()
            .filter(|_| environment.mode != crate::canvas_scene::EnvironmentMode::Disabled)
            .map_or([0.; 2], |sky| sky.wind_xz_mps);
        for (i, row) in self.rows.iter_mut().enumerate() {
            row.follow_weather(velocity);
            let first = i * self.stride as usize;
            self.bytes[first..first + 64].copy_from_slice(bytemuck::bytes_of(row));
        }
        self
    }

    pub(in crate::canvas_wgpu::scene) fn new(
        device: &wgpu::Device,
        uploads: &FrameUploads<'_>,
        budget: &ResourceBudget,
        recipes: &[WindRecipe],
        seconds: f64,
        render: bool,
    ) -> Result<Self, CanvasRenderError> {
        if !render || recipes.is_empty() {
            return Ok(Self {
                recipes: Vec::new(),
                rows: Vec::new(),
                bytes: Vec::new(),
                lease: None,
                staging: None,
                stride: 0,
            });
        }
        let align = u64::from(device.limits().min_uniform_buffer_offset_alignment).max(1);
        let stride = WindUniform::BYTES
            .div_ceil(align)
            .checked_mul(align)
            .ok_or(CanvasRenderError::FrameTargetCapacityOverflow)?;
        let size = stride
            .checked_mul(recipes.len() as u64)
            .ok_or(CanvasRenderError::FrameTargetCapacityOverflow)?;
        if size > device.limits().max_buffer_size || size > usize::MAX as u64 {
            return Err(CanvasRenderError::FrameTargetCapacityOverflow);
        }
        // 先验所有相位和两原账本，才分配CPU slab；错误Drop整批退款。
        for recipe in recipes {
            recipe.phase_sin(seconds)?;
        }
        let mut reservation = budget.reserve(size).map_err(|e| match e {
            ResourceBudgetError::Capacity {
                required_bytes,
                limit_bytes,
            } => CanvasRenderError::GpuResourceBudgetExceeded {
                resource: "附件与风Uniform",
                requested_bytes: size,
                reserved_bytes: required_bytes - size,
                max_bytes: limit_bytes,
            },
            _ => CanvasRenderError::FrameTargetCapacityOverflow,
        })?;
        let lease = reservation
            .lease(size)
            .map_err(|_| CanvasRenderError::FrameTargetCapacityOverflow)?;
        let staging = uploads.plan_deferred(size)?;
        let rows = recipes
            .iter()
            .map(|r| r.uniform(r.phase_sin(seconds).expect("全部相位先验证"), None))
            .collect::<Vec<_>>();
        let mut bytes = vec![0; size as usize];
        for (i, row) in rows.iter().enumerate() {
            let first = i * stride as usize;
            bytes[first..first + 64].copy_from_slice(bytemuck::bytes_of(row));
        }
        Ok(Self {
            recipes: recipes.to_vec(),
            rows,
            bytes,
            lease: Some(lease),
            staging: Some(staging),
            stride,
        })
    }
    pub(in crate::canvas_wgpu::scene) fn commit(
        self,
        device: &wgpu::Device,
        epoch: u64,
        raw_epoch: u64,
    ) -> Option<WindCandidate> {
        let lease = self.lease?;
        // current预初始化保证原raw非motion入口也真实变形；previous仍只由封套Prelude写入。
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Xor private wind static recipe slab"),
            size: lease.bytes(),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: true,
        });
        buffer.get_mapped_range_mut(..).copy_from_slice(&self.bytes);
        buffer.unmap();
        let entries = self
            .recipes
            .iter()
            .zip(&self.rows)
            .map(|(recipe, row)| (recipe.key, row.bend[2]))
            .collect::<Vec<_>>()
            .into();
        Some(WindCandidate {
            bank: Arc::new(WindBank {
                buffer,
                lease,
                stride: self.stride,
            }),
            snapshot: WindSnapshot {
                epoch,
                raw_epoch,
                weather_direction: self.rows.first().and_then(|row| {
                    (row.state[2] == 1).then_some([row.reserved[0], row.reserved[1]])
                }),
                entries,
            },
            rows: self.rows,
            bytes: self.bytes,
            staging: Some(self.staging.expect("slab预付暂存").commit(device)),
        })
    }
}
impl WindCandidate {
    /// 不重新分配/准入；同recipe+catalog+raw提交域才可使用上一相位。
    pub(in crate::canvas_wgpu::scene) fn prepare(
        &mut self,
        previous: Option<&WindSnapshot>,
        prelude: &mut wgpu::CommandEncoder,
    ) {
        let previous = previous
            .filter(|p| p.epoch == self.snapshot.epoch && p.raw_epoch == self.snapshot.raw_epoch);
        for (i, row) in self.rows.iter_mut().enumerate() {
            let prev = previous
                .and_then(|p| p.entries.get(i))
                .filter(|(key, _)| *key == self.snapshot.entries[i].0);
            row.bend[3] = prev.map_or(0., |(_, s)| *s);
            row.state[1] = u32::from(prev.is_some());
            if let Some(direction) = previous.and_then(|p| p.weather_direction) {
                row.reserved[2..].copy_from_slice(&direction);
                row.state[3] = 1;
            }
            let first = i * self.bank.stride as usize;
            self.bytes[first..first + 64].copy_from_slice(bytemuck::bytes_of(row));
        }
        let mut staging = self.staging.take().expect("Prelude只能写风slab一次");
        staging.write_and_copy(prelude, &self.bank.buffer, &self.bytes);
        let bank = self.bank.clone();
        xor_gpu::on_encoder_work_done(prelude, move || drop((bank, staging)));
    }
}
