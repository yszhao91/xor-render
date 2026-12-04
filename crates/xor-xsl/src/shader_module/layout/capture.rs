//! Span和成员名核对后提取属性；元数据、原Arc源码及辅助计费仅由Core拥有。
use super::super::{ShaderModuleLayoutWork, limits};
use super::{LayoutError, attributes, budget, tokens};
use std::{ops::Range, sync::Arc};

#[derive(Clone, Copy)]
pub(super) struct CaptureBudget {
    pub max_structs: usize,
    pub max_members: usize,
    pub max_tokens: usize,
}
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct MemberAttributes {
    pub align: Option<u32>,
    pub size: Option<u32>,
}
#[derive(Debug)]
struct Member {
    name: Range<usize>,
    align: Option<usize>,
    size: Option<usize>,
}
#[derive(Debug)]
struct Record {
    span: Range<usize>,
    members: Vec<Member>,
}

/// 私有来源资格不从wire读取；CompiledModule和Stage只克隆同一个Arc。
#[derive(Debug)]
pub(crate) struct LayoutMetadata {
    source: Arc<str>,
    records: Vec<Record>,
    values: Vec<u32>,
    work: ShaderModuleLayoutWork,
}
impl LayoutMetadata {
    /// 同一原属性目录投影到IR冷链接后的真实Span域；成员文本范围仍借原Host源码。
    pub(crate) fn shift_ir_spans(&mut self, offset: usize) -> Result<(), LayoutError> {
        for record in &mut self.records {
            record.span.start = record
                .span
                .start
                .checked_add(offset)
                .ok_or("布局Span偏移溢出")?;
            record.span.end = record
                .span
                .end
                .checked_add(offset)
                .ok_or("布局Span结束溢出")?;
        }
        Ok(())
    }
    pub(in crate::shader_module) fn work(&self) -> ShaderModuleLayoutWork {
        self.work
    }
    pub(super) fn members(
        &self,
        module: &naga::Module,
        handle: naga::Handle<naga::Type>,
    ) -> Result<Vec<MemberAttributes>, LayoutError> {
        let naga::TypeInner::Struct { members, .. } = &module.types[handle].inner else {
            return Err("布局成员查询不是struct".into());
        };
        let Some(span) = module.types.get_span(handle).to_range() else {
            if module
                .special_types
                .predeclared_types
                .values()
                .any(|h| *h == handle)
            {
                return Ok(vec![MemberAttributes::default(); members.len()]);
            }
            return Err("struct缺少作者Span且不属于Naga预声明类型".into());
        };
        let key = (span.start, span.end);
        let index = self
            .records
            .binary_search_by_key(&key, |r| (r.span.start, r.span.end))
            .map_err(|_| LayoutError::Unsupported("特化struct无法关联原属性元数据".into()))?;
        let record = &self.records[index];
        if record.members.len() != members.len() {
            return Err("struct成员数量与来源不一致".into());
        }
        let mut attributes = Vec::new();
        attributes
            .try_reserve_exact(members.len())
            .map_err(|_| LayoutError::Budget("布局属性投影分配失败".into()))?;
        for (raw, member) in record.members.iter().zip(members) {
            if member.name.as_deref() != self.source.get(raw.name.clone()) {
                return Err("struct成员名称/顺序与原来源不一致".into());
            }
            attributes.push(MemberAttributes {
                align: raw.align.map(|i| self.values[i]),
                size: raw.size.map(|i| self.values[i]),
            });
        }
        Ok(attributes)
    }
}

pub(in crate::shader_module) fn capture(
    source: Arc<str>,
    module: &naga::Module,
    capabilities: naga::valid::Capabilities,
    author_limits: &limits::ShaderModuleLimits,
) -> Result<LayoutMetadata, LayoutError> {
    limits::check_source(&source, author_limits).map_err(|e| LayoutError::Budget(e.into()))?;
    capture_profile(
        source,
        module,
        capabilities,
        author_limits,
        author_limits.max_source_bytes,
    )
}

