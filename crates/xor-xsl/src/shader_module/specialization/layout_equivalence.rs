//! 导出只比对两版真实typed IR，不重算WGSL布局；任何偏移/步长变化都不能沿用原阶段身份。
use naga::{GlobalVariable, Handle, Module, Type, TypeInner as Ty};
use std::collections::{BTreeMap, BTreeSet};
type Types = (Handle<Type>, Handle<Type>);
type Bound<'a> = BTreeMap<(u32, u32), &'a GlobalVariable>;

#[cfg(test)]
pub(in crate::shader_module) fn check(before: &Module, after: &Module) -> Result<(), String> {
    check_with(before, after, |_, _| Ok(()))
}

pub(crate) fn check_with(
    before: &Module,
    after: &Module,
    mut compare: impl FnMut(Handle<Type>, Handle<Type>) -> Result<(), String>,
) -> Result<(), String> {
    if before.entry_points.len() != after.entry_points.len() {
        return Err("阶段入口目录改变".into());
    }
    let (left_bound, left_plain) = globals(before)?;
    let (right_bound, right_plain) = globals(after)?;
    if left_bound.keys().ne(right_bound.keys()) || left_plain.len() != right_plain.len() {
        return Err("全局资源绑定或非绑定变量目录改变".into());
    }
    let mut pending = Vec::new();
    for (key, left) in left_bound {
        root(left, right_bound[&key], &mut pending)?;
    }
    // 官方writer先按global arena顺序写出全部声明；其const初始化不能读另一var，
    // Naga重解析不会产生跨global依赖重排。名字可合法改写，不能拿名字或句柄配对。
    for (left, right) in left_plain.into_iter().zip(right_plain) {
        root(left, right, &mut pending)?;
    }
    for (left, right) in before.entry_points.iter().zip(&after.entry_points) {
        let (left, right) = (&left.function, &right.function);
        if left.arguments.len() != right.arguments.len() {
            return Err("入口参数目录改变".into());
        }
        for (a, b) in left.arguments.iter().zip(&right.arguments) {
            if a.binding != b.binding {
                return Err("入口参数binding改变".into());
            }
            pending.push((a.ty, b.ty));
        }
        match (&left.result, &right.result) {
            (Some(a), Some(b)) if a.binding == b.binding => pending.push((a.ty, b.ty)),
            (None, None) => (),
            _ => return Err("入口返回值binding或类型形状改变".into()),
        }
    }
    let mut checked = BTreeSet::new();
    while let Some((a, b)) = pending.pop() {
        if !checked.insert((a.index(), b.index())) {
            continue;
        }
        compare(a, b)?;
        match (&before.types[a].inner, &after.types[b].inner) {
            (
                Ty::Struct {
                    members: a,
                    span: sa,
                },
                Ty::Struct {
                    members: b,
                    span: sb,
                },
            ) => {
                if sa != sb || a.len() != b.len() {
                    return Err("结构span或成员数量改变".into());
                }
                for (index, (a, b)) in a.iter().zip(b).enumerate() {
                    if a.offset != b.offset || a.binding != b.binding {
                        return Err(format!(
                            "结构成员#{index}偏移/binding改变：{}→{}",
                            a.offset, b.offset
                        ));
                    }
                    pending.push((a.ty, b.ty));
                }
            }
            (
                Ty::Array {
                    base: a,
                    size: sa,
                    stride: ta,
                },
                Ty::Array {
                    base: b,
                    size: sb,
                    stride: tb,
                },
            ) => {
                if sa != sb || ta != tb {
                    return Err("数组元素数量或stride改变".into());
                }
                pending.push((*a, *b));
            }
            (Ty::BindingArray { base: a, size: sa }, Ty::BindingArray { base: b, size: sb }) => {
                if sa != sb {
                    return Err("binding array数量改变".into());
                }
                pending.push((*a, *b));
            }
            (Ty::Pointer { base: a, space: sa }, Ty::Pointer { base: b, space: sb }) => {
                if sa != sb {
                    return Err("pointer地址空间/权限改变".into());
                }
                pending.push((*a, *b));
            }
            // 以下锁定Naga29变体均无类型句柄；Eq是真实类别/标量/维数/权限，非handle巧合。
            (
                a @ (Ty::Scalar(_)
                | Ty::Atomic(_)
                | Ty::Vector { .. }
                | Ty::Matrix { .. }
                | Ty::CooperativeMatrix { .. }
                | Ty::ValuePointer { .. }
                | Ty::Image { .. }
                | Ty::Sampler { .. }
                | Ty::AccelerationStructure { .. }
                | Ty::RayQuery { .. }),
                b,
            ) if a == b => (),
            _ => return Err("类型类别、标量或维数改变".into()),
        }
    }
    Ok(())
}
fn root(
    left: &GlobalVariable,
    right: &GlobalVariable,
    pending: &mut Vec<Types>,
) -> Result<(), String> {
    if left.space != right.space || left.binding != right.binding {
        return Err("全局地址空间/访问权限或binding改变".into());
    }
    pending.push((left.ty, right.ty));
    Ok(())
}
fn globals(module: &Module) -> Result<(Bound<'_>, Vec<&GlobalVariable>), String> {
    let mut bound = BTreeMap::new();
    let mut plain = Vec::new();
    for (_, global) in module.global_variables.iter() {
        if let Some(binding) = global.binding {
            if bound
                .insert((binding.group, binding.binding), global)
                .is_some()
            {
                return Err("重复binding无法唯一证明导出布局对应关系".into());
            }
        } else {
            plain.push(global);
        }
    }
    Ok((bound, plain))
}
