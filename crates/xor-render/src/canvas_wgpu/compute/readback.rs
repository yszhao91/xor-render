use super::{owner::ReadbackData, ComputeError as Error, ComputeReadback, ComputeTicket};
use std::sync::{atomic::Ordering, Arc};
impl ComputeTicket {
    /// 正常Host poll驱动；回调仅写入已预付Vec和目录，不IO、不提交或等待GPU。
    pub fn read_async(
        self,
        completion: impl FnOnce(Result<ComputeReadback, Error>) + wgpu::WasmNotSend + 'static,
    ) {
        let Some(owner) = self.owner else {
            completion(Ok(ComputeReadback {
                executed: false,
                sequence: None,
                buffers: Vec::new(),
                textures: Vec::new(),
            }));
            return;
        };
        if owner.sequence().load(Ordering::Acquire) == 0 {
            completion(Err(Error::NotSubmitted));
            return;
        }
        if let Err(error) = owner.context().ensure_available() {
            completion(Err(Error::DeviceLost(error.to_string())));
            return;
        }
        let Some(staging) = owner.staging() else {
            let context = owner.context().clone();
            xor_gpu::on_queue_work_done(context.queue(), move || {
                if let Err(error) = owner.context().ensure_available() {
                    completion(Err(Error::DeviceLost(error.to_string())));
                    return;
                }
                completion(Ok(ComputeReadback {
                    executed: true,
                    sequence: Some(owner.sequence().load(Ordering::Acquire)),
                    buffers: Vec::new(),
                    textures: Vec::new(),
                }));
            });
            return;
        };
        let buffer = staging.clone();
        buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                if let Err(error) = result {
                    completion(Err(Error::Readback(error.to_string())));
                    return;
                }
                if let Err(error) = owner.context().ensure_available() {
                    owner.staging().unwrap().unmap();
                    completion(Err(Error::DeviceLost(error.to_string())));
                    return;
                }
                let mut data = self.data;
                {
                    let mapped = owner.staging().unwrap().slice(..).get_mapped_range();
                    for read in owner.image_reads() {
                        for y in 0..u64::from(read.extent[1]) * u64::from(read.extent[2]) {
                            let src =
                                read.staging_offset as usize + y as usize * read.pitch as usize;
                            let dst = read.cpu_offset + y as usize * read.row as usize;
                            data[dst..dst + read.row as usize]
                                .copy_from_slice(&mapped[src..src + read.row as usize]);
                        }
                    }
                    for read in owner.buffer_reads() {
                        let start = read.staging_offset as usize;
                        data[read.cpu_offset..read.cpu_offset + read.size as usize]
                            .copy_from_slice(&mapped[start..start + read.size as usize]);
                    }
                }
                owner.staging().unwrap().unmap();
                let data = Arc::new(ReadbackData {
                    bytes: data,
                    _cpu_lease: owner.cpu_lease().cloned(),
                    _extra_cpu_lease: owner.extra_cpu_lease().cloned(),
                });
                let mut buffers = self.outputs;
                for buffer in &mut buffers {
                    buffer.data = Some(data.clone());
                }
                let mut textures = self.texture_outputs;
                for texture in &mut textures {
                    texture.data = Some(data.clone());
                }
                completion(Ok(ComputeReadback {
                    executed: true,
                    sequence: Some(owner.sequence().load(Ordering::Acquire)),
                    buffers,
                    textures,
                }));
            });
    }
}
