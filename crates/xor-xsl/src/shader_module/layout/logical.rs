//! 唯一typed布局DAG；bool用规范4B，数组常量仍由原Naga解析，不另写求值器。
use super::{LayoutError, LayoutMetadata, round_up, structs};
use naga::{ScalarKind, TypeInner as Ty};

#[derive(Clone, Copy, Debug)]
pub(crate) enum LayoutPhase {
    Author,
    Specialized,
}

#[derive(Debug)]
pub(crate) struct LogicalLayout {
    pub alignment: u64,
    /// Runtime尾数组以一元素最小绑定容量投影；完整SizeOf仍由runtime_sized区分。
    pub minimum_size: u64,
    pub runtime_sized: bool,
    pub contains_bool: bool,
    pub offsets: Vec<u64>,
    pub stride: Option<u64>,
}

pub(super) type Row = Result<Option<LogicalLayout>, LayoutError>;
pub(crate) struct LayoutTable {
    pub(super) rows: Vec<Row>,
}

impl LayoutTable {
    pub(crate) fn get(
        &self,
        handle: naga::Handle<naga::Type>,
    ) -> Result<Option<&LogicalLayout>, LayoutError> {
        match self.rows.get(handle.index()).ok_or("逻辑布局类型越界")? {
            Ok(value) => Ok(value.as_ref()),
            Err(error) => Err(error.clone()),
        }
    }
    pub(crate) fn entry_workgroup_usage(
        &self,
        module: &naga::Module,
        info: &naga::valid::ModuleInfo,
        entry: usize,
    ) -> Result<(Option<u64>, bool), LayoutError> {
        let mut total = 0u64;
        let mut overridable = false;
        let mut unknown = false;
        for (handle, global) in module.global_variables.iter() {
            if global.space != naga::AddressSpace::WorkGroup
                || info.get_entry_point(entry)[handle].is_empty()
            {
                continue;
            }
            overridable |= !info[global.ty].contains(naga::valid::TypeFlags::CREATION_RESOLVED);
            let Some(layout) = self.get(global.ty)? else {
                unknown = true;
                continue;
            };
            if layout.runtime_sized {
                return Err("Workgroup不能以runtime尾数组作为完整SizeOf".into());
            }
            total = total
                .checked_add(round_up(16, layout.minimum_size)?)
                .ok_or("Workgroup逻辑总容量溢出")?;
        }
        Ok(((!unknown).then_some(total), overridable))
    }
}

pub(crate) fn project(
    module: &naga::Module,
    metadata: &LayoutMetadata,
    phase: LayoutPhase,
) -> Result<LayoutTable, LayoutError> {
    let mut rows = Vec::new();
    rows.try_reserve_exact(module.types.len())
        .map_err(|_| LayoutError::Budget("逻辑类型DAG分配失败".into()))?;
    for (handle, ty) in module.types.iter() {
        let row = layout(module, handle, &ty.inner, metadata, phase, &rows);
        // 属性合法性属于整个作者模块，而非仅入口可达资格；不掩盖死类型的非法属性。
        if let Err(LayoutError::Invalid(_)) = &row {
            return Err(row.err().ok_or("布局错误丢失")?);
        }
        rows.push(row);
    }
    Ok(LayoutTable { rows })
}

fn layout(
    module: &naga::Module,
    handle: naga::Handle<naga::Type>,
    ty: &Ty,
    metadata: &LayoutMetadata,
    phase: LayoutPhase,
    rows: &[Row],
) -> Row {
    let known = match *ty {
        Ty::Scalar(scalar) | Ty::Atomic(scalar) => scalar_layout(scalar)?,
        Ty::Vector { size, scalar } => vector_layout(size, scalar)?,
        Ty::Matrix {
            columns,
            rows,
            scalar,
        } => {
            let column = vector_layout(rows, scalar)?;
            let stride = round_up(column.alignment, column.minimum_size)?;
            LogicalLayout {
                alignment: column.alignment,
                minimum_size: stride
                    .checked_mul(columns as u64)
                    .ok_or("矩阵布局容量溢出")?,
                runtime_sized: false,
                contains_bool: false,
                offsets: Vec::new(),
                stride: Some(stride),
            }
        }
        Ty::Array { base, size, .. } => {
            let Some(base) = child(rows, base)? else {
                return Ok(None);
            };
            if base.runtime_sized {
                return Err(LayoutError::Invalid(
                    "数组元素不能是runtime-sized类型".into(),
                ));
            }
            let stride = round_up(base.alignment, base.minimum_size)?;
            if matches!(size, naga::ArraySize::Pending(_)) && matches!(phase, LayoutPhase::Author) {
                return Ok(None);
            }
            let count = size.resolve(module.to_ctx()).map_err(|e| {
                LayoutError::Unsupported(format!("Naga尚未解出数组实际元素数：{e}"))
            })?;
            let (count, runtime) = match count {
                naga::proc::IndexableLength::Known(n) => (u64::from(n), false),
                naga::proc::IndexableLength::Dynamic => (1, true),
            };
            LogicalLayout {
                alignment: base.alignment,
                minimum_size: stride.checked_mul(count).ok_or("数组布局容量溢出")?,
                runtime_sized: runtime,
                contains_bool: base.contains_bool,
                offsets: Vec::new(),
                stride: Some(stride),
            }
        }
        Ty::Struct { ref members, .. } => {
            return structs::layout(module, handle, members, metadata, rows);
        }
        _ => return Err("该类型没有本切片WGSL内存SizeOf合同".into()),
    };
    Ok(Some(known))
}

pub(super) fn child(
    rows: &[Row],
    handle: naga::Handle<naga::Type>,
) -> Result<Option<&LogicalLayout>, LayoutError> {
    match rows
        .get(handle.index())
        .ok_or("Naga类型依赖未先于消费者解析")?
    {
        Ok(layout) => Ok(layout.as_ref()),
        Err(error) => Err(error.clone()),
    }
}

fn scalar_layout(scalar: naga::Scalar) -> Result<LogicalLayout, LayoutError> {
    let boolean = scalar.kind == ScalarKind::Bool;
    let width = if boolean { 4 } else { u64::from(scalar.width) };
    if !width.is_power_of_two() {
        return Err("标量宽度没有明确WGSL布局".into());
    }
    Ok(LogicalLayout {
        alignment: width,
        minimum_size: width,
        runtime_sized: false,
        contains_bool: boolean,
        offsets: Vec::new(),
        stride: None,
    })
}
fn vector_layout(
    size: naga::VectorSize,
    scalar: naga::Scalar,
) -> Result<LogicalLayout, LayoutError> {
    let base = scalar_layout(scalar)?;
    let count = size as u64;
    Ok(LogicalLayout {
        alignment: base.alignment * if count == 2 { 2 } else { 4 },
        minimum_size: base.minimum_size * count,
        runtime_sized: false,
        contains_bool: base.contains_bool,
        offsets: Vec::new(),
        stride: None,
    })
}
