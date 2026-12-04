//! 有界规范Map：不复制原像素/图，只缓存每对64B摘要后按字节顺序合并。
use super::*;
pub(in crate::production::hlod) struct MapCompound<'a, 'b> {
    hash: &'a mut CanonicalHash<'b>,
    pairs: Vec<([u8; 32], [u8; 32])>,
    key: Option<[u8; 32]>,
}
impl<'a, 'b> MapCompound<'a, 'b> {
    pub(super) fn new(hash: &'a mut CanonicalHash<'b>) -> Self {
        Self {
            hash,
            pairs: Vec::new(),
            key: None,
        }
    }
    fn child<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<[u8; 32], HashError> {
        let mut hash = CanonicalHash::new(&mut *self.hash.used, self.hash.limit);
        hash.value(value)?;
        Ok(hash.finish())
    }
}
impl ser::SerializeMap for MapCompound<'_, '_> {
    type Ok = ();
    type Error = HashError;
    fn serialize_key<T: Serialize + ?Sized>(&mut self, key: &T) -> Result<(), HashError> {
        if self.key.is_some() {
            return Err(HashError::Unsupported);
        }
        self.key = Some(self.child(key)?);
        Ok(())
    }
    fn serialize_value<T: Serialize + ?Sized>(&mut self, value: &T) -> Result<(), HashError> {
        let key = self.key.take().ok_or(HashError::Unsupported)?;
        let value = self.child(value)?;
        let required = (self.pairs.len() as u64 + 1)
            .checked_mul(64)
            .ok_or(HashError::Unsupported)?;
        if required > self.hash.limit {
            return Err(HashError::Limit {
                required,
                limit: self.hash.limit,
            });
        }
        self.pairs
            .try_reserve(1)
            .map_err(|_| HashError::Unsupported)?;
        self.pairs.push((key, value));
        Ok(())
    }
    fn end(mut self) -> Result<(), HashError> {
        if self.key.is_some() {
            return Err(HashError::Unsupported);
        }
        self.pairs.sort_unstable();
        self.hash.prefix(29, self.pairs.len())?;
        for (key, value) in self.pairs {
            self.hash.bytes(&key)?;
            self.hash.bytes(&value)?;
        }
        self.hash.bytes(&[255])
    }
}
