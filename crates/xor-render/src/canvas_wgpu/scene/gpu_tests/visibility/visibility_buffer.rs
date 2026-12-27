//! 静态不透明网格的完整可见性缓冲对照。仅在外部明确指定输入和真实 GPU 时运行。
mod passes;
mod resources;
mod spans;
use passes::Pass;
use resources::Resources;
use wgpu::*;

const SOURCE: &str = concat!(
    include_str!("visibility_buffer/compare.wgsl"),
    "\n",
    include_str!("visibility_buffer/reconstruct.wgsl"),
    include_str!("visibility_buffer/pixels.wgsl")
);
const COUNT: u32 = 10;
const PATHS: [(&str, &[u32]); 5] = [
    ("four", &[0, 1, 2]),
    ("direct", &[0, 3]),
    ("visibility", &[4, 5]),
    ("pixels", &[6, 7]),
    ("once", &[8]),
];
const STAGES: [&str; 9] = [
    "depth",
    "write_four",
    "read_four",
    "direct",
    "identity",
    "reconstruct",
    "write_inputs",
    "shade_pixels",
    "inline_once",
];

#[test]
fn visibility_contract() {
    let module = naga::front::wgsl::parse_str(SOURCE)
        .unwrap_or_else(|e| panic!("{}", e.emit_to_string(SOURCE)));
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::all(),
    )
    .validate(&module)
    .unwrap();
    assert_eq!(module.entry_points.len(), 10);
}

fn device() -> (Device, Queue) {
    let instance = Instance::new(InstanceDescriptor {
        backends: Backends::VULKAN,
        ..InstanceDescriptor::new_without_display_handle()
    });
    let adapter = pollster::block_on(instance.request_adapter(&RequestAdapterOptions {
        power_preference: PowerPreference::HighPerformance,
        ..Default::default()
    }))
    .unwrap();
    let info = adapter.get_info();
    assert_eq!(info.device_type, DeviceType::DiscreteGpu);
    eprintln!("[VisibilityAdapter] {info:?}");
    let required_features = Features::PRIMITIVE_INDEX
        | Features::PIPELINE_STATISTICS_QUERY
        | Features::TIMESTAMP_QUERY
        | Features::TIMESTAMP_QUERY_INSIDE_ENCODERS
        | Features::FLOAT32_FILTERABLE;
    pollster::block_on(adapter.request_device(&DeviceDescriptor {
        required_features,
        required_limits: Limits {
            max_color_attachment_bytes_per_sample: 64,
            ..Default::default()
        },
        ..Default::default()
    }))
    .unwrap()
}

struct Trial {
    device: Device,
    queue: Queue,
    mesh: Resources,
    passes: [Pass; 9],
    clocks: QuerySet,
    counters: QuerySet,
    result: Buffer,
}

impl Trial {
    fn new() -> Self {
        use PipelineStatisticsTypes as Stat;
        let (device, queue) = device();
        let mesh = Resources::new(&device, &queue);
        let module = device.create_shader_module(ShaderModuleDescriptor {
            label: None,
            source: ShaderSource::Wgsl(SOURCE.into()),
        });
        let passes = STAGES.map(|n| Pass::new(&device, &mesh, &module, n));
        let query = |ty| {
            device.create_query_set(&QuerySetDescriptor {
                label: None,
                ty,
                count: COUNT + 1,
            })
        };
        let clocks = query(QueryType::Timestamp);
        let counters = query(QueryType::PipelineStatistics(
            Stat::VERTEX_SHADER_INVOCATIONS
                | Stat::CLIPPER_INVOCATIONS
                | Stat::CLIPPER_PRIMITIVES_OUT
                | Stat::FRAGMENT_SHADER_INVOCATIONS,
        ));
        let result = device.create_buffer(&BufferDescriptor {
            label: None,
            size: u64::from(COUNT) * 32,
            usage: BufferUsages::COPY_SRC | BufferUsages::QUERY_RESOLVE,
            mapped_at_creation: false,
        });
        Self {
            device,
            queue,
            mesh,
            passes,
            clocks,
            counters,
            result,
        }
    }

