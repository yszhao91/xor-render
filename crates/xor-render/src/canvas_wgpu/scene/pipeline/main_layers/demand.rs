//! 同次未来mesh冷缓存有限族；稳态仅按最多16个view和16个族做固定界合并。
use crate::{
    canvas::RenderCanvasProfile,
    canvas_wgpu::{scene::mesh::SceneMesh, views::FrameViewsPlan},
    production::RenderAlphaMode,
};
#[derive(Clone, Copy, Debug)]
pub(in crate::canvas_wgpu) struct MainLayerDemand {
    pub(in crate::canvas_wgpu::scene) families: [bool; 512],
    pub(in crate::canvas_wgpu::scene) blend: [bool; 512],
    pub(super) sheen: bool,
    direct_surface_mask: u8,
    visible_surface_mask: u8,
    /// 仅归并可进入独立直射 PSO 的批次，避免蒙版、透明和非默认光学污染槽位。
    pub(super) sun_mask: u8,
    pub(super) neutral_rgb: bool,
    pub(super) depth_runs: bool,
    pub(super) indirect_only: bool,
    contour_slots: u32,
    /// 基础无贴图消费者；不与Alpha、IOR或参数行值等同。
    pub(super) untextured: bool,
    /// 无贴图需求中存在默认光学批次；完整逐样本不使用此进一步裁剪。
    pub(super) untextured_default: bool,
}
impl Default for MainLayerDemand {
    fn default() -> Self {
        Self {
            families: [false; 512],
            blend: [false; 512],
            sheen: false,
            direct_surface_mask: 0,
            visible_surface_mask: 0,
            sun_mask: 0,
            neutral_rgb: false,
            depth_runs: false,
            indirect_only: false,
            contour_slots: 0,
            untextured: false,
            untextured_default: false,
        }
    }
}
impl MainLayerDemand {
    /// 同次来源已声明的基础材质轮廓槽；每个mask四种手性，最多28位。
    pub(in crate::canvas_wgpu::scene) fn contour_slots(&self) -> u32 {
        self.contour_slots
    }

    /// 必需 Direct 与可选特化分开计费。仅在所有消费者都已具备同手性间接绘制时延迟。
    pub(in crate::canvas_wgpu::scene) fn required_direct_mask(&self, visible: bool) -> u8 {
        if self.indirect_only
            && visible
            && !(cfg!(debug_assertions) && std::env::var_os("XOR_RENDER_PRELOAD_DIRECT").is_some())
        {
            self.direct_surface_mask & !self.visible_surface_mask
        } else {
            self.direct_surface_mask
        }
    }

    /// 原未来目录的保守需求，不代表实际已创建槽或另一个预算。
    pub(in crate::canvas_wgpu::scene) fn direct_surface_mask(&self) -> u8 {
        self.direct_surface_mask
    }

    /// 复用同一冷目录的光栅槽，仅合并本帧非 CAD 消费者。
    pub(in crate::canvas_wgpu::scene) fn visible_surface_mask(&self) -> u8 {
        self.visible_surface_mask
    }

    /// 只有未来目录已确认，并且所有视口都走间接路径，才延后直接变体。
    pub(in crate::canvas_wgpu::scene) fn with_visibility_directory(
        mut self,
        views: &FrameViewsPlan,
        depth_bytes: Option<u64>,
    ) -> Self {
        self.indirect_only = depth_bytes.is_some()
            && !views.views().is_empty()
            && views
                .views()
                .iter()
                .all(|v| v.profile != RenderCanvasProfile::Cad);
        self.with_depth_runs(depth_bytes.is_some_and(|n| n != 0))
    }

    /// 只有与本帧配对的普通可见性目录需要分簇时，才追加同布局的可选深度程序。
    /// 贴图仍由原主图采样，不能把贴图批次路由到无贴图颜色程序。
    pub(in crate::canvas_wgpu::scene) fn with_depth_runs(mut self, has_runs: bool) -> Self {
        if has_runs && self.families[0] && self.visible_surface_mask != 0 {
            self.depth_runs = true;
            self.untextured = true;
            self.untextured_default = true;
        }
        self
    }

    /// 只由本帧纯LocalShadow实际目录门启用；没有实际owner仍选旧照明族。
    pub(in crate::canvas_wgpu) fn with_local_shadows(self, active: bool) -> Self {
        if !active {
            return self;
        }
        let mut result = self;
        result.untextured = false; // 实际局部阴影由原32位照明族消费，不能预热未使用的0族。
        result.untextured_default = false;
        result.sun_mask = 0;
        result.contour_slots = 0; // LocalShadow材质族暂保原LineList，不误用基础PSO。
        for i in (0..32)
            .chain(64..96)
            .chain(128..160)
            .chain(192..224)
            .chain(256..288)
            .chain(320..352)
            .chain(384..416)
            .chain(448..480)
        {
            result.families[i + 32] = self.families[i];
            result.blend[i + 32] = self.blend[i];
            result.families[i] = false;
            result.blend[i] = false;
        }
        result
    }

