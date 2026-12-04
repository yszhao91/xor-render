use std::hint::black_box;

use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};
use xor_render::canvas_scene::{CanvasSceneObject, CanvasSceneShape, CanvasSceneSnapshot};
use xor_render::production::{
    RenderAssetSnapshot, RenderMeshAsset, RenderMeshVertex, RenderSubmesh,
};
use xor_render::{Camera, Material};

fn bench_camera_matrix_calculation(c: &mut Criterion) {
    let mut group = c.benchmark_group("相机矩阵计算");

    let camera = Camera::perspective([0.0, 5.0, 10.0], [0.0, 0.0, 0.0], 60.0, 16.0 / 9.0);

    group.bench_function("透视投影矩阵", |b| {
        b.iter(|| {
            black_box(camera.projection_matrix());
        });
    });

    group.bench_function("视图矩阵", |b| {
        b.iter(|| {
            black_box(camera.view_matrix());
        });
    });

    group.bench_function("视图投影矩阵", |b| {
        b.iter(|| {
            black_box(camera.view_projection_matrix());
        });
    });

    group.finish();
}

fn bench_material_creation(c: &mut Criterion) {
    let mut group = c.benchmark_group("材质创建");

    for count in [10, 100, 1000].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(count), count, |b, &count| {
            b.iter(|| {
                for _ in 0..count {
                    black_box(Material::new());
                }
            });
        });
    }

    group.finish();
}

fn bench_camera_position_update(c: &mut Criterion) {
    let mut camera = Camera::perspective([0.0, 5.0, 10.0], [0.0, 0.0, 0.0], 60.0, 16.0 / 9.0);

    c.bench_function("相机位置更新", |b| {
        let mut x = 0.0f32;
        b.iter(|| {
            x += 0.1;
            camera.set_position(black_box([x, 5.0, 10.0]));
            black_box(&camera);
        });
    });
}

fn bench_canvas_scene_snapshot(c: &mut Criterion) {
    const OBJECT_COUNT: usize = 1_000;
    let scene = CanvasSceneSnapshot {
        objects: (0..OBJECT_COUNT)
            .map(|index| {
                let mut object =
                    CanvasSceneObject::new(format!("part_{index}"), CanvasSceneShape::Cube);
                object.mesh_asset = Some(format!("mesh_{}", index % 16));
                object.position = [index as f32, 0.0, 0.0];
                object
            })
            .collect(),
        ..CanvasSceneSnapshot::default()
    };
    let unchanged = scene.clone();
    let mut selection_changed = scene.clone();
    selection_changed.objects[OBJECT_COUNT - 1].selected = true;
    let mut group = c.benchmark_group("Canvas 场景快照");

    group.bench_function("1000 对象无变化比较", |b| {
        b.iter(|| black_box(&scene) == black_box(&unchanged));
    });
    group.bench_function("1000 对象完整克隆", |b| {
        b.iter(|| black_box(scene.clone()));
    });
    group.bench_function("1000 对象末项选择变化比较", |b| {
        b.iter(|| black_box(&scene) == black_box(&selection_changed));
    });
    group.finish();
}

fn bench_million_triangle_asset(c: &mut Criterion) {
    const TRIANGLE_COUNT: usize = 1_000_000;
    const VERTEX_COUNT: usize = TRIANGLE_COUNT + 2;
    let vertex = RenderMeshVertex {
        position: [0.0, 0.0, 0.0],
        normal: [0.0, 0.0, 1.0],
        uv: [0.0, 0.0],
        tangent: [1.0, 0.0, 0.0, 1.0],
    };
    let vertices = vec![vertex; VERTEX_COUNT].into();
    let indices = (0..TRIANGLE_COUNT * 3)
        .map(|index| (index % VERTEX_COUNT) as u32)
        .collect::<Vec<_>>()
        .into();
    let mesh = RenderMeshAsset {
        animation: None,
        uv1: None,
        key: "million_triangles".to_string(),
        revision: 1,
        vertices,
        indices,
        submeshes: vec![RenderSubmesh {
            primitive: Default::default(),
            volume_transform: None,
            uv1_available: false,
            tangent_tex_coord: 0,
            edge_indices: None,
            index_start: 0,
            index_count: (TRIANGLE_COUNT * 3) as u32,
            material_slot: 0,
            default_material: None,
        }],
    };
    mesh.validate().expect("百万三角形基准网格必须有效");
    let assets = RenderAssetSnapshot {
        meshes: vec![mesh.clone()],
        ..RenderAssetSnapshot::default()
    };
    let mut group = c.benchmark_group("百万三角形 CPU");
    group.sample_size(20);

    group.bench_function("网格合同校验", |b| {
        b.iter(|| black_box(mesh.validate()).expect("基准期间网格合同必须保持有效"));
    });
    group.bench_function("共享资产快照克隆", |b| {
        b.iter(|| black_box(assets.clone()));
    });
    group.finish();
}

criterion_group!(
    benches,
    bench_camera_matrix_calculation,
    bench_material_creation,
    bench_camera_position_update,
    bench_canvas_scene_snapshot,
    bench_million_triangle_asset
);
criterion_main!(benches);
