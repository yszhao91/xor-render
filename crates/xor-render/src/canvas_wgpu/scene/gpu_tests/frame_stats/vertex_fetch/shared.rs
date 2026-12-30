//! 在同一 Naga 模块上生成浏览器 GLSL 和独立驱动统计用 SPIR-V。只在测试时导出。
use super::*;
mod throughput;
use std::path::Path;
use wgpu::naga::{
    self,
    back::{glsl, spv},
    ShaderStage,
};

const STEPS: &[(&str, &str)] = &[
    ("flat", "vec3f(1)"),
    ("normal", "n"),
    ("view", "v"),
    ("halfway", "h+n"),
    (
        "fresnel",
        "fresnel_schlick(dot(h,v),mix(vec3f(0.04),base,m))+n",
    ),
    ("distribution", "vec3f(distribution_ggx(n,h,r))"),
    ("smith", "vec3f(visibility_times_cosine(nv,nl,r))"),
    (
        "light",
        "evaluate_light(base,n,v,l,vec3f(3),m,r,SpecularSurface(vec3f(0.04),vec3f(1),false))",
    ),
];

fn source(expr: &str) -> String {
    let spec = include_str!("../../../shaders/specular_parameters.wgsl");
    [
        spec.lines().nth(1).unwrap(),
        &spec[spec.find("fn dielectric_specular_fresnel(").unwrap()..],
        include_str!("../../../shaders/stable_normal.wgsl"),
        include_str!("../../../shaders/brdf.wgsl"),
        include_str!("../../../shaders/hdr_units.wgsl"),
        &include_str!("shared.wgsl").replace(
            "// RESULT",
            &format!("return vec4f(encode_hdr({expr}),1.0);"),
        ),
    ]
    .join("\n")
}

fn export(source: &str, mut emit: impl FnMut(&str, &[u8])) {
    let module = naga::front::wgsl::parse_str(source).unwrap();
    let info = naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::empty(),
    )
    .validate(&module)
    .unwrap();
    emit("wgsl", source.as_bytes());
    for (name, stage) in [("vs", ShaderStage::Vertex), ("fs", ShaderStage::Fragment)] {
        let mut text = String::new();
        let opt = glsl::Options {
            version: glsl::Version::Embedded {
                version: 300,
                is_webgl: true,
            },
            ..Default::default()
        };
        let po = glsl::PipelineOptions {
            shader_stage: stage,
            entry_point: name.into(),
            multiview: None,
        };
        glsl::Writer::new(&mut text, &module, &info, &opt, &po, Default::default())
            .unwrap()
            .write()
            .unwrap();
        emit(&format!("{name}.glsl"), text.as_bytes());
        let po = spv::PipelineOptions {
            shader_stage: stage,
            entry_point: name.into(),
        };
        let code = spv::write_vec(&module, &info, &Default::default(), Some(&po)).unwrap();
        emit(&format!("{name}.spv"), bytemuck::cast_slice(&code));
    }
}

#[test]
fn paired_targets_validate() {
    for &(_, expr) in STEPS {
        export(&source(expr), |_, bytes| assert!(!bytes.is_empty()));
    }
}

fn geometry(d: &Device, base: &Path, name: &str) -> (Buffer, Buffer, u32) {
    let cases: serde_json::Value =
        serde_json::from_slice(&std::fs::read(base.join("cases.json")).unwrap()).unwrap();
    let case = &cases[name];
    let bytes = std::fs::read(base.join("Assets").join(format!("{name}.glb"))).unwrap();
    let n = case["vertices"].as_u64().unwrap() as usize;
    let off = case["offset"].as_u64().unwrap() as usize;
    let (attrs, indices) = bytes[off..].split_at(n * 32);
    assert_eq!(
        indices.len(),
        case["indices"].as_u64().unwrap() as usize * 4
    );
    let mut vertices = vec![0; n * 40];
    for (i, row) in vertices.chunks_exact_mut(40).enumerate() {
        row[..12].copy_from_slice(&attrs[i * 12..][..12]);
        row[12..24].copy_from_slice(&attrs[(i + n) * 12..][..12]);
        row[24..].copy_from_slice(bytemuck::bytes_of(&[0.15f32, 0.55, 0.0, 0.7]));
    }
    let buffer = |contents: &[u8], usage| {
        d.create_buffer_init(&util::BufferInitDescriptor {
            label: None,
            contents,
            usage,
        })
    };
    (
        buffer(&vertices, BufferUsages::VERTEX),
        buffer(indices, BufferUsages::INDEX),
        (indices.len() / 4) as u32,
    )
}

#[test]
#[ignore = "同源双后端对比，指定输入与独立输出目录"]
fn shared_light_cost() {
    let path = |key| std::path::PathBuf::from(std::env::var_os(key).unwrap());
    let base = path("XOR_RENDER_GRID_DIR");
    let out = path("XOR_RENDER_PROBE_OUT");
    std::fs::create_dir(&out).unwrap();
    let (d, q) = device(true);
    let mut results = Vec::new();
    let mut plans = Vec::new();
    for &(key, expr) in STEPS {
        let src = source(expr);
        export(&src, |ext, bytes| {
            std::fs::write(out.join(format!("{key}.{ext}")), bytes).unwrap()
        });
        let start = std::time::Instant::now();
        let pipeline = make_pipeline(&d, 40, false, &src);
        plans.push((key, pipeline, start.elapsed().as_micros()));
    }
    for name in ["full", "dense"] {
        let (v, indices, count) = geometry(&d, &base, name);
        let run = Run {
            d: &d,
            q: &q,
            indices,
            count,
            color: target(&d, TextureFormat::Rgba16Float),
            depth: target(&d, TextureFormat::Depth32Float),
        };
        for reverse in [false, true] {
            if reverse {
                plans.reverse();
            }
            for (key, p, us) in &plans {
                let (gpu, pixels) = run.measure(&v, p, 1, false);
                let mask = pixels.chunks_exact(2).filter(|px| px[1] >> 16 != 0).count();
                assert_eq!(mask, 1679616);
                // 固定一行的半浮点读回用于核对后端差异，避免落盘整张附件。
                let line = &pixels[540 * 3840..541 * 3840];
                results.push(
                    serde_json::json!({"mesh":name,"key":key,"gpu":gpu,"mask":mask,
                    "reverse":reverse,"row":line,"first_us":us}),
                );
            }
        }
    }
    std::fs::write(
        out.join("samples.json"),
        serde_json::to_vec(&results).unwrap(),
    )
    .unwrap();
}
