//! 唯一非递归Naga语句遍历，供通用预算、Surface反射和来源分析共同使用。
pub(crate) fn visit<'a>(body: &'a naga::Block, mut visitor: impl FnMut(&'a naga::Statement)) {
    let mut blocks = vec![body];
    while let Some(block) = blocks.pop() {
        for statement in block.iter() {
            visitor(statement);
            match statement {
                naga::Statement::Block(block) => blocks.push(block),
                naga::Statement::If { accept, reject, .. } => blocks.extend([accept, reject]),
                naga::Statement::Switch { cases, .. } => {
                    blocks.extend(cases.iter().map(|c| &c.body))
                }
                naga::Statement::Loop {
                    body, continuing, ..
                } => blocks.extend([body, continuing]),
                _ => (),
            }
        }
    }
}
