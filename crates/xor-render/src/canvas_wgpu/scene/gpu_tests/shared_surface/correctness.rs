//! 输出数值与来源独立核验；所有路径公共同帧复制，原主颜色必须严格相同。
use super::*;

#[test]
#[ignore = "真实GPU：共享depth/normal/ID与Mask/Blend、1/4×、Storage/Attributes、Flat/HISM/LOD/Count实际主路由"]
fn shared_surface_values_and_original_ids_match_all_actual_routes() {
    for attributes in [false, true] {
        let context = fixture::context(attributes);
        for samples in [SceneMsaaMode::Disabled, SceneMsaaMode::Msaa4x] {
            for route in 0..=if attributes { 0 } else { 3 } {
                let label = format!(
                    "e65-shared-attributes{attributes}-samples{}-route{route}",
                    samples.sample_count()
                );
                let mut renderer = fixture::renderer(&context, samples, route);
                let baseline = submit(
                    encode(
                        &mut renderer,
                        &context,
                        EXTENT,
                        &fixture::requests(CanvasAuxiliaryOutputs::NONE),
                    )
                    .unwrap(),
                    &context,
                    &format!("{label}-disabled"),
                );
                assert!(baseline.1.is_empty() && baseline.2.is_empty());
                assert_eq!(
                    renderer.diagnostics().shared_surface.texture_capacity_bytes,
                    0
                );
                assert_eq!(
                    renderer
                        .diagnostics()
                        .shared_surface
                        .identity_capacity_bytes,
                    0
                );
                let (rgba, copies, hits) = submit(
                    encode(&mut renderer, &context, EXTENT, &fixture::requests(ALL)).unwrap(),
                    &context,
                    &label,
                );
                assert_eq!(rgba, baseline.0, "辅助producer/resolve不能改变原主图");
                assert_eq!(copies.len(), 2);
                assert_eq!(hits.len(), 4);
                for hit in hits {
                    let local_x = hit.pixel[0] - hit.metadata.rect.x;
                    assert_eq!(
                        hit.object_id.as_deref(),
                        Some(if local_x < 24 {
                            "back-original"
                        } else {
                            "front-original"
                        })
                    );
                    assert_ne!(hit.metadata.identity_generation, 0);
                }
                for (metadata, depth, normal, id) in copies {
                    assert_eq!(metadata.source_sample_count, samples.sample_count());
                    for x in [12, 36] {
                        let index = (24 * EXTENT[0] + metadata.rect.x + x) as usize;
                        let expected_depth = if x < 24 {
                            (10.0_f32 - 4.0) / 9.9
                        } else {
                            (10.0_f32 - 3.0) / 9.9
                        };
                        assert!(
                            (depth[index] - expected_depth).abs() < 2e-6,
                            "{label}: depth={}",
                            depth[index]
                        );
                        assert_ne!(id[index], 0);
                        let expected = if x < 24 {
                            [0.0, 0.0, 1.0, 0.8]
                        } else {
                            let xyz = [
                                210.0_f32 / 255.0 * 2.0 - 1.0,
                                160.0 / 255.0 * 2.0 - 1.0,
                                235.0 / 255.0 * 2.0 - 1.0,
                            ];
                            let length = xyz.into_iter().map(|v| v * v).sum::<f32>().sqrt();
                            [
                                xyz[0] / length,
                                xyz[1] / length,
                                xyz[2] / length,
                                0.6 * 128.0 / 255.0,
                            ]
                        };
                        for (actual, expected) in normal[index].into_iter().zip(expected) {
                            assert!(
                                (actual - expected).abs() < 0.001,
                                "{label}: normal/roughness={:?}, expected={expected}",
                                normal[index]
                            );
                        }
                    }
                    let background = (metadata.rect.x + 1) as usize;
                    assert_eq!(depth[background], 0.0);
                    assert_eq!(normal[background], [0.0; 4]);
                    assert_eq!(id[background], 0);
                    if samples == SceneMsaaMode::Msaa4x {
                        // 部分覆盖像素也必须是一个完整表面，不能把normal/ID平均为第三种值。
                        for (depth, (normal, id)) in depth.iter().zip(normal.iter().zip(id.iter()))
                        {
                            if *id != 0 {
                                assert!(*depth > 0.0);
                                let length = normal[..3].iter().map(|v| v * v).sum::<f32>().sqrt();
                                assert!((length - 1.0).abs() < 0.002);
                            }
                        }
                    }
                }
                let diagnostics = renderer.diagnostics();
                assert_eq!(diagnostics.shared_surface.produced_view_count, 2);
                assert!(diagnostics
                    .passes
                    .contains(&ProductionPass::ScreenSurfaceResolve));
                if route == 2 {
                    assert!(diagnostics.capabilities.gpu_spatial_visibility);
                }
                if route == 3 {
                    assert!(diagnostics.capabilities.gpu_mesh_lod);
                }
                if route >= 2 {
                    assert!(diagnostics.capabilities.gpu_multi_draw_count);
                    let actual = diagnostics
                        .cpu_pass_timings
                        .iter()
                        .find(|pass| pass.pass == ProductionPass::ScreenSurface)
                        .unwrap();
                    assert!(
                        actual.work.multi_draw_indexed_indirect_count_calls > 0,
                        "共享surface必须实际消费Count，不能用capability代替"
                    );
                }
                eprintln!(
                    "E65 {label}: {:?}; programs={:?}; pool={:?}",
                    diagnostics.shared_surface,
                    diagnostics.scene_programs,
                    diagnostics.attachment_pool
                );
            }
        }
    }
}

