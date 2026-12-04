use super::{
    error::{add, limit},
    RenderAssetPackageError as Error, RenderAssetPackageLimits as Limits,
};

mod graph;
mod named;
mod post_program;
mod program;

/// 每次取片先checked；计数和字符串在分配前同时检查余额和声明限额。
pub(super) struct Reader<'a> {
    bytes: &'a [u8],
    offset: usize,
    pub limits: Limits,
    strings: u64,
    submeshes: u64,
    mips: u64,
    levels: u64,
    program_payload: u64,
}
impl<'a> Reader<'a> {
    pub fn new(bytes: &'a [u8], limits: Limits) -> Self {
        Self {
            bytes,
            offset: 0,
            limits,
            strings: 0,
            submeshes: 0,
            mips: 0,
            levels: 0,
            program_payload: 0,
        }
    }
    pub fn take(&mut self, n: usize) -> Result<&'a [u8], Error> {
        let end = self
            .offset
            .checked_add(n)
            .filter(|e| *e <= self.bytes.len())
            .ok_or(Error::Truncated {
                offset: self.offset as u64,
                needed: n as u64,
            })?;
        let bytes = &self.bytes[self.offset..end];
        self.offset = end;
        Ok(bytes)
    }
    pub fn u8(&mut self) -> Result<u8, Error> {
        Ok(self.take(1)?[0])
    }
    pub fn u32(&mut self) -> Result<u32, Error> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    pub fn u64(&mut self) -> Result<u64, Error> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
    pub fn f32(&mut self) -> Result<f32, Error> {
        Ok(f32::from_bits(self.u32()?))
    }
    pub fn boolean(&mut self) -> Result<bool, Error> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(Error::invalid("metadata", "", "bool或Option标签必须为0或1")),
        }
    }
    pub fn string(&mut self) -> Result<String, Error> {
        let n = self.u32()?;
        limit(
            "单字符串字节",
            n.into(),
            self.limits.max_string_bytes.into(),
        )?;
        add(
            "全部字符串字节",
            &mut self.strings,
            n.into(),
            self.limits.max_total_string_bytes,
        )?;
        let bytes = self.take(usize::try_from(n).map_err(|_| Error::AllocationFailed)?)?;
        let text =
            std::str::from_utf8(bytes).map_err(|_| Error::invalid("字符串", "", "非UTF-8"))?;
        let mut result = String::new();
        result
            .try_reserve_exact(text.len())
            .map_err(|_| Error::AllocationFailed)?;
        result.push_str(text);
        Ok(result)
    }
    /// blob内原EXPOSURE文本同样纳入包全局字符串额度，不重复创建String。
    pub fn account_string_bytes(&mut self, count: usize) -> Result<(), Error> {
        limit(
            "单字符串字节",
            count as u64,
            self.limits.max_string_bytes.into(),
        )?;
        add(
            "全部字符串字节",
            &mut self.strings,
            count as u64,
            self.limits.max_total_string_bytes,
        )
    }
    pub fn optional_string(&mut self) -> Result<Option<String>, Error> {
        if self.boolean()? {
            Ok(Some(self.string()?))
        } else {
            Ok(None)
        }
    }
    pub fn count(&mut self, field: &'static str, max: u32, minimum: usize) -> Result<usize, Error> {
        let n = self.u32()?;
        limit(field, n.into(), max.into())?;
        self.check_count(n, minimum)
    }
    pub fn check_count(&self, n: u32, minimum: usize) -> Result<usize, Error> {
        let n = usize::try_from(n).map_err(|_| Error::AllocationFailed)?;
        let bytes = n
            .checked_mul(minimum)
            .ok_or_else(|| Error::invalid("计数", "", "字节溢出"))?;
        if bytes > self.bytes.len() - self.offset {
            return Err(Error::Truncated {
                offset: self.offset as u64,
                needed: bytes as u64,
            });
        }
        Ok(n)
    }
    pub fn submesh_count(&mut self) -> Result<usize, Error> {
        let n = self.count("子网格数", self.limits.max_submesh_records, 14)?;
        add(
            "子网格总数",
            &mut self.submeshes,
            n as u64,
            self.limits.max_submesh_records.into(),
        )?;
        Ok(n)
    }
    pub fn mip_count(&mut self) -> Result<usize, Error> {
        let n = self.count("单纹理mip数", 32, 12)?;
        add(
            "mip引用总数",
            &mut self.mips,
            n as u64,
            self.limits.max_mip_references.into(),
        )?;
        Ok(n)
    }
    /// 已通过借用作者配对的两统计面引用同样消费原mip目录额度。
    pub fn normal_moment_mips(&mut self, count: usize) -> Result<(), Error> {
        add(
            "mip引用总数",
            &mut self.mips,
            count as u64,
            self.limits.max_mip_references.into(),
        )
    }
    pub fn level_count(&mut self) -> Result<usize, Error> {
        let n = self.count("单链LOD层数", self.limits.max_lod_levels_per_chain, 16)?;
        add(
            "LOD引用总数",
            &mut self.levels,
            n as u64,
            self.limits.max_lod_level_references.into(),
        )?;
        Ok(n)
    }
    pub fn finish(self) -> Result<(), Error> {
        if self.offset == self.bytes.len() {
            Ok(())
        } else {
            Err(Error::invalid("metadata", "", "存在尾部未消费字节"))
        }
    }
}

