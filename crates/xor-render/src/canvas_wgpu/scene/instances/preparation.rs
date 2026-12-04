//! 对同一结构版本的实例复用仿射基，变化矩阵同时供世界边界消费。
use super::super::mesh::SceneMesh;
use super::super::mesh::geometry::business_tint;
use super::*;
use crate::canvas_wgpu::object_transform;

#[cfg(test)]
thread_local! {
    pub(super) static ORDER_CAPACITY: std::cell::Cell<(usize, usize)> = const {
        std::cell::Cell::new((0, 0))
    };
}

/// 平移与法线的线性部分独立；不新增 N 规模矩阵缓存，不递推位置差以免误差漂移。
pub(super) fn prepare(
    record: &InstanceRecord,
    object: &CanvasSceneObject,
    mesh: Option<&SceneMesh>,
) -> Option<SceneInstance> {
    let same_basis =
        record.state.rotation == object.rotation_degrees && record.state.scale == object.scale;
    let mut instance = if let Some(mesh) = mesh.filter(|_| same_basis) {
        let slot = *record.slots.first()? as usize;
        // 槽位是结构版本内的缓存，身份失配必须交回完整装配，不能借用其他对象。
        if mesh.instance_objects.get(slot)?.as_deref() != Some(object.id.as_str()) {
            return None;
        }
        let mut instance = *mesh.instances.get(slot)?;
        if record.state.position != object.position {
            let [x, y, z] = object.position;
            instance.model[3] = [x, y, z, 1.0];
            // normal_2.w 尚保留逆转置的平移项；保留有限数值预检，不写过期值。
            let row = instance.normal[2];
            instance.normal[2][3] = -((row[0] * x + row[1] * y) + row[2] * z);
        }
        instance
    } else {
        SceneInstance::new(object_transform(object), business_tint())
    };
    instance.tint = business_tint();
    Some(
        instance
            .with_interaction(object.selected, object.hovered)
            .with_layers(object.layers.bits())
            .with_lighting_layers(object.lighting_layers.bits())
            .with_shadow_flags(object.shadow_caster_policy.metadata_flags(object.visible)),
    )
}

/// 只排序小键；144B实例载荷通过线性次数的置换交换，避免参与每次比较/分区搬移。
/// 索引映射先修正来源矩阵引用；所有操作仅改本次计划，不接触持久实例或GPU资源。
pub(super) fn order_writes(changes: &mut InstanceChanges) {
    if changes.writes.windows(2).all(|pair| pair[0].0 <= pair[1].0) {
        return;
    }
    let mut order = changes
        .writes
        .iter()
        .enumerate()
        .map(|(index, (slot, _))| (*slot, index))
        .collect::<Vec<_>>();
    order.sort_unstable_by_key(|(slot, _)| *slot);
    let mut destination = vec![0; order.len()];
    #[cfg(test)]
    ORDER_CAPACITY.with(|capacity| capacity.set((order.capacity(), destination.capacity())));
    for (next, (_, previous)) in order.into_iter().enumerate() {
        destination[previous] = next;
    }
    for (_, write) in &mut changes.transforms {
        *write = destination[*write];
    }
    // destination与载荷一起交换，每次至少归位一个元素；不另分配整份实例载荷。
    for index in 0..destination.len() {
        while destination[index] != index {
            let next = destination[index];
            changes.writes.swap(index, next);
            destination.swap(index, next);
        }
    }
}
