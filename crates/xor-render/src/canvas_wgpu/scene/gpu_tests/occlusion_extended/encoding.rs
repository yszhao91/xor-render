//! manual producer只消费真实已提交Scene；不得将本辅助链宣称整帧纯事务已接入。
use super::*;
use crate::canvas_wgpu::{scene::targets::FrameTargets, uploads::FrameUploadPool};

#[derive(Debug)]
pub(super) struct Work {
    pub selection: u32,
    pub depth: Vec<u32>,
    pub pyramid: Vec<u32>,
    pub upload_bytes: u64,
}

pub(super) struct Encoded {
    pub encoder: wgpu::CommandEncoder,
    pub reference: Option<wgpu::Texture>,
    pub work: Work,
}

pub(super) fn producer(
    device: &wgpu::Device,
    renderer: &WgpuCanvasRenderer,
    extent: [u32; 2],
    views: &[OcclusionViewDesc],
) -> OcclusionProducer {
    let mut state = OcclusionProducer::new(ResourceBudget::with_initial(1024 * 1024 * 1024, 0).0);
    let scene = &renderer.scene;
    let buffers = scene
        .instance_buffers
        .storage_buffers()
        .expect("GPU专项要求真实Storage ABI");
    let plan = state
        .plan(
            &device.limits(),
            device.features(),
            OcclusionPlanInputs {
                enabled: true,
                display_style: renderer.display_style(),
                storage_instances: scene.pipelines.storage_instances,
                mesh_revision: 1,
                mesh: &scene.mesh,
                geometry_capacities: scene.geometry_pages.capacities(),
                extent,
                views,
                capacities: SeedInputCapacities {
                    transforms: buffers[0].size(),
                    appearances: buffers[1].size(),
                    references: buffers[2].size(),
                    metadata: buffers[3].size(),
                    materials: scene.instance_buffers.material_buffer().unwrap().size(),
                },
            },
        )
        .unwrap();
    if plan.has_render_work() {
        let candidate = state.stage_new_program(
            device,
            ScenePipelineInputs {
                shader: &scene.pipelines.shader,
                scene_layout: &scene.pipelines.uniform_layout,
            },
        );
        state.publish_program(candidate);
    }
    state.commit(
        device,
        plan,
        ScenePipelineInputs {
            shader: &scene.pipelines.shader,
            scene_layout: &scene.pipelines.uniform_layout,
        },
    );
    state
}

#[allow(clippy::too_many_arguments)]
pub(super) fn record(
    device: &wgpu::Device,
    renderer: &WgpuCanvasRenderer,
    state: &mut OcclusionProducer,
    pool: &mut FrameUploadPool,
    extent: [u32; 2],
    views: &[OcclusionViewDesc],
    main_reference: bool,
) -> Encoded {
    let scene = &renderer.scene;
    let buffers = scene.instance_buffers.storage_buffers().unwrap();
    let mut encoder = device.create_command_encoder(&Default::default());
    let mut uploads = pool.begin(device).unwrap();
    let selection = state.encode_selection(
        device,
        &mut encoder,
        &mut uploads,
        SeedInputBuffers {
            transforms: buffers[0],
            appearances: buffers[1],
            references: buffers[2],
            metadata: buffers[3],
            materials: scene.instance_buffers.material_buffer().unwrap(),
            read_leases: [
                scene.instance_buffers.storage_leases().unwrap()[2],
                scene.instance_buffers.storage_leases().unwrap()[3],
                scene.instance_buffers.material_lease().unwrap(),
            ],
        },
        None,
    );
    let depth = views
        .iter()
        .map(|v| {
            state.encode_depth(
                &mut encoder,
                &mut uploads,
                v.slot,
                scene.light_binding(v.slot as usize),
                scene.view_uniforms.offset(v.slot),
                &scene.geometry_pages,
                None,
            )
        })
        .collect();
    let pyramid = views
        .iter()
        .map(|v| state.encode_pyramid(&mut encoder, &mut uploads, v.slot, None))
        .collect();
    let reference = main_reference.then(|| {
        let texture = preparation::texture(device, extent, wgpu::TextureFormat::Depth32Float);
        let mut targets = FrameTargets::new_probe_targets(device, extent[0], extent[1]);
        targets.depth = texture.create_view(&Default::default());
        let frame_views =
            super::super::view_plan::resolve(renderer, &fixture::requests(views), extent);
        scene.draw_hdr(
            &mut encoder,
            &mut uploads,
            &targets,
            &frame_views,
            renderer.display_style(),
            Default::default(),
        );
        texture
    });
    let work = Work {
        selection,
        depth,
        pyramid,
        upload_bytes: uploads.bytes,
    };
    uploads.finish(&mut encoder);
    Encoded {
        encoder,
        reference,
        work,
    }
}
