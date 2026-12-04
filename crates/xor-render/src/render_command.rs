//! 渲染命令编码器
//!
//! 用于记录和编码GPU渲染命令

use crate::BufferHandle;

/// 管线状态ID
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PipelineStateId(u64);

impl PipelineStateId {
    /// 创建新的管线状态ID
    pub fn new(id: u64) -> Self {
        Self(id)
    }

    /// 获取ID值
    pub fn id(&self) -> u64 {
        self.0
    }
}

/// 渲染命令类型
#[derive(Debug, Clone)]
pub enum RenderCommand {
    /// 设置渲染管线
    SetPipeline(PipelineStateId),
    /// 设置顶点缓冲
    SetVertexBuffer {
        slot: u32,
        buffer: BufferHandle,
        offset: u64,
    },
    /// 设置索引缓冲
    SetIndexBuffer {
        buffer: BufferHandle,
        offset: u64,
        format: IndexFormat,
    },
    /// 设置绑定组
    SetBindGroup { index: u32, bind_group_id: u64 },
    /// 绘制
    Draw {
        vertex_count: u32,
        instance_count: u32,
        first_vertex: u32,
        first_instance: u32,
    },
    /// 索引绘制
    DrawIndexed {
        index_count: u32,
        instance_count: u32,
        first_index: u32,
        base_vertex: i32,
        first_instance: u32,
    },
    /// 设置视口
    SetViewport {
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        min_depth: f32,
        max_depth: f32,
    },
    /// 设置裁剪矩形
    SetScissor {
        x: u32,
        y: u32,
        width: u32,
        height: u32,
    },
}

/// 索引格式
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IndexFormat {
    /// 16位无符号整数
    Uint16,
    /// 32位无符号整数
    Uint32,
}

/// 渲染命令编码器
pub struct RenderCommandEncoder {
    /// 命令列表
    commands: Vec<RenderCommand>,
    /// 当前管线状态
    current_pipeline: Option<PipelineStateId>,
    /// 是否已开始记录
    recording: bool,
}

impl RenderCommandEncoder {
    /// 创建新的命令编码器
    pub fn new() -> Self {
        Self {
            commands: Vec::new(),
            current_pipeline: None,
            recording: false,
        }
    }

    /// 开始记录命令
    pub fn begin(&mut self) {
        self.commands.clear();
        self.current_pipeline = None;
        self.recording = true;
    }

    /// 结束记录命令
    pub fn end(&mut self) -> Vec<RenderCommand> {
        self.recording = false;
        std::mem::take(&mut self.commands)
    }

    /// 设置渲染管线
    pub fn set_pipeline(&mut self, pipeline: PipelineStateId) {
        if self.recording {
            self.current_pipeline = Some(pipeline);
            self.commands.push(RenderCommand::SetPipeline(pipeline));
        }
    }

    /// 设置顶点缓冲
    pub fn set_vertex_buffer(&mut self, slot: u32, buffer: BufferHandle, offset: u64) {
        if self.recording {
            self.commands.push(RenderCommand::SetVertexBuffer {
                slot,
                buffer,
                offset,
            });
        }
    }

    /// 设置索引缓冲
    pub fn set_index_buffer(&mut self, buffer: BufferHandle, offset: u64, format: IndexFormat) {
        if self.recording {
            self.commands.push(RenderCommand::SetIndexBuffer {
                buffer,
                offset,
                format,
            });
        }
    }

    /// 设置绑定组
    pub fn set_bind_group(&mut self, index: u32, bind_group_id: u64) {
        if self.recording {
            self.commands.push(RenderCommand::SetBindGroup {
                index,
                bind_group_id,
            });
        }
    }

    /// 绘制
    pub fn draw(
        &mut self,
        vertex_count: u32,
        instance_count: u32,
        first_vertex: u32,
        first_instance: u32,
    ) {
        if self.recording {
            self.commands.push(RenderCommand::Draw {
                vertex_count,
                instance_count,
                first_vertex,
                first_instance,
            });
        }
    }

    /// 索引绘制
    pub fn draw_indexed(
        &mut self,
        index_count: u32,
        instance_count: u32,
        first_index: u32,
        base_vertex: i32,
        first_instance: u32,
    ) {
        if self.recording {
            self.commands.push(RenderCommand::DrawIndexed {
                index_count,
                instance_count,
                first_index,
                base_vertex,
                first_instance,
            });
        }
    }

    /// 设置视口
    pub fn set_viewport(
        &mut self,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        min_depth: f32,
        max_depth: f32,
    ) {
        if self.recording {
            self.commands.push(RenderCommand::SetViewport {
                x,
                y,
                width,
                height,
                min_depth,
                max_depth,
            });
        }
    }

    /// 设置裁剪矩形
    pub fn set_scissor(&mut self, x: u32, y: u32, width: u32, height: u32) {
        if self.recording {
            self.commands.push(RenderCommand::SetScissor {
                x,
                y,
                width,
                height,
            });
        }
    }

    /// 获取当前管线状态
    pub fn current_pipeline(&self) -> Option<PipelineStateId> {
        self.current_pipeline
    }

    /// 获取命令数量
    pub fn command_count(&self) -> usize {
        self.commands.len()
    }

    /// 检查是否正在记录
    pub fn is_recording(&self) -> bool {
        self.recording
    }

    /// 清空命令
    pub fn clear(&mut self) {
        self.commands.clear();
        self.current_pipeline = None;
    }
}

impl Default for RenderCommandEncoder {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests;
