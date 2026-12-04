use super::support::*;
use crate::canvas_wgpu::scene::environment::pipeline::{
    shader_source, shader_source_with_dispatch,
};
use wgpu::naga::{self, Statement};

fn validated(source: &str) -> naga::Module {
    let module = naga::front::wgsl::parse_str(source)
        .unwrap_or_else(|error| panic!("{}", error.emit_to_string(source)));
    // 必须包含控制流uniformity检查，不能只解析文本便宣称barrier安全。
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::all(),
    )
    .validate(&module)
    .unwrap();
    assert_eq!(module.entry_points.len(), 1);
    assert_eq!(module.entry_points[0].workgroup_size, [8, 8, 1]);
    module
}

#[test]
fn cooperative_variant_changes_only_diffuse_and_all_six_actual_sources_validate() {
    for kind in [
        RecipeKind::Convert,
        RecipeKind::Mips,
        RecipeKind::Projection,
        RecipeKind::Diffuse,
        RecipeKind::Prefilter,
        RecipeKind::Dfg,
    ] {
        let original = shader_source(kind);
        let serial = shader_source_with_dispatch(kind, DiffuseDispatch::SerialPixels);
        let cooperative = shader_source_with_dispatch(kind, DiffuseDispatch::Workgroup64);
        assert_eq!(original, serial);
        if kind == RecipeKind::Diffuse {
            assert_ne!(serial, cooperative);
        } else {
            assert_eq!(serial, cooperative);
        }
        validated(&cooperative);
    }
}

fn has_barrier(statement: &Statement) -> bool {
    match statement {
        Statement::ControlBarrier(_)
        | Statement::MemoryBarrier(_)
        | Statement::WorkGroupUniformLoad { .. } => true,
        Statement::Block(block) => block.iter().any(has_barrier),
        Statement::If { accept, reject, .. } => {
            accept.iter().any(has_barrier) || reject.iter().any(has_barrier)
        }
        Statement::Loop {
            body, continuing, ..
        } => body.iter().any(has_barrier) || continuing.iter().any(has_barrier),
        Statement::Switch { cases, .. } => cases.iter().any(|c| c.body.iter().any(has_barrier)),
        _ => false,
    }
}

/// 逆序传递后继同步；Naga给末尾If两路补Return时，已经退出全部同步域。
/// 循环仍可能再次到达同步，不能以本轮Return后无语句为由提前退lane。
fn barrier_sites(
    block: &naga::Block,
    conditional: bool,
    in_loop: bool,
    sync_after: bool,
    sites: &mut [usize; 2],
) -> Result<(), &'static str> {
    let mut later_sync = sync_after;
    for statement in block.iter().rev() {
        match statement {
            Statement::ControlBarrier(flags) => {
                if !flags.contains(naga::Barrier::WORK_GROUP) || conditional {
                    return Err("lane条件分支或不同同步域的barrier不满足合作积分合同");
                }
                sites[usize::from(in_loop)] += 1;
            }
            Statement::Block(child) => {
                barrier_sites(child, conditional, in_loop, later_sync, sites)?;
            }
            Statement::If { accept, reject, .. } => {
                barrier_sites(accept, true, in_loop, later_sync, sites)?;
                barrier_sites(reject, true, in_loop, later_sync, sites)?;
            }
            Statement::Loop {
                body, continuing, ..
            } => {
                barrier_sites(
                    body,
                    conditional,
                    true,
                    later_sync || continuing.iter().any(has_barrier),
                    sites,
                )?;
                barrier_sites(
                    continuing,
                    conditional,
                    true,
                    later_sync || body.iter().any(has_barrier),
                    sites,
                )?;
            }
            Statement::Switch { cases, .. } => {
                let mut next_case_sync = later_sync;
                for case in cases.iter().rev() {
                    let after = if case.fall_through {
                        next_case_sync
                    } else {
                        later_sync
                    };
                    barrier_sites(&case.body, true, in_loop, after, sites)?;
                    next_case_sync = after || case.body.iter().any(has_barrier);
                }
            }
            Statement::Return { .. } if in_loop || later_sync => {
                return Err("lane不能在循环中或剩余同步之前退出");
            }
            Statement::Kill | Statement::MemoryBarrier(_) => {
                return Err("合作积分不允许隐藏退出或替代执行同步");
            }
            _ => {}
        }
        later_sync |= has_barrier(statement);
    }
    Ok(())
}

