//! 先校验sparse的实际索引顺序/范围，再允许glTF迭代器读取零初始化通道。
use super::*;
pub(in crate::importers::model_importer) fn validate_sparse(
    accessor: &gltf::Accessor<'_>,
    buffers: &[gltf::buffer::Data],
) -> XorResult<()> {
    let Some(sparse) = accessor.sparse() else {
        return Ok(());
    };
    let indices = sparse.indices();
    let view = indices.view();
    let size = match indices.index_type() {
        gltf::accessor::sparse::IndexType::U8 => 1,
        gltf::accessor::sparse::IndexType::U16 => 2,
        gltf::accessor::sparse::IndexType::U32 => 4,
    };
    let first = view
        .offset()
        .checked_add(indices.offset())
        .ok_or_else(source::budget_error)?;
    let bytes = buffers
        .get(view.buffer().index())
        .and_then(|b| b.0.get(first..))
        .ok_or_else(|| XorError::message("morph sparse索引buffer缺失"))?;
    let mut previous = None;
    for index in 0..sparse.count() {
        let word = bytes
            .get(index * size..(index + 1) * size)
            .ok_or_else(|| XorError::message("sparse索引截断"))?;
        let value = match size {
            1 => u32::from(word[0]),
            2 => u32::from(u16::from_le_bytes(word.try_into().expect("2B"))),
            _ => u32::from_le_bytes(word.try_into().expect("4B")),
        };
        if value as usize >= accessor.count() || previous.is_some_and(|p| value <= p) {
            return Err(XorError::message("morph sparse索引须严格递增且不越界"));
        }
        previous = Some(value);
    }
    Ok(())
}
