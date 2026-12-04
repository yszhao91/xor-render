//! 私有规范目录只保存验证后的声明，不暴露可变访问或第二套实例值。
use super::{
    MATERIAL_PARAMETER_CELL_BYTES, MAX_MATERIAL_PARAMETERS,
    MaterialParameterDeclaration as Declaration, MaterialParameterInterfaceError as Error, name,
};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// 名称按原UTF-8字节排序的不可变接口；dense slot不是持久名称身份。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MaterialParameterInterface {
    declarations: Box<[Declaration]>,
}
impl MaterialParameterInterface {
    /// 拒绝超额与重复名称，规范排序后丢弃外部Vec多余capacity。
    pub fn new(mut declarations: Vec<Declaration>) -> Result<Self, Error> {
        if declarations.len() > MAX_MATERIAL_PARAMETERS {
            return Err(Error::TooManyDeclarations {
                count: declarations.len(),
            });
        }
        for declaration in &declarations {
            name::validate_material_parameter_name(declaration.name())?;
            declaration.default_value().validate()?;
        }
        declarations.sort_unstable_by(|a, b| a.name().cmp(b.name()));
        for pair in declarations.windows(2) {
            if pair[0].name() == pair[1].name() {
                return Err(Error::DuplicateName(pair[0].name().to_owned()));
            }
        }
        Ok(Self {
            declarations: declarations.into_boxed_slice(),
        })
    }
    /// 只读规范目录；调用者不能绕过Owner修改已验证默认值。
    pub fn declarations(&self) -> &[Declaration] {
        &self.declarations
    }
    /// 按稳定名称查当前布局槽；新增参数可能改变dense slot，不改变导入符号。
    pub fn slot(&self, name: &str) -> Option<usize> {
        self.declarations
            .binary_search_by(|declaration| declaration.name().cmp(name))
            .ok()
    }
    /// 名称查找不创建另一份目录或缓存。
    pub fn get(&self, name: &str) -> Option<&Declaration> {
        self.slot(name).map(|slot| &self.declarations[slot])
    }
    /// 按规范布局借用生成默认cell；返回迭代器本身不分配银行。
    pub fn default_cells(&self) -> impl ExactSizeIterator<Item = [u32; 4]> + '_ {
        self.declarations.iter().map(Declaration::default_cell)
    }
    /// 实际默认payload形状，不代表已创建GPU绑定或计入显存。
    pub fn payload_bytes(&self) -> u64 {
        (self.declarations.len() * MATERIAL_PARAMETER_CELL_BYTES) as u64
    }
    /// 不可变目录的逻辑保留量：头部、精确声明切片及精确UTF-8名字。
    /// 不包含Arc分配器开销、调用方生成的银行、解析器暂存或进程RSS。
    pub fn logical_bytes(&self) -> u64 {
        (std::mem::size_of::<Self>()
            + std::mem::size_of_val(self.declarations())
            + self
                .declarations
                .iter()
                .map(|declaration| declaration.name().len())
                .sum::<usize>()) as u64
    }
}

impl Serialize for MaterialParameterInterface {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.declarations.serialize(serializer)
    }
}
impl<'de> Deserialize<'de> for MaterialParameterInterface {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::new(super::deserialize_bounded_entries::<
            D,
            Declaration,
            MAX_MATERIAL_PARAMETERS,
        >(deserializer, "参数声明")?)
        .map_err(serde::de::Error::custom)
    }
}
