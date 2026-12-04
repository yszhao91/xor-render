use criterion::{criterion_group, criterion_main, BenchmarkId, Criterion};
use xor_asset::{AssetId, AssetRegistry};

#[derive(Clone)]
struct DummyAsset {
    #[allow(dead_code)]
    data: String,
}

fn bench_asset_id_creation(c: &mut Criterion) {
    let mut group = c.benchmark_group("资源ID创建");

    for count in [100, 1000, 10000].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(count), count, |b, &count| {
            b.iter(|| {
                for _ in 0..count {
                    let _ = AssetId::new();
                }
            });
        });
    }

    group.finish();
}

fn bench_asset_registry_register(c: &mut Criterion) {
    let mut group = c.benchmark_group("资源注册");

    for count in [100, 1000, 10000].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(count), count, |b, &count| {
            b.iter(|| {
                let registry = AssetRegistry::new();
                for i in 0..count {
                    let id = AssetId::new();
                    let asset = DummyAsset {
                        data: format!("asset_{}", i),
                    };
                    registry.register(id, asset);
                }
            });
        });
    }

    group.finish();
}

fn bench_asset_registry_lookup(c: &mut Criterion) {
    let mut group = c.benchmark_group("资源查找");

    let registry = AssetRegistry::new();
    let mut ids = Vec::new();

    for i in 0..10000 {
        let id = AssetId::new();
        let asset = DummyAsset {
            data: format!("data_{}", i),
        };
        registry.register(id, asset);
        ids.push(id);
    }

    group.bench_function("查找10000个资源", |b| {
        b.iter(|| {
            for id in &ids {
                let _ = registry.get::<DummyAsset>(*id);
            }
        });
    });

    group.finish();
}

fn bench_asset_registry_contains(c: &mut Criterion) {
    let registry = AssetRegistry::new();
    let mut ids = Vec::new();

    for i in 0..1000 {
        let id = AssetId::new();
        let asset = DummyAsset {
            data: format!("data_{}", i),
        };
        registry.register(id, asset);
        ids.push(id);
    }

    c.bench_function("检查资源存在性", |b| {
        b.iter(|| {
            for id in &ids {
                let _ = registry.contains(*id);
            }
        });
    });
}

criterion_group!(
    benches,
    bench_asset_id_creation,
    bench_asset_registry_register,
    bench_asset_registry_lookup,
    bench_asset_registry_contains
);
criterion_main!(benches);
