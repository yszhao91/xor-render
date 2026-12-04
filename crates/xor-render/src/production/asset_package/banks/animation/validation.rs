//! 从真实raw顶点银行重算skin支持盒；全部alias都须通过，不能借首个mesh猜配对。
use super::super::super::wire::geometry::WireMesh;
use super::super::BlobRecord;
use super::*;

pub(in crate::production::asset_package) fn validate_all(
    meshes: &[WireMesh],
    records: &[BlobRecord],
    payload: &[u8],
    limits: Limits,
) -> Result<(), Error> {
    for mesh in meshes {
        let Some(id) = mesh.animation else { continue };
        let plan = AnimationPlan::new(records[id as usize].slice(payload)?, limits)?;
        let vertices = records[mesh.vertex as usize].slice(payload)?;
        let indices = records[mesh.index as usize].slice(payload)?;
        if plan.primitives.len() != mesh.submeshes.len() {
            return Err(invalid("动态基元与submesh未一一配对"));
        }
        let mut end = 0u32;
        for (p, submesh) in plan.primitives.iter().zip(&mesh.submeshes) {
            end = p.start.checked_add(p.count).ok_or_else(overflow)?;
            if u64::from(end) > records[mesh.vertex as usize].count
                || submesh.volume_transform.is_some()
            {
                return Err(invalid("动态顶点范围或静态体积metric非法"));
            }
            let first = (submesh.start as usize)
                .checked_mul(4)
                .ok_or_else(overflow)?;
            let last = (submesh
                .start
                .checked_add(submesh.count)
                .ok_or_else(overflow)? as usize)
                .checked_mul(4)
                .ok_or_else(overflow)?;
            let range = indices
                .get(first..last)
                .ok_or_else(|| invalid("动态索引范围越界"))?;
            if range
                .as_chunks::<4>()
                .0
                .iter()
                .map(|v| u32::from_le_bytes(*v))
                .any(|i| i < p.start || i >= end)
            {
                return Err(invalid("submesh索引越过真实动态顶点区间"));
            }
            if let Some(s) = &p.skin {
                plan.source
                    .validate_skin_binding_rows(
                        s.skin,
                        p.count as usize,
                        |i| s.row(i),
                        &s.bounds,
                        |i| {
                            let start = (p.start as usize + i) * 48;
                            core::array::from_fn(|axis| {
                                f32::from_bits(u32::from_le_bytes(
                                    vertices[start + axis * 4..start + axis * 4 + 4]
                                        .try_into()
                                        .unwrap(),
                                ))
                            })
                        },
                    )
                    .map_err(invalid)?;
            }
        }
        if u64::from(end) != records[mesh.vertex as usize].count {
            return Err(invalid("动态基元未覆盖真实顶点bank"));
        }
    }
    Ok(())
}
