//! 一个程序作者载荷对应一个不可变编译结果；旧Graph身份和弱memo保持不变。
use crate::{material_graph::*, native_wgsl};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use xor_base::{XorError, XorResult};

/// 纯程序数据。Native使用显式ABI和原作者字节，不序列化可信Naga IR。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum MaterialProgramArtifact {
    Graph {
        graph: Arc<MaterialGraph>,
    },
    Wgsl {
        abi: String,
        #[serde(deserialize_with = "super::source::bounded")]
        source: Arc<str>,
        interface: Arc<crate::MaterialParameterInterface>,
    },
}

/// 两种语言结果共用程序目录/缓存消费者，Native始终保留原生函数与控制流。
#[derive(Debug, Clone, PartialEq)]
pub enum CompiledMaterialProgram {
    Graph(Arc<CompiledMaterialGraph>),
    Wgsl(Arc<native_wgsl::NativeWgslProgram>),
}

/// 只编译同一纯程序载荷；Native仅接当前ABI及无任意资源默认配置。
pub fn compile_material_program(
    artifact: &MaterialProgramArtifact,
    filename: &str,
) -> XorResult<Arc<CompiledMaterialProgram>> {
    Ok(Arc::new(match artifact {
        MaterialProgramArtifact::Graph { graph } => {
            CompiledMaterialProgram::Graph(shared_material_graph_program(graph.clone())?)
        }
        MaterialProgramArtifact::Wgsl {
            abi,
            source,
            interface,
        } => {
            if abi != native_wgsl::ABI_VERSION && abi != native_wgsl::MASK_ABI_VERSION {
                return Err(XorError::message(format!(
                    "不支持原生材质ABI {abi}，要求{}（无Mask）或{}（有Mask）",
                    native_wgsl::ABI_VERSION,
                    native_wgsl::MASK_ABI_VERSION
                )));
            }
            let program = native_wgsl::compile(
                source,
                filename,
                &native_wgsl::NativeWgslOptions {
                    interface: interface.clone(),
                    ..Default::default()
                },
            )
            .map_err(|error| XorError::message(error.to_string()))?;
            let expected = native_wgsl::artifact_abi_version(&program);
            if abi != expected {
                return Err(XorError::message(format!(
                    "原生材质ABI {abi}与实际Mask根不一致，要求{expected}"
                )));
            }
            CompiledMaterialProgram::Wgsl(program)
        }
    }))
}

impl CompiledMaterialProgram {
    /// Graph无命名接口；XSL/Native借同一不可变目录，不建立第二程序所有者。
    pub fn parameter_interface(&self) -> Option<&crate::MaterialParameterInterface> {
        match self {
            Self::Graph(_) => None,
            Self::Wgsl(program) => Some(program.parameter_interface()),
        }
    }
    /// 旧图接入公共程序目录时只共享Arc，不重新编译。
    pub fn from_graph(graph: Arc<CompiledMaterialGraph>) -> Arc<Self> {
        Arc::new(Self::Graph(graph))
    }
    /// Graph保持原执行摘要；Native摘要包含其编译器/ABI/实际作者字节。
    pub fn digest(&self) -> [u8; 32] {
        match self {
            Self::Graph(graph) => graph.digest(),
            Self::Wgsl(program) => program.digest(),
        }
    }
    /// 只有真实Graph才提供节点指令，不能向Native伪造空Graph。
    pub fn as_graph(&self) -> Option<&CompiledMaterialGraph> {
        match self {
            Self::Graph(graph) => Some(graph),
            Self::Wgsl(_) => None,
        }
    }
    /// 借用已验证的原生模块与发射接口。
    pub fn as_wgsl(&self) -> Option<&native_wgsl::NativeWgslProgram> {
        match self {
            Self::Wgsl(program) => Some(program),
            Self::Graph(_) => None,
        }
    }
    /// 只报告程序实际UV1输入需求；纹理槽选择UV1仍由原材质资源合同判断。
    pub fn uses_uv1(&self) -> bool {
        match self {
            Self::Graph(graph) => graph.uses_uv1(),
            Self::Wgsl(program) => program.reflection().uses_uv1,
        }
    }
    /// 只报告真实输入来源的时间读取；旧Graph无时间入口，不猜测源码文本或全局类型。
    pub fn uses_time_seconds(&self) -> bool {
        match self {
            Self::Graph(_) => false,
            Self::Wgsl(program) => program.reflection().uses_time_seconds,
        }
    }
    /// 所有语言共用原十五材质槽序号；这里只报告程序需求，不代表GPU已绑定。
    pub fn texture_mask(&self) -> u16 {
        match self {
            Self::Graph(graph) => graph.texture_mask(),
            Self::Wgsl(program) => program.reflection().texture_mask,
        }
    }
    /// 原生导数要求uniform调用；扩展采样还要求Main/Surface同一实际资源族。
    pub fn requires_specialization(&self) -> bool {
        self.texture_mask() & !31 != 0
            || self
                .as_wgsl()
                .is_some_and(|program| program.reflection().has_derivatives)
    }
    /// 源/IR/发射目录的逻辑收费，非RSS、显存或动态Shader成本。
    pub fn logical_bytes(&self) -> u64 {
        match self {
            Self::Graph(graph) => graph.logical_bytes(),
            Self::Wgsl(program) => program.logical_bytes(),
        }
    }
    /// 返回可重验的作者程序数据；Graph只克隆原作者Arc。
    pub fn artifact(&self) -> MaterialProgramArtifact {
        match self {
            Self::Graph(graph) => MaterialProgramArtifact::Graph {
                graph: graph.author_graph().clone(),
            },
            Self::Wgsl(program) => MaterialProgramArtifact::Wgsl {
                abi: native_wgsl::artifact_abi_version(program).into(),
                source: program.author_source_arc(),
                interface: program.interface_arc(),
            },
        }
    }
    /// Ready来源配对：Graph按原作者Arc身份；Native按ABI及实际作者字节。
    pub fn matches_artifact(&self, artifact: &MaterialProgramArtifact) -> bool {
        match (self, artifact) {
            (Self::Graph(program), MaterialProgramArtifact::Graph { graph }) => {
                Arc::ptr_eq(program.author_graph(), graph)
            }
            (
                Self::Wgsl(program),
                MaterialProgramArtifact::Wgsl {
                    abi,
                    source,
                    interface,
                },
            ) => {
                abi == native_wgsl::artifact_abi_version(program)
                    && program.author_source() == source.as_ref()
                    && program.parameter_interface() == interface.as_ref()
            }
            _ => false,
        }
    }
}
