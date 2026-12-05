//! 编码/完成/丢弃的寿命合同；最后一个编码读者释放后才请求暂存映射。

use super::*;

impl Drop for RetiredChunk {
    fn drop(&mut self) {
        let Some(chunk) = self.chunk.take() else {
            return;
        };
        let sender = self.sender.clone();
        // 所有依赖此块的完成 guard 已释放；此时映射不会早于尚未提交的复制。
        chunk
            .buffer
            .clone()
            .map_async(wgpu::MapMode::Write, .., move |result| {
                if result.is_ok() {
                    let _ = sender.send(chunk);
                }
            });
    }
}

impl Drop for CompletionGuard {
    fn drop(&mut self) {
        let _ = self
            .frame
            .state
            .compare_exchange(0, 2, Ordering::Release, Ordering::Relaxed);
    }
}

impl FrameUploads<'_> {
    /// 同队列按编码顺序提交；重放尚未完成的补丁，使后续帧不依赖先前帧被提交。
    /// 只编码 GPU 复制，不二次复制 CPU 字节；代价由重放诊断独立报告。
    pub(in crate::canvas_wgpu) fn replay_pending(&mut self, encoder: &mut wgpu::CommandEncoder) {
        self.dependencies = self
            .pool
            .pending
            .iter()
            .map(|pending| pending.frame.clone())
            .collect();
        for frame in &self.dependencies {
            for transfer in &frame.transfers {
                match transfer {
                    UploadTransfer::Copy(copy) => {
                        encoder.copy_buffer_to_buffer(
                            &copy.source,
                            copy.source_offset,
                            &copy.target,
                            copy.target_offset,
                            copy.size,
                        );
                        self.replayed_bytes += copy.size;
                        self.replayed_commands += 1;
                    }
                    UploadTransfer::Scatter(scatter) => {
                        scatter.encode(encoder);
                        self.replayed_scatter_dispatches += 1;
                    }
                    UploadTransfer::Texture(copy) => {
                        copy.encode(encoder);
                        self.replayed_bytes += copy.bytes;
                        self.replayed_commands += 1;
                    }
                }
            }
        }
    }

    /// GPU 到 GPU 的扩容复制也进入日志，不能仅保存 CPU 参数补丁。
    pub(in crate::canvas_wgpu) fn copy_buffer(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        source: &wgpu::Buffer,
        source_offset: u64,
        target: &wgpu::Buffer,
        target_offset: u64,
        size: u64,
    ) {
        encoder.copy_buffer_to_buffer(source, source_offset, target, target_offset, size);
        self.transfers.push(UploadTransfer::Copy(BufferCopy {
            named_parameters: false,
            target_lease: None,
            source: source.clone(),
            source_offset,
            target: target.clone(),
            target_offset,
            size,
            receipt: None,
        }));
    }

    pub(in crate::canvas_wgpu) fn finish(&mut self, encoder: &mut wgpu::CommandEncoder) {
        let mut chunks = Vec::new();
        for (chunk, used) in self.chunks.drain(..) {
            if used == 0 {
                let mut chunk = chunk;
                chunk.idle_since = web_time::Instant::now();
                self.pool.free.push(chunk);
                continue;
            }
            chunk.buffer.unmap();
            chunks.push(RetiredChunk {
                chunk: Some(chunk),
                sender: self.pool.sender.clone(),
            });
        }
        let patch = self.patch.take().and_then(|(chunk, used)| {
            if used == 0 {
                let mut chunk = chunk;
                chunk.idle_since = web_time::Instant::now();
                self.pool.free_patch.push(chunk);
                None
            } else {
                Some(RetiredPatch::new(chunk, self.pool.patch_sender.clone()))
            }
        });
        // 清空非拥有键后才移交凭证；早退及第二次 finish 也不能留旧索引。
        let lease_set::LeaseBatch {
            copies,
            reads,
            cache,
        } = self.leases.take_for_finish();
        self.pool.lease_index_cache = cache;
        if self.transfers.is_empty()
            && self.dependencies.is_empty()
            && copies.is_empty()
            && reads.is_empty()
            && self.author_programs.is_empty()
            && self.environment_programs.is_empty()
        {
            return;
        }
        let frame = Arc::new(EncodedUploads {
            state: AtomicU8::new(0),
            transfers: std::mem::take(&mut self.transfers),
            _resource_leases: copies,
            _chunks: chunks,
            _patch: patch,
        });
        let read_resources = Arc::new(reads);
        let author_programs = Arc::new(std::mem::take(&mut self.author_programs));
        let environment_programs = Arc::new(std::mem::take(&mut self.environment_programs));
        let guard = CompletionGuard {
            _environment_programs: environment_programs.clone(),
            _author_programs: author_programs.clone(),
            frame: frame.clone(),
            _dependencies: std::mem::take(&mut self.dependencies),
            _read_resources: read_resources.clone(),
        };
        xor_gpu::on_encoder_work_done(encoder, move || {
            // 本命令确实执行自己的 Copy 和全部重放依赖；原 callback 取消也能完成旧票据。
            guard.frame.complete_copy_receipts();
            for dependency in &guard._dependencies {
                dependency.complete_copy_receipts();
            }
            guard.frame.state.store(1, Ordering::Release);
            // 显式 drop 确保闭包捕获完整 guard，保留其依赖与取消析构合同。
            drop(guard);
        });
        self.pool.pending.push(PendingUploads {
            _environment_programs: environment_programs,
            frame,
            _read_resources: read_resources,
            _author_programs: author_programs,
        });
    }
}
