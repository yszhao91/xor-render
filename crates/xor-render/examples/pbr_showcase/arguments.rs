//! 只接受真实资产和有界出图设置；错误输入不会静默修正。
use std::path::PathBuf;

pub(super) struct Arguments {
    pub model: PathBuf,
    pub environment: PathBuf,
    pub output: PathBuf,
    pub width: u32,
    pub height: u32,
    pub backend: String,
    pub yaws: Vec<f32>,
    pub distance: f32,
    pub exposure_ev: f32,
    pub environment_rotation_degrees: f32,
    pub msaa: bool,
    /// 显式使用原动态模型导入配方，保留皮肤与形变作者数据。
    pub dynamic: bool,
    /// 显式开启实际HDR时序积累；默认保持旧单帧出图。
    pub taa: bool,
    /// 显式启用原生产几何高光抗锯齿，保留材质normal.scale语义。
    pub specular_aa: bool,
    /// 原导入链显式Cook法线统计，并在原主图联合几何过滤。
    pub normal_statistics: bool,
    /// 用原normal资源的有界实际子足迹估计，不生成统计侧载。
    pub normal_footprint: bool,
    pub world_origin: Option<[f64; 3]>,
    pub world_maximum_local_error: f64,
}

pub(super) fn parse(values: impl Iterator<Item = String>) -> Result<Arguments, String> {
    let mut result = Arguments {
        model: PathBuf::new(),
        environment: PathBuf::new(),
        output: PathBuf::from(".tmp/pbr-showcase/output"),
        width: 1920,
        height: 1080,
        backend: "vulkan".into(),
        yaws: vec![-30.0, 0.0, 130.0],
        distance: 3.8,
        exposure_ev: 0.0,
        environment_rotation_degrees: 0.0,
        msaa: true,
        dynamic: false,
        taa: false,
        specular_aa: false,
        normal_statistics: false,
        normal_footprint: false,
        world_origin: None,
        world_maximum_local_error: xor_render::canvas_world::CanvasWorldFrame::default()
            .maximum_local_error(),
    };
    let mut explicit_world_error = false;
    let mut values = values.peekable();
    while let Some(name) = values.next() {
        if name == "--dynamic" {
            result.dynamic = true;
            continue;
        }
        if name == "--normal-footprint" {
            result.normal_footprint = true;
            continue;
        }
        if name == "--normal-statistics" {
            result.normal_statistics = true;
            continue;
        }
        if name == "--specular-aa" {
            result.specular_aa = true;
            continue;
        }
        if name == "--taa" {
            result.taa = true;
            continue;
        }
        if name == "--no-msaa" {
            result.msaa = false;
            continue;
        }
        let value = values.next().ok_or_else(|| format!("{name}缺少值"))?;
        match name.as_str() {
            "--model" => result.model = value.into(),
            "--environment" => result.environment = value.into(),
            "--output" => result.output = value.into(),
            "--width" => result.width = value.parse().map_err(|_| "宽度必须为整数")?,
            "--height" => result.height = value.parse().map_err(|_| "高度必须为整数")?,
            "--backend" => result.backend = value,
            "--yaws" => {
                result.yaws = value.split(',').map(number).collect::<Result<_, _>>()?;
            }
            "--distance" => result.distance = number(&value)?,
            "--exposure" => result.exposure_ev = number(&value)?,
            "--environment-rotation" => result.environment_rotation_degrees = number(&value)?,
            "--world-origin" => result.world_origin = Some(world_origin(&value)?),
            "--world-error" => {
                result.world_maximum_local_error = number64(&value)?;
                explicit_world_error = true;
            }
            _ => return Err(format!("未知参数：{name}")),
        }
    }
    if result.normal_statistics && result.normal_footprint {
        return Err("--normal-statistics与--normal-footprint是两个不同模式，不能同时设置".into());
    }
    if result.model.as_os_str().is_empty() || result.environment.as_os_str().is_empty() {
        return Err("必须提供--model <gltf/glb>和--environment <hdr>".into());
    }
    if !(64..=4096).contains(&result.width) || !(64..=4096).contains(&result.height) {
        return Err("输出各边须在64..=4096像素范围内".into());
    }
    if !matches!(result.backend.as_str(), "vulkan" | "dx12") {
        return Err("backend仅接受vulkan或dx12".into());
    }
    if !(1..=8).contains(&result.yaws.len()) || !(2.0..=12.0).contains(&result.distance) {
        return Err("相机数量须为1..=8，观察距离须为2..=12".into());
    }
    if !(-12.0..=12.0).contains(&result.exposure_ev) {
        return Err("曝光须在-12..=12 EV范围内".into());
    }
    if explicit_world_error && result.world_origin.is_none() {
        return Err("--world-error要求显式提供--world-origin".into());
    }
    if let Some(origin) = result.world_origin {
        xor_render::canvas_world::CanvasWorldFrame::new(origin, result.world_maximum_local_error)
            .map_err(|error| error.to_string())?;
    }
    Ok(result)
}

fn world_origin(value: &str) -> Result<[f64; 3], String> {
    let axes = value
        .split(',')
        .map(number64)
        .collect::<Result<Vec<_>, _>>()?;
    axes.try_into()
        .map_err(|_| "world-origin必须为三个逗号分隔的有限f64数值".into())
}

fn number64(value: &str) -> Result<f64, String> {
    let parsed = value
        .parse::<f64>()
        .map_err(|_| format!("无效f64数值：{value}"))?;
    if parsed.is_finite() {
        Ok(parsed)
    } else {
        Err(format!("必须提供有限f64数值：{value}"))
    }
}

#[cfg(test)]
#[path = "arguments/tests.rs"]
mod tests;

fn number(value: &str) -> Result<f32, String> {
    let number = value
        .parse::<f32>()
        .map_err(|_| format!("无效数值：{value}"))?;
    if number.is_finite() {
        Ok(number)
    } else {
        Err(format!("必须提供有限数值：{value}"))
    }
}
