//! 首次联合prepare后混合NPOT/Buffer/HDR行复制；全部观察句柄配对原票据。
mod admission;
use super::super::super::SCENE_PARAMS_SIZE;
use super::*;
use crate::canvas_wgpu::scene::{EnvironmentPlanInputs, EnvironmentPlanningBase};
use crate::canvas_wgpu::uploads::FRAME_UNIFORM_RESERVE;
use crate::production::{RenderAssetSnapshot, RenderTextureAsset, RenderTextureMip};
use admission::admission;

mod readback;
use readback::rows;

const CHUNK: u64 = 65540;

#[test]
#[ignore = "真实GPU：65541B设备上限、NPOT全mip前缀/业务Buffer/HDR2304B行混合首准入"]
fn mixed_npot_prefix_and_hdr_rows_fit_first_whole_frame_admission() {
    // 两边均走attributes，唯一容量差是源chunk；HDR采样仍为FullBindings。
    let limits = wgpu::Limits {
        max_buffer_size: 65541,
        max_storage_buffers_per_shader_stage: 0,
        ..Default::default()
    };
    let (device, queue) = device_with_limits(false, Some(limits));
    let (large, large_queue) = device_with_limits(
        false,
        Some(wgpu::Limits {
            max_storage_buffers_per_shader_stage: 0,
            ..Default::default()
        }),
    );
    assert_eq!(device.limits().max_buffer_size, 65541);
    assert!(large.limits().max_buffer_size > CHUNK);
    for (case, extents) in [
        [[509, 257], [37, 19], [65, 129]],
        [[129, 65], [73, 35], [17, 257]],
    ]
    .into_iter()
    .enumerate()
    {
        let asset = fixtures::analytic(258, fixtures::Field::Direction, 1);
        assert!(asset
            .rgba16f_le()
            .as_chunks::<{ 258 * 8 }>()
            .0
            .windows(2)
            .all(|rows| rows[0] != rows[1]));
        let (mut scene, mut assets) = fixtures::scene(&asset);
        assets.textures = extents
            .into_iter()
            .enumerate()
            .map(|(i, extent)| texture(i, extent))
            .collect();
        let slots = &mut scene.objects[0].material.inline_textures;
        slots.base_color = Some("npot0".into());
        slots.metallic_roughness = Some("npot1".into());
        slots.occlusion = Some("npot2".into());
        let config = support::config();
        let mut renderer = support::renderer(&device, &scene, &assets, config);
        let uploads = renderer.upload_pool.begin(&device).unwrap();
        assert_eq!(uploads.max_chunk_bytes(), CHUNK);
        assert_eq!(uploads.capacity(), 0);
        drop(uploads);
        let required = admission(&renderer, &device, &scene, &assets);
        let capacities: Vec<_> = (0..required.div_ceil(CHUNK))
            .map(|i| {
                (required - i * CHUNK)
                    .max(65536)
                    .next_power_of_two()
                    .min(CHUNK)
            })
            .collect();
        let pending = support::frame::encode(&mut renderer, &device, &queue, [64, 64]).unwrap();
        let outputs = renderer.scene.environment.test_outputs().unwrap();
        let d = renderer.diagnostics().clone();
        assert_eq!(d.local_lighting.uploaded_light_bytes, 0);
        assert_eq!(d.upload_scatter_dispatches, 0);
        assert_eq!(
            d.frame_staging_capacity_bytes,
            capacities.iter().sum::<u64>()
        );
        assert_eq!(d.upload_pool_reserved_bytes, d.frame_staging_capacity_bytes);
        assert!(
            d.uploaded_vertex_bytes > 0
                && d.uploaded_index_bytes > 0
                && d.uploaded_instance_bytes > 0
        );
        // 属性路径另写一个 32 × vec4<u32> 的命名材质参数块。
        // 224 B 基础材质由映射初始化，只有命名块经过本帧暂存复制。
        let named = renderer
            .scene
            .materials
            .as_ref()
            .unwrap()
            .named_capacity_bytes();
        assert_eq!(named, 512);
        assert_eq!(
            d.uploaded_material_parameter_bytes,
            named + super::super::super::materials::MaterialParameters::BYTE_SIZE
        );
        let business = [
            d.uploaded_vertex_bytes,
            d.uploaded_index_bytes,
            d.uploaded_instance_bytes,
            named,
        ];
        let mut used = vec![0; capacities.len()];
        let mut padded = 0;
        let mut commands = 0;
        for mip in assets.textures.iter().flat_map(|t| &t.mips) {
            let stride = u64::from((mip.width * 4).div_ceil(256) * 256);
            padded += stride * u64::from(mip.height);
            commands += placement(&capacities, &mut used, stride, u64::from(mip.height), 256);
        }
        for bytes in business {
            commands += placement(&capacities, &mut used, 1, bytes, 8);
        }
        assert!(
            used.iter()
                .any(|bytes| *bytes > 0 && !bytes.is_multiple_of(2304)),
            "HDR不能从独立空池开始"
        );
        let hdr_copies = placement(&capacities, &mut used, 2304, 129, 256);
        assert!(hdr_copies >= 5);
        commands += hdr_copies;
        let uniforms = [64, SCENE_PARAMS_SIZE, 48];
        for bytes in uniforms {
            commands += placement(&capacities, &mut used, 1, bytes, 8);
        }
        let expected_bytes = padded
            + business.into_iter().sum::<u64>()
            + 2304 * 129
            + uniforms.into_iter().sum::<u64>();
        assert_eq!(d.frame_upload_bytes, expected_bytes);
        assert_eq!(d.frame_upload_copy_commands, commands);
        assert_eq!(d.environment.source_uploaded_bytes, 258 * 129 * 8);
        assert_eq!(d.environment.params_uploaded_bytes, 64);
        let actual = pending.submit(&device, &queue);
        let expected = state::fresh(&large, &large_queue, &scene, &assets, config);
        let label = format!("e36-upload-rows-case{case}");
        support::save_frame(&label, &actual);
        support::save_frame(&format!("{label}-large-fresh"), &expected);
        assert_eq!(actual, expected);
        let panorama = rows(
            &outputs.panorama.as_ref().unwrap().texture,
            0,
            8,
            &device,
            &queue,
        );
        super::super::image::save(&format!("{label}-panorama"), "rgba16f", &panorama);
        assert_eq!(
            panorama.as_slice(),
            asset.rgba16f_le(),
            "每行/全图half必须逐字节一致"
        );
        for texture in &assets.textures {
            let owner = renderer
                .scene
                .materials
                .as_ref()
                .unwrap()
                .test_asset_texture_with_resource(&texture.key);
            for (level, mip) in texture.mips.iter().enumerate() {
                let bytes = rows(&owner.0, level as u32, 4, &device, &queue);
                super::super::image::save(
                    &format!("{label}-{}-mip{level}", texture.key),
                    "rgba",
                    &bytes,
                );
                assert_eq!(bytes.as_slice(), mip.rgba8.as_ref());
            }
            drop(owner);
        }
        drop(outputs);
        state::settle(&mut renderer, &device, &queue);
        let stable = support::frame::encode(&mut renderer, &device, &queue, [64, 64])
            .unwrap()
            .submit(&device, &queue);
        assert_eq!(stable, expected);
        let stable_d = renderer.diagnostics();
        assert_eq!(
            stable_d.environment.source_uploaded_bytes + stable_d.environment.params_uploaded_bytes,
            0
        );
        assert!(!stable_d.environment.cook_required);
        assert_eq!(
            stable_d.uploaded_vertex_bytes
                + stable_d.uploaded_index_bytes
                + stable_d.uploaded_instance_bytes,
            0
        );
        // 场景参数和 Post48仍是每帧真实Uniform Copy，不将0资产上传冒称总Copy0。
        assert_eq!(
            (
                stable_d.frame_upload_bytes,
                stable_d.frame_upload_copy_commands
            ),
            (SCENE_PARAMS_SIZE + 48, 2)
        );
        support::save_report(
            &format!("{label}-report"),
            serde_json::json!({
                "max_buffer_size":65541,"chunk_bytes":CHUNK,"panorama_stride":2304,
                "first_whole_required":required,"first_capacity":d.frame_staging_capacity_bytes,
                "padded_rgba8_bytes":padded,"business_buffer_bytes":business,
                "actual_upload_bytes":d.frame_upload_bytes,"actual_copy_commands":d.frame_upload_copy_commands,
                "expected_upload_bytes":expected_bytes,"expected_copy_commands":commands,"hdr_copies":hdr_copies,
                "stable_asset_environment_copies":0,"stable_uniform_copies":2,"stable_cook":false,
                "late_allocation_observed_by_capacity":false,"device_allocation_counter":null
            }),
        );
    }
}

