//! 所有captured来源与已留buffer/geometry的联合冷准入。
use super::*;
impl CapturedSource {
    pub fn captured_bytes(&self) -> u64 {
        self.bytes
    }
    pub(super) fn remaining(&self) -> u64 {
        self.limits.max_source_bytes.saturating_sub(self.bytes).min(
            self.limits
                .max_working_bytes
                .saturating_sub(self.bytes)
                .saturating_sub(self.extra_live),
        )
    }
    pub(super) fn charge(&mut self, count: u64) -> XorResult<()> {
        self.bytes = self.bytes.checked_add(count).ok_or_else(budget_error)?;
        if self.bytes > self.limits.max_source_bytes
            || self
                .bytes
                .checked_add(self.extra_live)
                .ok_or_else(budget_error)?
                > self.limits.max_working_bytes
        {
            return Err(budget_error());
        }
        Ok(())
    }
    pub(in crate::importers::model_importer) fn retain(&mut self, bytes: u64) -> XorResult<()> {
        self.check_temp(bytes)?;
        self.extra_live = self
            .extra_live
            .checked_add(bytes)
            .ok_or_else(budget_error)?;
        Ok(())
    }
    pub(in crate::importers::model_importer) fn check_temp(&self, bytes: u64) -> XorResult<()> {
        if self
            .bytes
            .checked_add(self.extra_live)
            .and_then(|n| n.checked_add(bytes))
            .ok_or_else(budget_error)?
            > self.limits.max_working_bytes
        {
            return Err(budget_error());
        }
        Ok(())
    }
}
