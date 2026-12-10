//! 有界采样参数；长度用m，尺寸用实际像素，时间用秒。
use std::path::PathBuf;

#[cfg(test)]
#[path = "arguments_tests.rs"]
mod tests;

pub(crate) struct Arguments {
    pub backend: String,
    pub power: String,
    pub output: PathBuf,
    pub width: u32,
    pub height: u32,
    pub warmup: usize,
    pub frames: usize,
    pub seconds: f64,
}

pub(crate) fn parse(input: impl Iterator<Item = String>) -> Result<Arguments, String> {
    let mut args = Arguments {
        backend: "dx12".into(),
        power: "low".into(),
        output: ".tmp/native-scene-benchmark".into(),
        width: 904,
        height: 509,
        warmup: 120,
        frames: 600,
        seconds: 8.0,
    };
    let mut input = input;
    while let Some(key) = input.next() {
        let value = input.next().ok_or_else(|| format!("{key}缺少值"))?;
        match key.as_str() {
            "--backend" => args.backend = value,
            "--power" => args.power = value,
            "--output" => args.output = value.into(),
            "--width" => args.width = value.parse().map_err(|_| "width不是整数")?,
            "--height" => args.height = value.parse().map_err(|_| "height不是整数")?,
            "--warmup" => args.warmup = value.parse().map_err(|_| "warmup不是整数")?,
            "--frames" => args.frames = value.parse().map_err(|_| "frames不是整数")?,
            "--seconds" => args.seconds = value.parse().map_err(|_| "seconds不是数值")?,
            _ => return Err(format!("未知参数：{key}")),
        }
    }
    if !matches!(args.backend.as_str(), "dx12" | "vulkan")
        || !matches!(args.power.as_str(), "low" | "high")
        || !(16..=4096).contains(&args.width)
        || !(16..=4096).contains(&args.height)
        || !(1..=1000).contains(&args.warmup)
        || !(60..=30000).contains(&args.frames)
        || !args.seconds.is_finite()
        || !(1.0..=60.0).contains(&args.seconds)
    {
        return Err("参数超域：dx12/vulkan、low/high、16..4096px、warmup1..1000、frames60..30000、seconds1..60".into());
    }
    if args.output.join("report.json").exists() {
        return Err("输出报告已存在，须使用新目录保留原件".into());
    }
    Ok(args)
}
