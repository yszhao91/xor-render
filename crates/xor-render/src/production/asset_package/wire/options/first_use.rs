//! 可选首用配置的窄尾，全部原值在唯一Runtime严格构造器检查。
use super::super::super::{
    RenderAssetPackageError as Error,
    io::{Reader, Writer},
};
use crate::production::{
    DebugViewMode as D, ProductionRendererConfig, RuntimeRenderOptions,
    SpatialMaintenanceMode as M, SpatialMaintenanceSettings,
};

pub(in crate::production::asset_package) fn read(
    r: &mut Reader<'_>,
    c: &mut ProductionRendererConfig,
) -> Result<(), Error> {
    c.debug_view = match r.u8()? {
        0 => D::Lit,
        1 => D::Depth,
        2 => D::WorldNormal,
        3 => D::Albedo,
        4 => D::Metallic,
        5 => D::Roughness,
        6 => D::IndirectAo,
        _ => return Err(Error::invalid("配置", "debug_view", "未知调试视图")),
    };

    c.spatial_maintenance = match r.u8()? {
        0 => M::RefitOnly,
        1 => M::Incremental,
        _ => {
            return Err(Error::invalid(
                "配置",
                "spatial_maintenance",
                "未知空间维护策略",
            ));
        }
    };
    c.spatial_maintenance_settings = SpatialMaintenanceSettings {
        work_items_per_frame: r.u32()?,
        changed_sources_before_rebuild: r.u32()?,
        root_area_growth: r.f32()?,
        cpu_coarse_culling: r.boolean()?,
    };

    c.hlod_mode = match r.u8()? {
        0 => crate::production::HlodMode::Disabled,
        1 => crate::production::HlodMode::AuthoredStatic,
        _ => return Err(Error::invalid("配置", "hlod_mode", "未知静态组合代理模式")),
    };

    Ok(())
}
pub(in crate::production::asset_package) fn write(
    w: &mut Writer,
    options: &RuntimeRenderOptions,
) -> Result<(), Error> {
    let c = options.renderer_config();

    w.u8(match c.debug_view {
        D::Lit => 0,
        D::Depth => 1,
        D::WorldNormal => 2,
        D::Albedo => 3,
        D::Metallic => 4,
        D::Roughness => 5,
        D::IndirectAo => 6,
    })?;

    let s = c.spatial_maintenance_settings;

    w.u8(match c.spatial_maintenance {
        M::RefitOnly => 0,
        M::Incremental => 1,
    })?;
    w.u32(s.work_items_per_frame)?;
    w.u32(s.changed_sources_before_rebuild)?;
    w.f32(s.root_area_growth)?;
    w.boolean(s.cpu_coarse_culling)?;

    w.u8(match c.hlod_mode {
        crate::production::HlodMode::Disabled => 0,
        crate::production::HlodMode::AuthoredStatic => 1,
    })?;

    Ok(())
}
