//! 固定槽元数据沿同draw Uniform，数据读取仍varying；检查结果保留value/valid各自依赖。
use super::Value;
use crate::native_wgsl::NativeWgslTextureOperation as Op;
pub(super) fn result(operation: Op, arguments: &[Value]) -> Value {
    match operation {
        Op::Levels => Value::scalar(false),
        Op::Size => Value::scalar(arguments[0].any()),
        Op::LoadChecked => {
            let mut result = Value::scalar(false);
            result.fields.insert(0, Value::scalar(true));
            result
                .fields
                .insert(1, Value::scalar(arguments[0].any() || arguments[1].any()));
            result
        }
        Op::SampleGrad | Op::SampleLod => Value::scalar(true),
    }
}
