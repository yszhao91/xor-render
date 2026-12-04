//! 同一候选pose生成实际每batch镜像和支持盒；不重新扫描顶点。
use super::*;
pub(super) fn prepare(
    state: &SkinningState,
    plan: &mut SkinningFramePlan,
    sources: &SkinningSources,
    changed_actors: Vec<usize>,
) -> Result<(), CanvasRenderError> {
    for actor in changed_actors {
        let source = &sources.actors[actor];
        let pose = state.pose_for(source);
        for &(base, primitive) in &sources.batches[actor] {
            let p = &source.animation.primitives[primitive];
            let mirror = if p.skin.is_none() {
                let m = pose.palette[p.node as usize];
                let a = m[0].map(f64::from);
                let b = m[1].map(f64::from);
                let c = m[2].map(f64::from);
                let det = a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
                    + a[2] * (b[0] * c[1] - b[1] * c[0]);
                det < 0.0
            } else {
                false
            };
            plan.metadata.push((
                base,
                mirror,
                super::super::bounds::bounds_for(source, &pose, Some(primitive))?,
            ));
        }
    }
    Ok(())
}
