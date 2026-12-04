//! 临时工作预留仅在worker真实释放临时对象后收敛；未完成/取消不虚报退款。
use super::memory::{HostLease, HostMemory, HostMemoryError};

#[derive(Debug)]
pub(in crate::production) struct HostReservation {
    account: HostMemory,
    bytes: u64,
}
impl HostReservation {
    pub(super) fn new(account: HostMemory, bytes: u64) -> Self {
        Self { account, bytes }
    }
    pub(in crate::production) fn bytes(&self) -> u64 {
        self.bytes
    }
    pub(in crate::production) fn grow_to(&mut self, total: u64) -> Result<(), HostMemoryError> {
        let additional = total
            .checked_sub(self.bytes)
            .ok_or(HostMemoryError::InvalidResize)?;
        self.account.charge(additional)?;
        self.bytes = total;
        Ok(())
    }
    pub(in crate::production) fn shrink_to(&mut self, total: u64) -> Result<(), HostMemoryError> {
        let released = self
            .bytes
            .checked_sub(total)
            .ok_or(HostMemoryError::InvalidResize)?;
        self.account.release(released);
        self.bytes = total;
        Ok(())
    }
    pub(in crate::production) fn into_lease(mut self) -> HostLease {
        let bytes = std::mem::take(&mut self.bytes);
        HostLease::new(self.account.clone(), bytes)
    }
}
impl Drop for HostReservation {
    fn drop(&mut self) {
        self.account.release(self.bytes);
    }
}
