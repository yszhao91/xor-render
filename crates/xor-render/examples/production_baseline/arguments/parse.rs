//! 保持旧参数语义；显式轴、视口数和灯序只改变受控输入。
use super::{Arguments, ChangeCase, EnvironmentChoice, LightLayout, LightOrder};

pub(super) fn run(args: impl Iterator<Item = String>) -> Result<Arguments, String> {
    let mut parsed = Arguments::default();
    let mut args = args.peekable();
    while let Some(option) = args.next() {
        if option == "--light-depth" {
            parsed.light_depth = true;
            continue;
        }
        if option == "--light-directory" {
            parsed.light_directory = true;
            continue;
        }
        if option == "--scatter-uploads" {
            parsed.scatter_uploads = true;
            continue;
        }
        if option == "--spread-updates" {
            parsed.spread_updates = true;
            continue;
        }
        if option == "--spatial-visibility" {
            parsed.spatial_visibility = true;
            continue;
        }
        if option == "--direct-visibility" {
            parsed.direct_visibility = true;
            continue;
        }
        if option == "--dry-run" {
            parsed.dry_run = true;
            continue;
        }
        if option == "--force-rebuild" {
            parsed.force_rebuild = true;
            continue;
        }
        if option == "--delta" {
            parsed.delta = true;
            continue;
        }
        if option == "--instance-attributes" {
            parsed.instance_attributes = true;
            continue;
        }
        let value = args.next().ok_or_else(|| format!("{option} 缺少参数"))?;
        match option.as_str() {
            "--environment" => {
                parsed.environment = match value.as_str() {
                    "preview" => EnvironmentChoice::Preview,
                    "disabled" => EnvironmentChoice::Disabled,
                    "hdr" => EnvironmentChoice::Hdr,
                    _ => return Err("环境必须是preview、disabled或hdr".into()),
                }
            }
            "--environment-source" => parsed.environment_source = Some(value.into()),
            "--local-lights" => parsed.local_lights = value.parse().map_err(|_| "局部灯数无效")?,
            "--light-layout" => {
                parsed.light_layout = match value.as_str() {
                    "layered" => LightLayout::Layered,
                    "full" => LightLayout::Full,
                    _ => return Err("灯布局必须是layered或full".into()),
                }
            }
            "--light-order" => {
                parsed.light_order = match value.as_str() {
                    "interleaved" => LightOrder::Interleaved,
                    "grouped" => LightOrder::Grouped,
                    _ => return Err("灯顺序必须是interleaved或grouped".into()),
                }
            }
            "--display-style"
                if ["shaded", "shaded-edges", "wireframe"].contains(&value.as_str()) =>
            {
                parsed.display_style = value
            }
            "--instances" => parsed.instances = value.parse().map_err(|_| "实例数无效")?,
            "--visible-percent" => {
                parsed.visible_percent = Some(value.parse().map_err(|_| "可见比例无效")?)
            }
            "--update-percent" => {
                parsed.update_percent = value.parse().map_err(|_| "更新比例无效")?
            }
            "--material-variants" => {
                parsed.material_variants = value.parse().map_err(|_| "材质数值变体数无效")?
            }
            "--frames" => parsed.frames = value.parse().map_err(|_| "帧数无效")?,
            "--deferred-frames" => {
                parsed.deferred_frames = value.parse().map_err(|_| "延迟帧数无效")?
            }
            "--warmup" => parsed.warmup = value.parse().map_err(|_| "预热帧数无效")?,
            "--size" => parsed.size = value.parse().map_err(|_| "尺寸无效")?,
            "--width" => parsed.width = Some(value.parse().map_err(|_| "宽度无效")?),
            "--height" => parsed.height = Some(value.parse().map_err(|_| "高度无效")?),
            "--views" => parsed.views = value.parse().map_err(|_| "视口数无效")?,
            "--backend" if ["primary", "dx12", "vulkan"].contains(&value.as_str()) => {
                parsed.backend = value
            }
            "--case" => {
                parsed.case = match value.as_str() {
                    "stable" => ChangeCase::Stable,
                    "camera" => ChangeCase::Camera,
                    "selection" => ChangeCase::Selection,
                    "transform" => ChangeCase::Transform,
                    "material" => ChangeCase::Material,
                    "geometry" => ChangeCase::Geometry,
                    "asset" => ChangeCase::Asset,
                    _ => return Err("变化类型无效".into()),
                }
            }
            _ => return Err(format!("未知或无效选项 {option} {value}")),
        }
    }
    super::validation::validate(&parsed)?;
    Ok(parsed)
}
