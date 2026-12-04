//! 原始及任意真实重放提交共享逐片事实；事实不拥有 GPU 或预算凭证。
use super::super::{BufferCopy, EncodedUploads, UploadTransfer, texture::TextureCopy};
use std::{
    ops::Range,
    sync::{
        Arc,
        atomic::{AtomicU8, Ordering},
    },
};

const PENDING: u8 = 0;
const COMPLETED: u8 = 1;
const RETIRED_UNCOMPLETED: u8 = 2;

/// 一般 Copy 不创建票据；只有明确环境来源和参数复制进入此分类。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::canvas_wgpu) enum CopyDomain {
    EnvironmentSource,
    EnvironmentParameters,
    /// 自动材质驻留复制；逐片费用/完成仍借唯一journal。
    MaterialTexture,
    /// 外部静态GI复制，不计自动候选流送/环境Cook来源额度。
    LightmapTexture,
}

#[derive(Debug)]
struct FragmentFact {
    domain: CopyDomain,
    bytes: u64,
    // 来源为 whole image 紧密字节区间；参数为目标 Buffer 的字节区间。
    range: Range<u64>,
    state: AtomicU8,
}

/// 精确对应一个实际 transfer；跨原始/重放 callback 的完成发布幂等。
#[derive(Clone, Debug)]
pub(in crate::canvas_wgpu) struct CopyFragmentReceipt(Arc<FragmentFact>);

impl CopyFragmentReceipt {
    pub(in crate::canvas_wgpu::uploads) fn new(
        domain: CopyDomain,
        bytes: u64,
        range: Range<u64>,
    ) -> Self {
        Self(Arc::new(FragmentFact {
            domain,
            bytes,
            range,
            state: AtomicU8::new(PENDING),
        }))
    }

    pub(in crate::canvas_wgpu::uploads) fn domain(&self) -> CopyDomain {
        self.0.domain
    }

    pub(in crate::canvas_wgpu::uploads) fn bytes(&self) -> u64 {
        self.0.bytes
    }

    pub(in crate::canvas_wgpu::uploads) fn completed(&self) {
        // 仍存在 callback 的真实 journal 不可能已经最后退役；重复完成只置同一事实。
        self.0.state.store(COMPLETED, Ordering::Release);
    }

    pub(in crate::canvas_wgpu::uploads) fn retired_uncompleted(&self) {
        let _ = self.0.state.compare_exchange(
            PENDING,
            RETIRED_UNCOMPLETED,
            Ordering::Release,
            Ordering::Relaxed,
        );
    }
}

/// 封存一次逻辑 Copy 的完整实际片段；不能以首片或整上传 prefix 代替全覆盖。
#[derive(Clone, Debug)]
pub(in crate::canvas_wgpu) struct ReplayableCopyReceipt(Arc<[CopyFragmentReceipt]>);

impl ReplayableCopyReceipt {
    pub(in crate::canvas_wgpu::uploads) fn seal(
        domain: CopyDomain,
        expected: Range<u64>,
        fragments: Vec<CopyFragmentReceipt>,
    ) -> Self {
        assert!(expected.start < expected.end && !fragments.is_empty());
        let mut next = expected.start;
        for fragment in &fragments {
            assert_eq!(fragment.0.domain, domain);
            assert_eq!(fragment.0.range.start, next);
            assert!(fragment.0.range.end > next && fragment.0.bytes > 0);
            next = fragment.0.range.end;
        }
        assert_eq!(next, expected.end);
        Self(fragments.into())
    }

    /// 仅真实 submit completion 可以建立完整 Copy proof。
    pub(in crate::canvas_wgpu) fn is_completed(&self) -> bool {
        !self.0.is_empty()
            && self
                .0
                .iter()
                .all(|fragment| fragment.0.state.load(Ordering::Acquire) == COMPLETED)
    }

    /// 所有能携带某片的 journal 已退役而该片未完成，下一获准帧可重试原 range。
    /// 单个原 encoder 取消时，其 journal/其它 replay guard 仍活便不会返回 true。
    pub(in crate::canvas_wgpu) fn is_cancelled_or_idle(&self) -> bool {
        self.0.is_empty()
            || self
                .0
                .iter()
                .any(|fragment| fragment.0.state.load(Ordering::Acquire) == RETIRED_UNCOMPLETED)
    }
}

impl UploadTransfer {
    pub(in crate::canvas_wgpu::uploads) fn receipt(&self) -> Option<&CopyFragmentReceipt> {
        match self {
            Self::Copy(copy) => copy.receipt.as_ref(),
            Self::Texture(copy) => copy.receipt.as_ref(),
            Self::Scatter(_) => None,
        }
    }
}

impl EncodedUploads {
    pub(in crate::canvas_wgpu::uploads) fn complete_copy_receipts(&self) {
        for transfer in &self.transfers {
            if let Some(receipt) = transfer.receipt() {
                receipt.completed();
            }
        }
    }
}

impl Drop for BufferCopy {
    fn drop(&mut self) {
        if let Some(receipt) = &self.receipt {
            receipt.retired_uncompleted();
        }
    }
}

impl Drop for TextureCopy {
    fn drop(&mut self) {
        // 实际 transfer 随 journal 最后 owner 退役；finish 前早退也不能遗留永远 Pending。
        // pool prefix 清理时宿主/replay guard 仍持 Arc，尚不会析构这个 transfer。
        if let Some(receipt) = &self.receipt {
            receipt.retired_uncompleted();
        }
    }
}