#[test]
#[ignore = "真实GPU：Reverse远面depth0保持normal/ID，不把clear0当唯一覆盖谓词"]
fn shared_surface_preserves_covered_far_plane_samples() {
    let context = fixture::context(false);
    let camera = CanvasSceneCamera {
        position: [0.0, 0.0, 1.0],
        target: Some([0.0; 3]),
        up: Some([0.0, 1.0, 0.0]),
        projection: CanvasProjection::Orthographic {
            vertical_size: 2.8,
            near: 0.5,
            far: 1.0,
        },
        rotation_degrees: [0.0; 3],
        cull_mask: crate::canvas_scene::CanvasLayerMask::default_camera(),
    };
    for samples in [SceneMsaaMode::Disabled, SceneMsaaMode::Msaa4x] {
        for outputs in [
            ALL,
            CanvasAuxiliaryOutputs {
                normal_roughness: true,
                ..Default::default()
            },
            CanvasAuxiliaryOutputs {
                object_id: true,
                ..Default::default()
            },
        ] {
            let mut renderer = fixture::renderer(&context, samples, 0);
            let mut requests = fixture::requests(outputs);
            for request in &mut requests {
                request.view_camera = Some(crate::canvas::RenderViewCamera {
                    camera,
                    cut_revision: 0,
                    visibility_distance: Default::default(),
                });
            }
            let label = format!(
                "e65-shared-far-samples{}-mask{}",
                samples.sample_count(),
                outputs.bits()
            );
            let (_, copies, hits) = submit(
                encode(&mut renderer, &context, EXTENT, &requests).unwrap(),
                &context,
                &label,
            );
            for (metadata, depth, normal, id) in copies {
                let index = (24 * EXTENT[0] + metadata.rect.x + 36) as usize;
                if outputs.depth {
                    assert_eq!(depth[index], 0.0);
                }
                if outputs.normal_roughness {
                    assert!(normal[index][3] > 0.04);
                }
                if outputs.object_id {
                    assert_ne!(id[index], 0);
                }
            }
            for hit in hits {
                assert_eq!(
                    hit.object_id.as_deref(),
                    if hit.pixel[0] - hit.metadata.rect.x < 24 {
                        None
                    } else {
                        Some("front-original")
                    }
                );
            }
        }
    }
}
