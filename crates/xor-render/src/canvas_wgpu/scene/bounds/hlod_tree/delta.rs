//! 同一Delta先更新实际源边界，再派生proxy并集写入；旧帧照旧持COW表。
use super::*;
use crate::canvas_wgpu::CanvasRenderError;
type SourceBoundWrite = (usize, [[f32; 3]; 3], Option<SceneAabb>);
type ProxyBoundWrite = (usize, Option<SceneAabb>);

impl HlodBoundsTree {
    pub(in crate::canvas_wgpu::scene::bounds) fn plan_delta(
        &self,
        writes: &[SourceBoundWrite],
    ) -> Result<(HlodBoundsDelta, Vec<ProxyBoundWrite>), CanvasRenderError> {
        let changed = writes
            .iter()
            .filter(|(source, _, _)| self.sources.contains_key(source))
            .count();
        let capacity = changed.checked_mul(32 * 24).ok_or_else(allocation)?;
        let required = self
            .capacity_bytes()
            .checked_add((capacity as u64).checked_mul(128).ok_or_else(allocation)?)
            .ok_or_else(allocation)?;
        if changed > 0 && required > self.limit {
            return Err(CanvasRenderError::SceneBufferCapacityExceeded {
                resource: "HLOD稀疏边界工作",
                required_bytes: required,
                max_bytes: self.limit,
            });
        }
        let mut delta = HlodBoundsDelta {
            writes: Vec::new(),
            index: HashMap::new(),
        };
        delta
            .writes
            .try_reserve_exact(capacity)
            .map_err(|_| allocation())?;
        delta
            .index
            .try_reserve(capacity)
            .map_err(|_| allocation())?;
        let mut affected = Vec::new();
        affected
            .try_reserve_exact(changed * 32)
            .map_err(|_| allocation())?;
        for &(source, _, bound) in writes {
            let Some(&(mut group, mut node)) = self.sources.get(&source) else {
                continue;
            };
            let mut value = leaf(bound);
            loop {
                affected.push(group);
                delta.write(group, node, value);
                while node > 1 {
                    node /= 2;
                    value = branch(
                        delta.read(self, group, node * 2),
                        delta.read(self, group, node * 2 + 1),
                    );
                    delta.write(group, node, value);
                }
                let Some((parent, slot)) = self.groups[group].parent else {
                    break;
                };
                group = parent;
                node = slot;
            }
        }
        affected.sort_unstable();
        affected.dedup();
        let mut proxies = Vec::new();
        proxies
            .try_reserve_exact(affected.len())
            .map_err(|_| allocation())?;
        for group in affected {
            if let Some(source) = self.groups[group].proxy {
                proxies.push((source, known(delta.read(self, group, 1))));
            }
        }
        Ok((delta, proxies))
    }
}
