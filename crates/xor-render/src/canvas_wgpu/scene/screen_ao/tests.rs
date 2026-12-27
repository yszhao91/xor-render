//! 真Shader解析、同次view与原全live预算/图资源合同，不冒充GPU画质。
mod fixture;
use super::*;
use crate::{
    canvas::{
        CanvasAuxiliaryOutputs as Outputs, PhysicalCanvasRect as Rect,
        RenderCanvasProfile as Profile,
    },
    canvas_wgpu::{camera::OrbitCamera, resource_budget::ResourceBudget, views::FrameViewsPlan},
    production::{
        CompiledProductionGraph, ProductionPass as P, ProductionRendererConfig, SceneMsaaMode,
        ScreenAoGraphLayout, ScreenAoGraphUniform, ScreenAoGraphView, ScreenAoMode, TemporalAaMode,
    },
};
use fixture::*;
use std::sync::Arc;
#[test]
fn e81_screen_ao_shader_view_target_budget_and_actual_graph_contract() {
    let shader = super::pipeline::shader();
    assert_eq!(shader.matches("obscurance += gather_tap(").count(), 32);
    assert_eq!(shader.matches("sum += filter_").count(), 25);
    let (before, after) = shader.split_once("sum += filter_center(pixel,n);").unwrap();
    assert_eq!(before.matches("sum += filter_tap(").count(), 12);
    assert_eq!(after.matches("sum += filter_tap(").count(), 12);
    assert!(!shader.contains("filter_tap(pixel,p,n,vec2<i32>(0,0))"));
    let module = wgpu::naga::front::wgsl::parse_str(&shader).unwrap();
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::all(),
    )
    .validate(&module)
    .unwrap();
    assert_eq!(std::mem::size_of::<params::ScreenAoParams>(), 160);
    let limits = wgpu::Limits::default();
    let (stride, uniform_bytes) = uniform::capacity(&limits).unwrap();
    assert_eq!(
        stride,
        160_u32.div_ceil(limits.min_uniform_buffer_offset_alignment)
            * limits.min_uniform_buffer_offset_alignment
    );
    assert_eq!(uniform_bytes, u64::from(stride) * 16);
    let tiny = wgpu::Limits {
        max_sampled_textures_per_shader_stage: 2,
        ..limits.clone()
    };
    assert!(uniform::capacity(&tiny).is_err());
    let (budget, seed) = ResourceBudget::with_initial(uniform_bytes * 2, 0);
    let mut reservation = budget.reserve(uniform_bytes).unwrap();
    let owner = reservation.lease(uniform_bytes).unwrap();
    drop(reservation);
    let pending = owner.clone();
    drop(owner);
    let replacement = budget.reserve(uniform_bytes).unwrap();
    assert!(budget.reserve(1).is_err(), "held旧Uniform费用不能预支退款");
    drop(replacement);
    assert_eq!(budget.used_bytes(), uniform_bytes);
    drop(pending);
    drop(seed);
    assert_eq!(budget.used_bytes(), 0);

    let config = ProductionRendererConfig {
        screen_ao: ScreenAoMode::Ssao,
        ..Default::default()
    };
    let orbit = OrbitCamera::default();
    let game = request("game", Profile::Game, Rect::new(0, 0, 32, 32));
    let cad = request("cad", Profile::Cad, Rect::new(32, 0, 32, 32));
    let views = FrameViewsPlan::plan_for_effects(
        &[game.clone(), cad.clone()],
        [64, 32],
        &orbit,
        1,
        config,
        0,
    )
    .unwrap();
    assert_eq!(views.views()[0].requested_auxiliary_outputs, Outputs::NONE);
    assert!(
        views.views()[0].auxiliary_outputs.depth
            && views.views()[0].auxiliary_outputs.normal_roughness
    );
    assert!(
        !views.views()[0].auxiliary_outputs.motion_vectors
            && !views.views()[0].auxiliary_outputs.object_id
    );
    assert_eq!(
        views.views()[1].auxiliary_outputs,
        Outputs::NONE,
        "CAD不自动分配Surface"
    );
    assert!(FrameViewsPlan::plan_for_effects(
        &[game.clone(), game.clone()],
        [64, 32],
        &orbit,
        1,
        config,
        0
    )
    .is_err());
    let mut overlap = cad;
    overlap.rect = Rect::new(31, 0, 32, 32);
    assert!(
        FrameViewsPlan::plan_for_effects(&[game, overlap], [64, 32], &orbit, 1, config, 0).is_err()
    );
    let temporal = FrameViewsPlan::plan_for_effects(
        &[request("taa", Profile::Game, Rect::new(3, 2, 32, 32))],
        [32, 32],
        &orbit,
        1,
        ProductionRendererConfig {
            temporal_aa: TemporalAaMode::Taa,
            ..config
        },
        5,
    )
    .unwrap();
    let view = temporal.views()[0];
    let params = params::ScreenAoParams::new(&view, config.screen_ao_settings);
    let words = bytemuck::cast_slice::<_, f32>(std::slice::from_ref(&params));
    assert_eq!(
        &words[..16],
        &matrix(view.raster_camera().inverse_view_projection())
    );
    assert!(view.auxiliary_outputs.normal_roughness && view.auxiliary_outputs.motion_vectors);
    for mode in [SceneMsaaMode::Disabled, SceneMsaaMode::Msaa4x] {
        let base = super::super::targets::FrameTargetLayout::new_with_sampling(
            &limits,
            [32, 16],
            false,
            false,
            mode,
        )
        .unwrap();
        let outputs = Outputs {
            depth: true,
            normal_roughness: true,
            ..Outputs::NONE
        };
        let ao = base
            .with_auxiliary(outputs)
            .unwrap()
            .with_screen_ao(true)
            .unwrap();
        assert_eq!(
            ao.logical_bytes() - base.logical_bytes(),
            (8 * u64::from(mode.sample_count()) + 12 + 2) * 32 * 16
        );
        assert_eq!(ao.resource_count() - base.resource_count(), 5);
        assert_eq!(ao.with_screen_ao(true).unwrap(), ao);
        assert_eq!(
            ao.with_screen_ao(false).unwrap(),
            base.with_auxiliary(outputs).unwrap()
        );
        assert!(ao.with_auxiliary(Outputs::NONE).is_err());
        assert!(base.with_screen_ao(true).is_err());
    }

    let auxiliary = auxiliary();
    let layout = ScreenAoGraphLayout::new(
        [32, 16],
        vec![ScreenAoGraphView {
            output_slot: 0,
            rect: Rect::new(0, 0, 32, 16),
        }],
        tex(5, 512, crate::production::AuxiliaryGraphFormat::R8Unorm),
        tex(6, 512, crate::production::AuxiliaryGraphFormat::R8Unorm),
        ScreenAoGraphUniform {
            allocation_id: 7,
            logical_bytes: uniform_bytes,
            stride: u64::from(stride),
        },
        &auxiliary,
    )
    .unwrap();
    let graph = CompiledProductionGraph::compile(config)
        .unwrap()
        .with_auxiliary_outputs(config, Arc::new(auxiliary.clone()))
        .unwrap()
        .with_screen_ao_resources(config, Arc::new(layout.clone()))
        .unwrap();
    let position = |p| graph.passes().iter().position(|v| *v == p).unwrap();
    assert!(position(P::ScreenSurface) < position(P::ScreenSurfaceResolve));
    assert!(position(P::ScreenSurfaceResolve) < position(P::ScreenAo));
    assert!(position(P::ScreenAo) < position(P::ScreenAoFilter));
    assert!(position(P::ScreenAoFilter) < position(P::HdrForward));
    assert_eq!(
        graph.screen_ao_layout().uniform().unwrap().logical_bytes,
        uniform_bytes
    );
    // 双附件须来自两个独立租约。重复身份或字节数错配不允许进入正式图。
    let compile = |pair, extra| {
        let mut aux = auxiliary.clone();
        aux.shared_main_depth = true;
        aux.split_light = Some(pair);
        aux.deferred_material = extra;
        CompiledProductionGraph::compile(config)
            .unwrap()
            .with_auxiliary_outputs(config, Arc::new(aux))
            .unwrap()
            .with_screen_ao_resources(config, Arc::new(layout.clone()))
    };
    let pair = [(8, 8192), (9, 8192)];
    compile(pair, Some([(10, 8192), (11, 8192)])).unwrap();
    assert!(compile(pair, Some([(9, 8192), (11, 8192)])).is_err());
    assert!(compile(pair, Some([(10, 8192), (10, 8192)])).is_err());
    let compile_pair = |pair| compile(pair, None);
    let split = compile_pair([(8, 8192), (9, 8192)]).unwrap();
    let sequence = |p| split.passes().iter().position(|v| *v == p).unwrap();
    assert!(sequence(P::ScreenSurface) < sequence(P::ScreenAo));
    assert!(sequence(P::ScreenAoFilter) < sequence(P::HdrForward));
    assert!(compile_pair([(8, 8192), (8, 8192)]).is_err());
    assert!(compile_pair([(8, 8192), (9, 8191)]).is_err());
    assert!(compile_pair([(8, 8192), (6, 8192)]).is_err());
    assert!(compile_pair([(2, 8192), (9, 8192)]).is_err());
    assert!(ScreenAoGraphLayout::new(
        [32, 16],
        layout.views().to_vec(),
        tex(5, 512, crate::production::AuxiliaryGraphFormat::R8Unorm),
        layout.filtered().unwrap(),
        ScreenAoGraphUniform {
            allocation_id: 5,
            logical_bytes: uniform_bytes,
            stride: u64::from(stride)
        },
        &auxiliary
    )
    .is_err());
    let off = ProductionRendererConfig::default();
    assert!(CompiledProductionGraph::compile(off)
        .unwrap()
        .passes()
        .iter()
        .all(|p| !matches!(p, P::ScreenAo | P::ScreenAoFilter)));
    assert!(graph
        .with_screen_ao_resources(off, Arc::new(layout))
        .is_err());
}
