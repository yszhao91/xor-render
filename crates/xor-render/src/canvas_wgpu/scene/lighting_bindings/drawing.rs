//! 真正逐draw消费有限Main族；基础Surface/阴影BG和玻璃背景目录保持独立。
use crate::{
    canvas::RenderCanvasProfile,
    canvas_wgpu::{
        scene::{
            material_programs::AuthorRasterRole,
            materials::{MaterialBindingKey, MaterialGpuCache},
            pipeline::{raster::SurfacePipelines, TransparentPipelines},
            SceneRenderer,
        },
        uploads::FrameUploads,
    },
};
impl SceneRenderer {
    pub(in crate::canvas_wgpu::scene) fn main_layer_key(
        &self,
        key: &MaterialBindingKey,
        profile: RenderCanvasProfile,
        glass: bool,
    ) -> usize {
        let ao =
            profile != RenderCanvasProfile::Cad && self.screen_ao_lighting_snapshot().is_some();
        let k = super::super::pipeline::main_layers::key(key, ao)
            + 32 * usize::from(self.local_shadow_lighting_snapshot().is_some())
            + 64 * usize::from(
                profile != RenderCanvasProfile::Cad && self.environment.reflection_probes_enabled(),
            );
        if glass {
            k
        } else {
            k & !4
        }
    }
    pub(in crate::canvas_wgpu::scene) fn main_surface_for(
        &self,
        key: &MaterialBindingKey,
        default_optics: bool,
        profile: RenderCanvasProfile,
        visible: bool,
        glass: bool,
        raster: u8,
    ) -> &SurfacePipelines {
        let k = self.main_layer_key(key, profile, glass);
        if let Some(program) = key.program_digest() {
            return self
                .pipelines
                .author_programs
                .surface_for(super::super::material_programs::AuthorVariantKey {
                    family: k,
                    program,
                    controlled: key.control_key().is_some(),
                    raster,
                    role: if visible {
                        AuthorRasterRole::Visible
                    } else {
                        AuthorRasterRole::Direct
                    },
                })
                .expect("实际程序/family必须在同批共同准入");
        }
        if k >= 8 {
            self.pipelines.main_layer_surface(k, visible)
        } else if glass {
            self.pipelines.glass_surface(k & 3)
        } else {
            if let Some(surface) = self.pipelines.untextured_surface(visible).filter(|slots| {
                slots.has_slot(raster)
                    && k == 0
                    && (default_optics || !self.pipelines.specializes_default_optics())
                    && key.untextured_builtin()
            }) {
                return surface;
            }
            self.pipelines
                .surface_for(key.coated(), key.specular_textured(), visible)
        }
    }
    pub(in crate::canvas_wgpu::scene) fn main_transparent_for(
        &self,
        key: &MaterialBindingKey,
        profile: RenderCanvasProfile,
        glass: bool,
        raster: u8,
    ) -> &TransparentPipelines {
        let k = self.main_layer_key(key, profile, glass);
        if let Some(program) = key.program_digest() {
            return self
                .pipelines
                .author_programs
                .transparent_for(super::super::material_programs::AuthorVariantKey {
                    family: k,
                    program,
                    controlled: key.control_key().is_some(),
                    raster,
                    role: AuthorRasterRole::Transparent,
                })
                .expect("实际作者透明PSO必须同批准入");
        }
        if k >= 8 {
            self.pipelines.main_layer_transparent(k)
        } else if glass {
            self.pipelines.glass_transparent(k & 3)
        } else {
            self.pipelines
                .transparent_for(key.coated(), key.specular_textured())
        }
    }
    #[expect(
        clippy::too_many_arguments,
        reason = "原pass、材质票据、实际view槽与profile及玻璃producer域分别借用"
    )]
    pub(in crate::canvas_wgpu::scene) fn bind_main_material<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        materials: &'a MaterialGpuCache,
        uploads: &mut FrameUploads<'_>,
        key: &MaterialBindingKey,
        recipe: Option<u32>,
        slot: u32,
        profile: RenderCanvasProfile,
        glass: bool,
        author: (u8, AuthorRasterRole),
    ) {
        self.bind_wind_scene(pass, uploads, recipe, slot, false);
        let k = self.main_layer_key(key, profile, glass);
        if let Some(program) = key.program_digest() {
            self.pipelines.author_programs.retain_for(
                super::super::material_programs::AuthorVariantKey {
                    family: k,
                    program,
                    controlled: key.control_key().is_some(),
                    raster: author.0,
                    role: author.1,
                },
                uploads,
            );
        }
        let mode = ((k & 127) >> 3) as u8;
        self.retain_main_layer_lighting(slot, mode, uploads);
        let (lighting, offsets) = self.main_layer_lighting_for_view(slot, mode);
        pass.set_bind_group(2, lighting, offsets);
        let glass = glass || key.program_texture_mask() & (3 << 10) != 0;
        let material = if key.control_key().is_some() {
            materials.control_bind_group_with_resources(key, uploads)
        } else if key.lightmap().is_some() {
            materials.lightmap_bind_group_with_resources(key, uploads, glass)
        } else if key.surface_layers() {
            materials.surface_layer_bind_group_with_resources(key, uploads, glass)
        } else if glass {
            materials.glass_bind_group_with_resources(key, uploads)
        } else {
            materials.main_bind_group_with_resources(key, uploads)
        };
        pass.set_bind_group(1, material, &[]);
    }
}
