//! 独立公开fresh输入图像；预检与性能正式样本分开，失败图像先保存。
use super::*;

pub(super) fn run(measure: &measurement::Measurement<'_>) -> serde_json::Value {
    let fixture = measure.fixture;
    let manual = fixture.manual();
    let mut images = Vec::new();
    let mut observations = Vec::new();
    let mut failures = Vec::new();
    for (name, lod, scene) in [
        ("off", false, &fixture.scene),
        ("on", true, &fixture.scene),
        ("manual", false, &manual),
    ] {
        let label = format!("e43-lod-{}-quality-{name}", fixture.case.label);
        let (mut renderer, _, _) = measurement::renderer(fixture, scene, measure.device, lod);
        match measure
            .output
            .draw(&mut renderer, measure.device, measure.queue, true)
        {
            Ok((frame, Some(capture))) => {
                image::save(&label, "rgba", &capture.output);
                image::save(&label, "rgba16f", &capture.hdr);
                failures.extend(
                    contracts::check(&frame, lod, measure.timestamps, fixture.case.sources, false)
                        .into_iter()
                        .map(|f| format!("{name}: {f}")),
                );
                if name != "manual" {
                    match geometry::capture(&renderer, measure.device, measure.queue, lod, &label) {
                        Ok(facts) => failures.extend(geometry::check(&facts, fixture.case, lod)),
                        Err(error) => failures.push(error),
                    }
                }
                if capture
                    .hdr
                    .as_chunks::<8>()
                    .0
                    .iter()
                    .filter(|p| p[..6].iter().any(|b| *b != 0))
                    .count()
                    <= 16
                    || capture
                        .hdr
                        .as_chunks::<2>()
                        .0
                        .iter()
                        .any(|b| !half::f16::from_le_bytes(*b).is_finite())
                {
                    failures.push(format!("{name}: HDR非零/有限性失败"));
                }
                observations.push(serde_json::json!({"name":name,"frame":frame}));
                images.push(Some(capture));
            }
            Ok(_) => {
                failures.push(format!("{name}: 实际图像捕获缺失"));
                images.push(None);
            }
            Err(error) => {
                failures.push(format!("{name}: {error}"));
                images.push(None);
            }
        }
    }
    for index in [0, 2] {
        match (&images[1], &images[index]) {
            (Some(on), Some(other)) => {
                for (kind, a, b) in [
                    ("Color", &on.output, &other.output),
                    ("HDR", &on.hdr, &other.hdr),
                ] {
                    if a != b {
                        failures.push(format!(
                            "ON与{} {kind}逐字节不同：first={:?} bytes={}/{}",
                            if index == 0 {
                                "OFF"
                            } else {
                                "独立显式选层"
                            },
                            a.iter().zip(b).position(|(a, b)| a != b),
                            a.len(),
                            b.len()
                        ));
                    }
                }
            }
            _ => failures.push("独立图像对照未完整".into()),
        }
    }
    serde_json::json!({"case":fixture.case,"fixture_identity":fixture.identity,
        "frames":observations,"failures":failures,"margins":fixture.margins(),
        "equal_nonzero_continuous_emissive_plane":true,"geometry_claim":"作者共面重三角化，不是通用资产画质结论"})
}