/// 仅供已限定可信Host的内部profile；不改变公开作者64KiB合同或复制属性投影算法。
pub(crate) fn capture_profile(
    source: Arc<str>,
    module: &naga::Module,
    capabilities: naga::valid::Capabilities,
    author_limits: &limits::ShaderModuleLimits,
    source_limit: usize,
) -> Result<LayoutMetadata, LayoutError> {
    if source.len() > source_limit {
        return Err(LayoutError::Budget(
            "Host布局源码超过已准入profile额度".into(),
        ));
    }
    limits::check_module(module, author_limits).map_err(|e| LayoutError::Budget(e.into()))?;
    let budget = budget::capture(&source, module)?;
    // 源码只做一次token投影；真实Span用二分借用切片，同时为alias命名提供完整目录。
    let tokens = tokens::scan(&source, 0..source.len(), budget.max_tokens)?;
    let token_capacity_bytes = tokens
        .capacity()
        .checked_mul(size_of::<tokens::Token>())
        .ok_or("布局token容量溢出")?;
    let mut records = Vec::new();
    let count = module
        .types
        .iter()
        .filter(|(h, ty)| {
            matches!(ty.inner, naga::TypeInner::Struct { .. })
                && module.types.get_span(*h).is_defined()
        })
        .count();
    records
        .try_reserve_exact(count)
        .map_err(|_| LayoutError::Budget("布局struct目录分配失败".into()))?;
    let mut queries = Vec::new();
    let mut member_count = 0usize;
    for (handle, ty) in module.types.iter() {
        let naga::TypeInner::Struct { members, .. } = &ty.inner else {
            continue;
        };
        let Some(span) = module.types.get_span(handle).to_range() else {
            continue;
        };
        if records.len() >= budget.max_structs {
            return Err(LayoutError::Budget("struct元数据超过独立额度".into()));
        }
        member_count = member_count
            .checked_add(members.len())
            .ok_or("布局成员数溢出")?;
        if member_count > budget.max_members {
            return Err(LayoutError::Budget("成员元数据超过独立额度".into()));
        }
        let begin = tokens.partition_point(|token| token.0.end <= span.start);
        let end = tokens.partition_point(|token| token.0.start < span.end);
        let record = capture_record(
            &source,
            span,
            &tokens[begin..end],
            members,
            &mut queries,
            budget
                .max_members
                .checked_mul(2)
                .ok_or("属性数量上界溢出")?,
        )?;
        records.push(record);
    }
    records.sort_unstable_by_key(|r| (r.span.start, r.span.end));
    if records.windows(2).any(|pair| pair[0].span == pair[1].span) {
        return Err("struct原Span重复，不能猜测属性归属".into());
    }
    let evaluated = attributes::evaluate(&source, module, &tokens, &queries, capabilities)?;
    let mut capacity = size_of::<LayoutMetadata>()
        .checked_add(
            records
                .capacity()
                .checked_mul(size_of::<Record>())
                .ok_or("元数据目录容量溢出")?,
        )
        .ok_or("元数据容量溢出")?;
    for record in &records {
        capacity = capacity
            .checked_add(
                record
                    .members
                    .capacity()
                    .checked_mul(size_of::<Member>())
                    .ok_or("成员元数据容量溢出")?,
            )
            .ok_or("元数据容量溢出")?;
    }
    capacity = capacity
        .checked_add(evaluated.usage.result_capacity_bytes)
        .ok_or("元数据值容量溢出")?;
    let work = ShaderModuleLayoutWork {
        token_count: tokens.len(),
        token_capacity_bytes,
        metadata_capacity_bytes: capacity,
        ..evaluated.usage
    };
    Ok(LayoutMetadata {
        source,
        records,
        values: evaluated.values,
        work,
    })
}

fn capture_record(
    source: &str,
    span: Range<usize>,
    tokens: &[tokens::Token],
    expected: &[naga::StructMember],
    queries: &mut Vec<Range<usize>>,
    max_queries: usize,
) -> Result<Record, LayoutError> {
    if tokens.first().map(|t| t.text(source)) != Some("struct") {
        return Err("Naga struct Span未覆盖声明头".into());
    }
    let mut index = tokens
        .iter()
        .position(|t| t.text(source) == "{")
        .ok_or("struct Span缺少开括号")?
        + 1;
    let mut members = Vec::new();
    members
        .try_reserve_exact(expected.len())
        .map_err(|_| LayoutError::Budget("成员元数据分配失败".into()))?;
    let (mut align, mut size) = (None, None);
    while let Some(token) = tokens.get(index) {
        let text = token.text(source);
        if text == "}" {
            break;
        }
        if text == "@" {
            let (name, expression, next) = tokens::attribute(source, tokens, index)?;
            let target = match name {
                "align" => Some(&mut align),
                "size" => Some(&mut size),
                _ => None,
            };
            if let Some(target) = target {
                if expression.is_empty() || target.is_some() {
                    return Err("布局属性来源重复或缺少表达式".into());
                }
                if queries.len() >= max_queries {
                    return Err(LayoutError::Budget("布局属性数量超过独立额度".into()));
                }
                queries
                    .try_reserve(1)
                    .map_err(|_| LayoutError::Budget("布局表达式目录分配失败".into()))?;
                *target = Some(queries.len());
                queries.push(expression);
            }
            index = next;
            continue;
        }
        if tokens.get(index + 1).map(|t| t.text(source)) == Some(":") {
            let member = expected.get(members.len()).ok_or("来源成员多于IR成员")?;
            if member.name.as_deref() != Some(text) {
                return Err("来源成员名称与Naga顺序不一致".into());
            }
            members.push(Member {
                name: token.0.clone(),
                align: align.take(),
                size: size.take(),
            });
            index += 2;
        } else {
            index += 1;
        }
    }
    if members.len() != expected.len() || align.is_some() || size.is_some() {
        return Err("成员/属性来源未完整闭合".into());
    }
    Ok(Record { span, members })
}