    // 每轮轮转首项，独立硬件计数帧不参与计时。所有时间戳都在队列内写入。
    fn run(&self, instances: u32, round: usize, stats: bool) {
        let mut e = self.device.create_command_encoder(&Default::default());
        let mut order = Vec::new();
        for i in 0..PATHS.len() {
            let (name, passes) = PATHS[(i + round) % PATHS.len()];
            for &key in passes {
                let j = order.len() as u32;
                if !stats {
                    e.write_timestamp(&self.clocks, j);
                }
                self.passes[key as usize].encode(
                    &mut e,
                    &self.mesh,
                    stats.then_some(&self.counters),
                    j,
                    instances,
                );
                order.push((name, STAGES[key as usize]));
            }
        }
        assert_eq!(order.len() as u32, COUNT);
        if stats {
            e.resolve_query_set(&self.counters, 0..COUNT, &self.result, 0);
        } else {
            e.write_timestamp(&self.clocks, COUNT);
            e.resolve_query_set(&self.clocks, 0..COUNT + 1, &self.result, 0);
        }
        self.queue.submit([e.finish()]);
        let words = super::read_buffer(
            &self.device,
            &self.queue,
            &self.result,
            0,
            if stats {
                COUNT as u64 * 32
            } else {
                (COUNT as u64 + 1) * 8
            },
        );
        let values = words
            .as_chunks::<2>()
            .0
            .iter()
            .map(|w| w[0] as u64 | ((w[1] as u64) << 32))
            .collect::<Vec<_>>();
        for (i, (name, pass)) in order.into_iter().enumerate() {
            if stats {
                eprintln!(
                    "[VisibilityStats] {instances} {name} {pass} {:?}",
                    &values[i * 4..i * 4 + 4]
                );
            } else if round >= 5 {
                let ns = (values[i + 1] - values[i]) as f64
                    * f64::from(self.queue.get_timestamp_period());
                eprintln!("[VisibilityTime] {instances} {round} {name} {pass} {ns}");
            }
        }
    }

    fn frame(&self, instances: u32, path: usize) -> Vec<u32> {
        let mut e = self.device.create_command_encoder(&Default::default());
        for &key in PATHS[path].1 {
            self.passes[key as usize].encode(&mut e, &self.mesh, None, 0, instances);
        }
        self.queue.submit([e.finish()]);
        self.mesh.read(&self.device, &self.queue)
    }
}

fn compare(a: &[u32], b: &[u32], instances: u32, label: &str) {
    let (mut covered, mut mask, mut changed, mut maximum, mut sum) = (0u64, 0, 0, 0, 0u64);
    assert_eq!(a.len(), b.len());
    for (&x, &y) in a.iter().zip(b) {
        mask += u32::from((x >> 24) != (y >> 24));
        if x >> 24 == 0 {
            continue;
        }
        covered += 1;
        changed += u32::from(x != y);
        for (left, right) in x.to_le_bytes().into_iter().zip(y.to_le_bytes()).take(3) {
            let error = left.abs_diff(right);
            maximum = maximum.max(error);
            sum += u64::from(error);
        }
    }
    eprintln!("[VisibilityPixels] {instances} {label} {covered} {mask} {changed} {maximum} {sum}");
    assert!(covered > 0);
    assert_eq!(mask, 0);
}

#[test]
#[ignore = "外部静态三角网格和独立 Vulkan 计数器"]
fn visibility_device_comparison() {
    let trial = Trial::new();
    for instances in [8, 96] {
        let reference = trial.frame(instances, 0);
        for (i, (label, _)) in PATHS.iter().enumerate().skip(1) {
            compare(&reference, &trial.frame(instances, i), instances, label);
        }
        trial.run(instances, 0, true);
        if std::env::var("XOR_VISIBILITY_TIMING").as_deref() == Ok("1") {
            for round in 0..55 {
                trial.run(instances, round, false);
            }
        }
    }
}