fn texture(index: usize, extent: [u32; 2]) -> RenderTextureAsset {
    let levels = 32 - extent[0].max(extent[1]).leading_zeros();
    let mips = (0..levels)
        .map(|level| {
            let width = (extent[0] >> level).max(1);
            let height = (extent[1] >> level).max(1);
            let rgba8 = (0..height)
                .flat_map(|y| {
                    (0..width).flat_map(move |x| {
                        [
                            ((x * 17 + y * 3 + level * 29) % 251) as u8,
                            ((x * 7 + y * 31 + index as u32 * 13) % 239) as u8,
                            ((x * 23 + y * 11 + level * 5) % 233) as u8,
                            255,
                        ]
                    })
                })
                .collect::<Vec<_>>()
                .into();
            RenderTextureMip {
                width,
                height,
                rgba8,
            }
        })
        .collect();
    RenderTextureAsset {
        cooked_bc7: None,
        mip_provenance: None,
        key: format!("npot{index}"),
        revision: 1,
        srgb: false,
        mips,
    }
}

/// 独立按ABI写入顺序计算Copy数；raw GPU字节和最终图像仍是正确性的主oracle。
fn placement(
    capacities: &[u64],
    used: &mut [u64],
    unit: u64,
    mut count: u64,
    alignment: u64,
) -> u32 {
    let mut copies = 0;
    for (capacity, offset) in capacities.iter().zip(used) {
        if count == 0 {
            break;
        }
        let aligned = offset.div_ceil(alignment) * alignment;
        let taken = capacity.saturating_sub(aligned) / unit;
        let taken = taken.min(count);
        if taken == 0 {
            continue;
        }
        *offset = aligned + taken * unit;
        count -= taken;
        copies += 1;
    }
    assert_eq!(count, 0, "首prepare之后不得通过新建chunk补救");
    copies
}