pub(super) struct Writer {
    bytes: Vec<u8>,
    max: u64,
}
impl Writer {
    pub fn new(max: u64) -> Self {
        Self {
            bytes: Vec::new(),
            max,
        }
    }
    /// 带临时wire的整包已联合准入后预留输出；避免增长中的旧/新Vec并发副本。
    pub fn with_capacity(max: u64, count: u64) -> Result<Self, Error> {
        limit("编码字节", count, max)?;
        let bytes = vector(usize::try_from(count).map_err(|_| Error::AllocationFailed)?)?;
        Ok(Self { bytes, max })
    }
    pub fn bytes(&mut self, bytes: &[u8]) -> Result<(), Error> {
        let next = (self.bytes.len() as u64)
            .checked_add(bytes.len() as u64)
            .ok_or_else(|| Error::invalid("容量", "", "编码字节溢出"))?;
        limit("编码字节", next, self.max)?;
        self.bytes
            .try_reserve(bytes.len())
            .map_err(|_| Error::AllocationFailed)?;
        self.bytes.extend_from_slice(bytes);
        Ok(())
    }
    pub fn u8(&mut self, v: u8) -> Result<(), Error> {
        self.bytes(&[v])
    }
    pub fn u32(&mut self, v: u32) -> Result<(), Error> {
        self.bytes(&v.to_le_bytes())
    }
    pub fn u64(&mut self, v: u64) -> Result<(), Error> {
        self.bytes(&v.to_le_bytes())
    }
    pub fn f32(&mut self, v: f32) -> Result<(), Error> {
        self.u32(v.to_bits())
    }
    pub fn boolean(&mut self, v: bool) -> Result<(), Error> {
        self.u8(u8::from(v))
    }
    pub fn string(&mut self, v: &str) -> Result<(), Error> {
        self.u32(u32::try_from(v.len()).map_err(|_| Error::invalid("字符串", "", "超过u32"))?)?;
        self.bytes(v.as_bytes())
    }
    pub fn optional_string(&mut self, v: &Option<String>) -> Result<(), Error> {
        self.boolean(v.is_some())?;
        if let Some(v) = v {
            self.string(v)?;
        }
        Ok(())
    }
    pub fn finish(self) -> Vec<u8> {
        self.bytes
    }
    pub fn len(&self) -> usize {
        self.bytes.len()
    }
    pub fn capacity(&self) -> usize {
        self.bytes.capacity()
    }
}

pub(super) fn vector<T>(count: usize) -> Result<Vec<T>, Error> {
    let mut result = Vec::new();
    result
        .try_reserve_exact(count)
        .map_err(|_| Error::AllocationFailed)?;
    Ok(result)
}