#[test]
fn actual_cooperative_entry_has_uniform_barriers_separate_builtins_and_1024_byte_shared_array() {
    let source = shader_source_with_dispatch(RecipeKind::Diffuse, DiffuseDispatch::Workgroup64);
    let module = validated(&source);
    let entry = &module.entry_points[0].function;
    assert_eq!(entry.arguments.len(), 2);
    assert_eq!(
        entry.arguments[0].binding,
        Some(naga::Binding::BuiltIn(naga::BuiltIn::WorkGroupId))
    );
    assert_eq!(
        entry.arguments[1].binding,
        Some(naga::Binding::BuiltIn(naga::BuiltIn::LocalInvocationIndex))
    );
    let shared: Vec<_> = module
        .global_variables
        .iter()
        .filter(|(_, var)| var.space == naga::AddressSpace::WorkGroup)
        .collect();
    assert_eq!(shared.len(), 1);
    let naga::TypeInner::Array {
        base,
        size: naga::ArraySize::Constant(count),
        stride,
    } = &module.types[shared[0].1.ty].inner
    else {
        panic!("共享内存必须是固定长度数组");
    };
    assert_eq!((count.get(), *stride), (64, 16));
    assert_eq!(count.get() * *stride, 1024);
    assert_eq!(
        module.types[*base].inner,
        naga::TypeInner::Vector {
            size: naga::VectorSize::Quad,
            scalar: naga::Scalar {
                kind: naga::ScalarKind::Float,
                width: 4
            },
        }
    );
    let mut sites = [0; 2];
    barrier_sites(&entry.body, false, false, false, &mut sites).unwrap();
    // 两处静态站点：首同步一次、六层树循环各一次，共7次动态同步。
    // 此处不把静态文本调用数误当真实GPU执行次数。
    assert_eq!(sites, [1, 1]);
}

fn entry_source(body: &str) -> String {
    format!(
        "@compute @workgroup_size(8, 8, 1)\nfn main(@builtin(local_invocation_index) lane: u32) {{ {body} }}"
    )
}

#[test]
fn naga_terminal_if_returns_after_all_barriers_are_safe() {
    for body in [
        "workgroupBarrier(); if lane == 0u { let observed = lane + 1u; }",
        "workgroupBarrier(); if lane == 0u { return; }",
        "workgroupBarrier(); { if lane == 0u { return; } }",
    ] {
        let module = validated(&entry_source(body));
        let mut sites = [0; 2];
        barrier_sites(
            &module.entry_points[0].function.body,
            false,
            false,
            false,
            &mut sites,
        )
        .unwrap();
        assert_eq!(sites, [1, 0]);
    }
    // 观察真正frontend结果：源没有return，Naga却在末尾If两条分支补Return。
    let module = validated(&entry_source("workgroupBarrier(); if lane == 0u {}"));
    let Some(Statement::If { accept, reject, .. }) = module.entry_points[0].function.body.last()
    else {
        panic!("Naga末尾分支形状已改变，须重新核对隐式终止合同");
    };
    assert!(matches!(
        accept.last(),
        Some(Statement::Return { value: None })
    ));
    assert!(matches!(
        reject.last(),
        Some(Statement::Return { value: None })
    ));
}

#[test]
fn entry_ir_rejects_returns_before_later_nested_barriers_or_inside_loops() {
    for body in [
        "return; workgroupBarrier();",
        "if lane == 0u { return; } workgroupBarrier();",
        "{ if lane == 0u { return; } } workgroupBarrier();",
        "{ workgroupBarrier(); if lane == 0u { return; } } workgroupBarrier();",
        "for(var i = 0u; i < 1u; i++) { workgroupBarrier(); if lane == 0u { return; } }",
    ] {
        // 退化源只用于观察IR；实际生产源仍必须通过上面的all flags完整Validator。
        let source = entry_source(body);
        let module = naga::front::wgsl::parse_str(&source).unwrap();
        let mut sites = [0; 2];
        assert!(
            barrier_sites(
                &module.entry_points[0].function.body,
                false,
                false,
                false,
                &mut sites
            )
            .is_err(),
            "同步前/循环内返回必须拒绝：{body}"
        );
    }
}