    /// 来源存在性变化走原Full结构门，纯强度/颜色Delta保持此冷缓存有效。
    pub(in crate::canvas_wgpu::scene) fn cold(
        mesh: &SceneMesh,
        profile: RenderCanvasProfile,
    ) -> Self {
        let mut value = Self::default();
        for (index, b) in mesh
            .batches
            .iter()
            .enumerate()
            .filter(|(_, b)| b.draw_domain.visible_in(profile) && !b.indices.is_empty())
        {
            let hand = direct_surface_slots::from_batch(Some(mesh), index);
            value.direct_surface_mask |= hand;
            // 编辑视口共享 Scene3D 冷缓存；具体 CAD 风格在视图需求合并时才可知。
            if profile != RenderCanvasProfile::Game
                && super::super::contours::eligible_material(&b.material_key)
                && b.material.surface.alpha_mode != RenderAlphaMode::Blend
            {
                if let Some(mask) = b.primitive.contour_mask() {
                    value.contour_slots |= u32::from(hand) << (4 * (mask - 1));
                }
            }
            let k = super::key(&b.material_key, false);
            let untextured = k == 0
                && b.material_key.untextured_builtin()
                && b.material.surface.alpha_mode != RenderAlphaMode::Blend
                && !b.primitive.is_authored_line();
            if k == 0 && super::sunlight::eligible_batch(b) {
                value.sun_mask |= hand;
            }
            value.untextured |= untextured;
            value.untextured_default |= untextured && b.default_optics();
            value.families[k] = true;
            value.blend[k] |= b.material.surface.alpha_mode == RenderAlphaMode::Blend;
            // 原Opaque/Coverage遍历同混合参数批，用无玻璃族逐row discard；GlassForward另消费带背景族。
            if k & 4 != 0 {
                value.families[k & !4] = true;
                value.blend[k & !4] |= b.material.surface.alpha_mode == RenderAlphaMode::Blend;
            }
            value.sheen |= b.material_key.has_sheen();
        }
        value
    }
    pub(in crate::canvas_wgpu::scene) fn from_mesh_with_reflection_probes(
        mesh: &SceneMesh,
        views: &FrameViewsPlan,
        screen_ao: bool,
        probes: bool,
        style: crate::canvas_scene::CanvasDisplayStyle,
    ) -> Self {
        let mut value = Self::default();
        value.neutral_rgb = mesh.neutral_rgb();
        for view in views.views() {
            let source =
                &mesh.main_layer_demands[usize::from(view.profile == RenderCanvasProfile::Game)];
            let offset = if screen_ao && view.profile != RenderCanvasProfile::Cad {
                16
            } else {
                0
            };
            for i in (0..16).chain(128..144).chain(256..272).chain(384..400) {
                let k = i
                    + offset
                    + if probes && view.profile != RenderCanvasProfile::Cad {
                        64
                    } else {
                        0
                    };
                value.families[k] |= source.families[i];
                value.blend[k] |= source.blend[i];
            }
            value.sheen |= source.sheen;
            value.untextured |= offset == 0 && !probes && source.untextured;
            value.untextured_default |= offset == 0 && !probes && source.untextured_default;
            value.direct_surface_mask |= source.direct_surface_mask;
            if view.profile != RenderCanvasProfile::Cad {
                value.visible_surface_mask |= source.direct_surface_mask;
                if offset == 0 && !probes {
                    value.sun_mask |= source.sun_mask;
                }
            }
            if view.profile == RenderCanvasProfile::Cad
                && style == crate::canvas_scene::CanvasDisplayStyle::ShadedEdges
            {
                value.contour_slots |= source.contour_slots;
            }
        }
        value
    }
}

#[cfg(test)]
#[test]
fn e82_main_local_shadow_demand_preserves_off_and_routes_original_base_family() {
    let mut d = MainLayerDemand::default();
    // 未扩层的原基础族也必须真进入Local Main；无actual选中则完全保持原目录。
    d.families[0] = true;
    d.families[31] = true;
    d.blend[31] = true;
    let off = d.with_local_shadows(false);
    assert!(off.families[0] && off.families[31] && !off.families[32]);
    let on = d.with_local_shadows(true);
    assert!(on.families[32] && on.families[63] && on.blend[63]);
    assert!(!on.families[0] && !on.families[31]);
}
mod direct_surface_slots;
pub(in crate::canvas_wgpu::scene) use direct_surface_slots::from_batch as raster_mask;

#[cfg(test)]
mod production_direct_tests;
