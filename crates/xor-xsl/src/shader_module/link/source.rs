//! 原始 UTF-8 来源映射。IR Span 不要求拼接作者文本。
use super::*;

#[derive(Clone, Copy)]
pub(crate) struct SourceMap<'a> {
    pub text: &'a str,
    pub label: &'a str,
    /// IR 可能包含生成 ABI/导入段，不能把生成位置夹到作者 EOF。
    pub span_bytes: usize,
}

pub(super) struct SourceTable<'a> {
    offsets: Vec<(usize, SourceMap<'a>)>,
}
impl<'a> SourceTable<'a> {
    pub(super) fn new(sources: [SourceMap<'a>; 2], extra: &[AdditionalSource<'a>]) -> Result<Self> {
        let [left, right] = sources;
        let ordered = std::iter::once(left)
            .chain(extra.iter().map(|source| source.source))
            .chain(std::iter::once(right));
        let mut start = 0usize;
        let mut offsets = Vec::new();
        for source in ordered {
            offsets.push((start, source));
            let end = start
                .checked_add(source.span_bytes)
                .filter(|end| u32::try_from(*end).is_ok())
                .ok_or_else(|| fail(Kind::Budget, "IR来源Span超出u32域"))?;
            start = end
                .checked_add(1)
                .ok_or_else(|| fail(Kind::Budget, "IR来源偏移溢出"))?;
        }
        Ok(Self { offsets })
    }

    fn slot(&self, side: Side) -> usize {
        match side {
            Side::Left => 0,
            Side::Extra(index) => index + 1,
            Side::Right => self.offsets.len() - 1,
        }
    }

    pub(super) fn offset(&self, side: Side) -> usize {
        self.offsets[self.slot(side)].0
    }

    pub(super) fn label(&self, side: Side) -> &'a str {
        self.offsets[self.slot(side)].1.label
    }

    pub(super) fn diagnostic(
        &self,
        span: naga::Span,
        kind: Kind,
        message: impl Into<String>,
    ) -> Diagnostic {
        let message = message.into();
        let Some(range) = span.to_range() else {
            return fail(kind, message);
        };
        let index = self
            .offsets
            .partition_point(|(start, _)| *start <= range.start)
            - 1;
        let (start, source) = self.offsets[index];
        let offset = range.start - start;
        if offset < source.text.len() {
            Diagnostic::at(source.text, source.label, offset, kind, message)
        } else {
            fail(
                kind,
                format!(
                    "{}生成ABI/导入段（IR字节{offset}）：{message}",
                    source.label
                ),
            )
        }
    }
}
