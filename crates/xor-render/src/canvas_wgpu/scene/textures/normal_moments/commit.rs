//! 原texture联合reservation先准入三owner，提交只消费凭证；恢复不信取消的bank初始化。
use super::{
    owner::{MomentCache, MomentPair, MomentTexture},
    plan::MomentPlan,
};
use crate::canvas_wgpu::{resource_budget::ResourceReservation, uploads::FrameUploads};
impl MomentCache {
    pub(in crate::canvas_wgpu::scene::textures) fn commit(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        uploads: &mut FrameUploads<'_>,
        plan: MomentPlan,
        reservation: &mut ResourceReservation,
    ) {
        if !plan.enabled {
            *self = Self::default();
            return;
        }
        self.enabled = true;
        if plan.bank_needed {
            let planes = std::array::from_fn(|_| {
                MomentTexture::create(
                    device,
                    [1, 1],
                    1,
                    reservation.lease(8).expect("统计bank与作者已联合准入"),
                )
            });
            // 中性+Z：available=0，统计Shader不据此声称侧载存在。
            for (plane, data) in planes.iter().zip([[0, 0, 0, 0, 0, 60, 0, 0], [0; 8]]) {
                uploads.retain_resource(plane.lease.clone());
                uploads.write_rgba16f_mip(encoder, &plane.texture, 0, &data, [1, 1]);
            }
            self.bank = Some(MomentPair {
                planes,
                revision: None,
            });
        }
        self.pairs.retain(|key, _| plan.live.contains(key));
        for action in plan.actions {
            let descriptor = &action.revision.descriptor;
            let bytes = descriptor
                .logical_plane_bytes()
                .expect("统计费用已纯计划校验");
            let planes = std::array::from_fn(|_| {
                MomentTexture::create(
                    device,
                    descriptor.extent,
                    descriptor.mip_count,
                    reservation.lease(bytes).expect("两plane完整费用已联合准入"),
                )
            });
            for ((plane, plans), index) in planes.iter().zip(action.mips).zip(0..2) {
                uploads.retain_resource(plane.lease.clone());
                for (level, mip_plan) in plans.into_iter().enumerate() {
                    let mip = &action.chain.mips[descriptor.first_source_mip as usize + level];
                    let data = if index == 0 {
                        &mip.mean_qxx
                    } else {
                        &mip.qyy_cross
                    };
                    debug_assert_eq!(mip_plan.logical_bytes, data.len() as u64);
                    uploads.write_rgba16f_mip(
                        encoder,
                        &plane.texture,
                        level as u32,
                        data,
                        mip_plan.extent,
                    );
                }
            }
            self.pairs.insert(
                action.key,
                MomentPair {
                    planes,
                    revision: Some(action.revision),
                },
            );
        }
        self.directory = plan.directory;
    }
}
