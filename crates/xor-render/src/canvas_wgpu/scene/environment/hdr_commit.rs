//! 消费纯计划创建独立HDR版本；旧版本不原地覆盖，提交不再准入。
use super::{
    allocation, bank,
    cache::{DfgResource, HdrCurrent, HdrVersion},
    layout::{DFG_SIZE, DIFFUSE_SIZE, PREFILTER_MIPS, PREFILTER_SIZE},
    lifetime::CookCompletionToken,
    pipeline::CookPipelines,
    plan::NewHdrPlan,
    scratch::{self, ScratchTickets},
    state::EnvironmentState,
    types::EnvironmentSourceIdentity,
};
use crate::canvas_wgpu::uploads::FrameUploads;
use std::sync::{Arc, atomic::AtomicU64};

pub(super) struct CreatedHdr {
    pub version: Arc<HdrVersion>,
    pub scratch: Arc<super::cache::CookScratch>,
    pub asset: crate::production::RenderEnvironmentAsset,
    pub parameters: crate::production::EnvironmentParameters,
}

impl EnvironmentState {
    /// 已准入资源创建与写入分离；Bounded创建完整候选但只上传获准源行。
    pub(super) fn create_hdr_resources(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        plan: NewHdrPlan,
    ) -> CreatedHdr {
        let NewHdrPlan {
            asset,
            layout,
            recipes,
            tickets,
            existing_dfg,
            parameters,
            initial_bank_parameters,
            version_id,
        } = plan;
        if let Some(tickets) = tickets.bank {
            self.bank = Some(bank::create(
                device,
                queue,
                initial_bank_parameters,
                tickets,
            ));
        }
        let usage = wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING;
        let dfg = if let Some(lease) = tickets.dfg {
            Arc::new(DfgResource {
                binding: allocation::texture(
                    device,
                    "Xor correlated DFG",
                    [DFG_SIZE; 2],
                    1,
                    1,
                    usage,
                    lease,
                ),
                completion: CookCompletionToken::default(),
            })
        } else {
            existing_dfg.expect("共享DFG已在整次纯计划固定")
        };
        let quantization = asset.quantization();
        let diffuse_dispatch = recipes.diffuse_dispatch;
        debug_assert_eq!(diffuse_dispatch, self.diffuse_dispatch);
        let version = Arc::new(HdrVersion {
            binding_reuse: self.binding_reuse,
            diffuse_dispatch,
            version_id,
            source: EnvironmentSourceIdentity::new(&asset),
            layout: layout.clone(),
            source_cube: allocation::texture(
                device,
                "Xor environment source Cube and sky",
                [layout.source_cube_size; 2],
                6,
                layout.source_mip_count,
                usage,
                tickets.source_cube,
            ),
            diffuse: allocation::texture(
                device,
                "Xor diffuse E over pi",
                [DIFFUSE_SIZE; 2],
                6,
                1,
                usage,
                tickets.diffuse,
            ),
            prefilter: allocation::texture(
                device,
                "Xor GGX roughness Cube",
                [PREFILTER_SIZE; 2],
                6,
                PREFILTER_MIPS,
                usage,
                tickets.prefilter,
            ),
            params: allocation::pending_params(device, tickets.params),
            dfg: dfg.clone(),
            sampler: self
                .bank
                .as_ref()
                .expect("完整HDR计划有bank")
                .sampler
                .clone(),
            completion: CookCompletionToken::default(),
            encoded_cooks: AtomicU64::new(0),
            maximum_absolute_quantization_error: f64::from(quantization.max_absolute_error),
            maximum_relative_quantization_error: f64::from(quantization.max_relative_error),
        });
        let pipelines = self
            .pipelines
            .get_or_insert_with(|| {
                Arc::new(CookPipelines::new_with_dispatch(device, diffuse_dispatch))
            })
            .clone();
        let scratch = Arc::new(scratch::create(
            device,
            &layout,
            &version,
            recipes,
            ScratchTickets {
                panorama: tickets.panorama,
                projection_radiance: tickets.projection_radiance,
                projection_directions: tickets.projection_directions,
                slab: tickets.slab,
            },
            pipelines,
        ));
        CreatedHdr {
            version,
            scratch,
            asset,
            parameters,
        }
    }

    pub(super) fn commit_hdr(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        plan: NewHdrPlan,
    ) {
        let CreatedHdr {
            version,
            scratch,
            asset,
            parameters,
        } = self.create_hdr_resources(device, queue, plan);
        self.hdr_asset = Some(asset.clone());
        uploads.retain_resource(scratch.panorama.lease.clone());
        uploads.write_rgba16f_mip(
            encoder,
            &scratch.panorama.texture,
            0,
            asset.rgba16f_le(),
            version.layout.source_extent,
        );
        uploads.retain_resource(version.params.lease.clone());
        uploads.write(
            encoder,
            &version.params.buffer,
            0,
            bytemuck::bytes_of(&parameters),
        );
        self.last.source_uploaded_bytes = version.layout.panorama_bytes;
        self.last.params_uploaded_bytes = 64;
        self.last.source_updates = 1;
        self.scheduled_cook = Some(scratch.clone());
        self.dfg = Some(version.dfg.clone());
        let version_id = version.version_id;
        self.hdr = Some(HdrCurrent {
            version,
            scratch: Some(scratch),
            parameters,
        });
        self.version_id = version_id;
        self.next_version = version_id + 1;
    }
}
