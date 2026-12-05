//! 公共Canvas错误中文格式化；实现与错误数据定义分离。
use super::CanvasRenderError;

impl std::fmt::Display for CanvasRenderError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnsupportedNativePrimitive { feature } => {
                write!(formatter, "原生图元组合尚未支持: {feature}")
            }
            Self::ScenePreparationPending => formatter.write_str("场景CPU几何正在后台准备"),
            Self::SceneCpuPreparationCancelled => formatter.write_str("场景CPU准备已取消"),
            Self::SceneCpuPreparationInvalid { reason } => {
                write!(formatter, "场景CPU候选无效：{reason}")
            }
            Self::InvalidSimulationTime => {
                formatter.write_str("模拟时间必须非负且能表示为有限GPU f32秒")
            }
            Self::InvalidParticleEmitter { emitter_id, reason } => {
                write!(formatter, "Canvas 粒子 {emitter_id}：{reason}")
            }
            Self::InvalidLightmap { reason } => write!(formatter, "静态光照来源非法：{reason}"),
            Self::InvalidSpatialMaintenance { reason } => {
                write!(formatter, "空间维护预设非法：{reason}")
            }
            Self::GpuDeviceLost(info) => write!(formatter, "Canvas GPU设备失效：{info}"),
            Self::SceneProgramBudgetExceeded {
                prepared_pipelines,
                requested_pipelines,
                max_pipelines,
            } => {
                write!(
                    formatter,
                    "Canvas惰性程序额度不足：现有{prepared_pipelines}，新增{requested_pipelines}，上限{max_pipelines}"
                )
            }
            Self::ProgramPreparationFailed { stage, reason } => {
                write!(
                    formatter,
                    "Canvas程序准备失败（{stage}），保留旧场景与程序：{reason}"
                )
            }
            Self::InvalidSpecularAa { field, reason } => {
                write!(formatter, "Canvas几何高光参数 {field} 无效：{reason}")
            }
            Self::InvalidShadowCascades { field, reason } => {
                write!(formatter, "Canvas级联阴影参数 {field} 无效：{reason}")
            }
            Self::UnsupportedShadowCascades {
                limit,
                required,
                available,
            } => {
                write!(
                    formatter,
                    "Canvas级联阴影超出设备限制 {limit}：需要{required}，获准{available}"
                )
            }
            Self::FormatMismatch => formatter.write_str("Canvas 帧目标格式与渲染管线不一致"),
            Self::SampleCountMismatch => formatter.write_str("Canvas 帧目标采样数与渲染管线不一致"),
            Self::GpuContextRequired => formatter.write_str("Canvas需要真实共享GPU设备域入口"),
            Self::GpuContextMismatch => formatter.write_str("Canvas帧GPU设备域与渲染器不一致"),
            Self::TrackedGpuFrameRequired => {
                formatter.write_str("Canvas运动输出需要同Context工厂共同帧")
            }
            Self::GpuFrameRegistrationFailed { reason } => {
                write!(formatter, "Canvas共同帧登记失败：{reason}")
            }
            Self::UnsupportedMotionVectors {
                limit,
                required,
                available,
            } => write!(
                formatter,
                "Canvas运动输出需要{limit}至少{required}，实际请求设备为{available}"
            ),
            Self::UnsupportedCanvasOutput { reason } => {
                write!(formatter, "Canvas宿主输出不获设备授权：{reason}")
            }
            Self::InvalidCanvasView { view_id, reason } => {
                write!(formatter, "Canvas视图 {view_id} 无效：{reason}")
            }
            Self::InvalidWorldCoordinates { reason } => {
                write!(formatter, "Canvas世界坐标准入失败：{reason}")
            }
            Self::UnsupportedSceneMsaa { reason } => {
                write!(formatter, "Canvas设备不支持场景4×MSAA：{reason}")
            }
            Self::UnsupportedSceneVertexLayout {
                limit,
                required,
                available,
            } => write!(
                formatter,
                "Canvas场景顶点布局超出设备限制 {limit}：需要{required}，实际获准{available}"
            ),
            Self::InvalidFrameTargetExtent {
                width,
                height,
                shadow_resolution,
                max_dimension,
            } => write!(
                formatter,
                "Canvas 帧附件尺寸 {width}×{height}、阴影 {shadow_resolution} 不满足设备D2上限 {max_dimension}"
            ),
            Self::FrameTargetCapacityOverflow => {
                formatter.write_str("Canvas 帧附件逻辑容量计算溢出")
            }
            Self::TextureResourceCapacityOverflow => {
                formatter.write_str("Canvas 常驻材质纹理逻辑容量计算溢出")
            }
            Self::InvalidTextureResidency {
                texture_key,
                reason,
            } => {
                write!(
                    formatter,
                    "Canvas纹理 {texture_key} 驻留质量请求无效：{reason}"
                )
            }
            Self::InvalidTextureEncoding {
                texture_key,
                reason,
            } => {
                write!(
                    formatter,
                    "Canvas纹理 {texture_key} 编码请求被拒绝：{reason}"
                )
            }
            Self::InvalidTextureMipProvenance {
                texture_key,
                reason,
            } => {
                write!(
                    formatter,
                    "Canvas纹理 {texture_key} mip来源或用途被拒绝：{reason}"
                )
            }
            Self::UnsupportedMaterialSampling {
                limit,
                required,
                available,
            } => {
                write!(
                    formatter,
                    "Canvas材质采样超出设备限制 {limit}：需要{required}，实际获准{available}"
                )
            }
            Self::UnsupportedTemporalAa {
                limit,
                required,
                available,
            } => {
                write!(
                    formatter,
                    "Canvas时域抗锯齿超出设备限制 {limit}：需要{required}，实际获准{available}"
                )
            }
            Self::SceneIdentityScopeExhausted => {
                formatter.write_str("Canvas 场景身份命名域已耗尽，无法创建新的恢复版本")
            }
            Self::SceneOcclusionRevisionExhausted => {
                formatter.write_str("Canvas 遮挡producer场景目录版本已耗尽")
            }
            Self::InvalidSceneOcclusion { reason } => {
                write!(formatter, "Canvas 遮挡producer输入无效：{reason}")
            }
            Self::OcclusionResourceCapacityOverflow => {
                formatter.write_str("Canvas 遮挡producer容量计算溢出")
            }
            Self::InvalidEnvironment { reason } => {
                write!(formatter, "Canvas 照明环境无效：{reason}")
            }
            Self::MissingEnvironmentAsset { namespace, key } => {
                write!(formatter, "Canvas 照明环境源不存在：{namespace}/{key}")
            }
            Self::EnvironmentIdentityCollision => {
                formatter.write_str("Canvas 同环境身份/修订对应不同内容")
            }
            Self::UnsupportedGpuEnvironment { reason } => {
                write!(formatter, "Canvas 设备不支持请求的照明环境：{reason}")
            }
            Self::EnvironmentCapacityOverflow => formatter.write_str("Canvas 照明环境容量计算溢出"),
            Self::EnvironmentWorkBudgetExceeded { required, max } => {
                write!(
                    formatter,
                    "Canvas 环境生成需要{required}次评估，超过上限{max}"
                )
            }
            Self::UploadBudgetExceeded {
                requested_bytes,
                reserved_bytes,
                max_bytes,
            } => write!(
                formatter,
                "Canvas 帧上传需要 {requested_bytes} 字节暂存，已保留 {reserved_bytes} 字节，预算 {max_bytes} 字节"
            ),
            Self::UploadPollingFailed(reason) => {
                write!(formatter, "Canvas 上传完成轮询失败：{reason}")
            }
            Self::UploadFrameLimitExceeded { max_frames } => {
                write!(
                    formatter,
                    "Canvas 未完成上传帧数达到上限 {max_frames}，需要完成或丢弃已有帧后重试"
                )
            }
            Self::GpuResourceBudgetExceeded {
                resource,
                requested_bytes,
                reserved_bytes,
                max_bytes,
            } => write!(
                formatter,
                "Canvas {resource}新增需要 {requested_bytes} 字节，存活版本已计费 {reserved_bytes} 字节，逻辑预算 {max_bytes} 字节"
            ),
            Self::InvalidSceneMaterial { reason } => write!(formatter, "Canvas 材质无效：{reason}"),
            Self::InvalidSceneLight { reason } => write!(formatter, "Canvas 灯光无效：{reason}"),
            Self::InvalidSceneInstance { object_id, reason } => {
                write!(formatter, "Canvas 对象 {object_id} 无效：{reason}")
            }
            Self::SceneBufferCapacityExceeded {
                resource,
                required_bytes,
                max_bytes,
            } => write!(
                formatter,
                "Canvas 场景{resource}需要 {required_bytes} 字节，超过该资源容量上限 {max_bytes} 字节"
            ),
        }
    }
}

impl std::error::Error for CanvasRenderError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::GpuDeviceLost(info) => Some(info),
            _ => None,
        }
    }
}
