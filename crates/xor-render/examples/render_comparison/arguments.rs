//! 同源场景/实际像素/有界秒数；输出不覆盖旧证据。
use std::path::PathBuf;
pub(crate) const CASES: [&str; 7] = [
    "lighting-directional",
    "lighting-mixed",
    "instances-64",
    "instances-1024",
    "material-matrix",
    "material-normal",
    "lighting-spot-shadow",
];
pub(crate) struct Arguments {
    pub mode: String,
    pub case: String,
    pub output: PathBuf,
    pub payload: Option<PathBuf>,
    pub width: u32,
    pub height: u32,
    pub seconds: f64,
    pub warmup_seconds: f64,
    pub present: String,
}
pub(crate) fn parse(input: impl Iterator<Item = String>) -> Result<Arguments, String> {
    let mut input = input;
    let mut args = Arguments {
        mode: input.next().ok_or("缺export/window模式")?,
        case: input.next().ok_or("缺场景")?,
        output: input.next().ok_or("缺新输出目录")?.into(),
        payload: None,
        width: 1280,
        height: 720,
        seconds: 12.,
        warmup_seconds: 5.,
        present: "immediate".into(),
    };
    while let Some(key) = input.next() {
        let value = input.next().ok_or_else(|| format!("{key}缺值"))?;
        match key.as_str() {
            "--width" => args.width = value.parse().map_err(|_| "width非整数")?,
            "--height" => args.height = value.parse().map_err(|_| "height非整数")?,
            "--seconds" => args.seconds = value.parse().map_err(|_| "seconds非数值")?,
            "--warmup" => args.warmup_seconds = value.parse().map_err(|_| "warmup非数值")?,
            "--payload" => args.payload = Some(value.into()),
            "--present" => args.present = value,
            _ => return Err(format!("未知参数{key}")),
        }
    }
    if !matches!(args.mode.as_str(), "export" | "window")
        || !CASES.contains(&args.case.as_str())
        || !(64..=3840).contains(&args.width)
        || !(64..=2160).contains(&args.height)
        || !args.seconds.is_finite()
        || !(1.0..=60.).contains(&args.seconds)
        || !args.warmup_seconds.is_finite()
        || !(1.0..=60.).contains(&args.warmup_seconds)
        || !matches!(args.present.as_str(), "immediate" | "fifo")
    {
        return Err("非法场景/模式/尺寸/预算/呈现参数".into());
    }
    if args.output.exists() {
        return Err("输出必须不存在，保留原证据".into());
    }
    Ok(args)
}
