//! 实测按生效的管线与 GPU 资源核对，不能只依赖环境变量。
use super::Program;

impl Program {
    pub(in crate::canvas_wgpu::scene) fn log(
        &self,
        scene: &super::super::SceneRenderer,
        active: bool,
        profile: crate::canvas::RenderCanvasProfile,
        prefilled: bool,
        style: crate::canvas_scene::CanvasDisplayStyle,
    ) {
        let pages = scene
            .mesh
            .geometry_pages
            .iter()
            .filter(|p| p.depth_offset != 0)
            .count();
        let bytes = scene
            .mesh
            .geometry_pages
            .iter()
            .map(|p| size_of_val(p.positions.as_slice()) as u64)
            .sum::<u64>();
        eprintln!(
            "[OpaqueLight] active={} deferred={} covered={} final_receiver={} wind_ids={} filter_wind={} reuse_groups={} profile={profile:?} prefilled={prefilled} style={style:?} glass={} local={} probes={} depth_stream={} position_depth={} packed={} depth_pages={pages} packed_bytes={bytes} layer_windows={} late_material={} paired_indirect={} compact_wind={} reuse_exposure={} replay={} spans={} once={} wet_receiver={}",
            active,
            self.deferred,
            self.covered,
            self.final_receiver,
            self.wind_ids,
            self.filter_wind,
            self.reuse_groups,
            scene.glass.active,
            scene.local_shadow_lighting_snapshot().is_some(),
            scene.environment.reflection_probes_enabled(),
            self.depth_stream,
            self.position_depth,
            self.packed,
            self.layer_windows,
            self.late_material,
            self.paired_indirect,
            self.compact_wind,
            self.reuse_exposure,self.replay.is_some(),self.replay.as_ref().is_some_and(|k|k.emit.is_some()),self.once,self.wet_receiver,
        );
    }
}
