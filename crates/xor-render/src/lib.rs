//! Xor 渲染模块的公共模块面。
//!
//! 具体类型重导出集中在 `exports`，本聚合文件只声明模块并装配公共 API。
// 设备、帧参与者和资源复用原Arc身份；WASM只在原页面使用，不增加Send/Sync资格。
#![cfg_attr(
    target_arch = "wasm32",
    allow(
        clippy::arc_with_non_send_sync,
        reason = "原GPU身份/寿命合同跨平台一致，Web不跨线程传递句柄"
    )
)]

pub mod advanced_lighting;
pub mod advanced_post_processing;
pub mod async_compute;
pub mod backend;
pub mod batch_renderer;
pub mod batch_rendering;
pub mod bind_group;
pub mod canvas;
pub mod canvas_scene;
pub mod canvas_tiles;
#[cfg(feature = "wgpu-backend")]
pub mod canvas_wgpu;
pub mod canvas_world;
pub mod depth_of_field;
pub mod gpu_buffer;
pub mod gpu_particle_system;
pub mod gpu_profiler;
pub mod instance_buffer;
pub mod lod;
pub mod material;
pub mod material_editor;
pub mod material_type;
pub mod mesh_builder;
pub mod particle_editor;
pub mod particle_system;
pub mod pipeline_state;
pub mod post_process_stack_editor;
pub mod production;
pub mod reflection_probe;
pub mod render_command;
pub mod render_pass;
pub mod shader;
pub mod shader_cache;
pub mod skybox;
pub mod ssr;
pub mod texture;
pub mod texture_manager;
pub mod texture_streaming;
pub mod vertex;
pub mod volumetric_fog_atmosphere;
pub mod volumetric_lighting;

pub mod brdf;
pub mod ibl;
pub mod material_presets;
pub mod pbr_material;

pub mod light_attenuation;
pub mod light_probe;
pub mod light_volume;
pub mod shadow_map;

pub mod camera;
pub mod global_illumination;
pub mod light;
pub mod material_system;
pub mod material_variant;
pub mod mesh_renderer;
pub mod post_process;
pub mod render_graph;
pub mod render_pipeline;
pub mod shader_compiler;
pub mod tile_renderer;
pub mod volumetric_light;

mod context;
mod exports;

pub use exports::*;
