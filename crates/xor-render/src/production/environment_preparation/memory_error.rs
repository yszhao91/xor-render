//! HOST账本错误公开分型；当前活owner不足在计划处映射Deferred而非吞掉错误。
use super::{error::EnvironmentPreparationError, memory::HostMemoryError};

pub(super) fn map(error: HostMemoryError) -> EnvironmentPreparationError {
    match error {
        HostMemoryError::CapacityOverflow => EnvironmentPreparationError::CapacityOverflow,
        HostMemoryError::BudgetExceeded {
            requested_bytes,
            reserved_bytes,
            max_bytes,
        } => EnvironmentPreparationError::HostLimit {
            required_bytes: reserved_bytes.saturating_add(requested_bytes),
            limit_bytes: max_bytes,
        },
        HostMemoryError::OwnerLimit => EnvironmentPreparationError::OwnerLimit,
        HostMemoryError::AlreadyManaged => {
            EnvironmentPreparationError::InvalidRequest("HDR源不能重复附加HOST预算owner")
        }
        HostMemoryError::RegistryBusy => {
            EnvironmentPreparationError::InvalidRequest("HDR受管源登记正在被观察，未发布资产")
        }
        HostMemoryError::RegistryClosed => EnvironmentPreparationError::ServiceClosed,
        HostMemoryError::InvalidResize => EnvironmentPreparationError::CapacityOverflow,
    }
}
