//! 原生模块只接原表面函数值ABI；不接管物理入口、绑定、光照或候选发布。
use super::{super::directory::error, ProgramConsumer};
use crate::canvas_wgpu::CanvasRenderError;
use xor_xsl::native_wgsl::{NativeWgslProgram, SurfaceHostBindings};
pub(super) struct Emitted {
    pub body: String,
    pub bindings: SurfaceHostBindings,
}
mod imports;
mod parameters;
mod texture_operations;

/// 输入导数先沿真实片元取得；作者函数在单程序专用入口中一致调用。
pub(super) fn emit(
    module: &NativeWgslProgram,
    consumer: ProgramConsumer,
    available_texture_mask: u16,
    declarations: &mut String,
    prelude: &mut String,
) -> Result<Emitted, CanvasRenderError> {
    if !module.reflection().resources.is_empty() {
        return Err(error(
            "当前原生表面ABI尚未接通作者资源绑定；不能借固定槽伪造已绑定资源",
        ));
    }
    let host = xor_xsl::native_wgsl::host_interface(module)
        .map_err(|e| error(&format!("Native可信host接口生成失败：{e}")))?;
    let linked = imports::wrappers(module, &host, available_texture_mask)?;
    if declarations
        .len()
        .checked_add(linked.len())
        .is_none_or(|n| n > 1_048_576)
    {
        return Err(error("原生模块与原表面库的联合WGSL源码超额"));
    }
    declarations.push_str(&linked);
    let export = &host.exports;
    let prefix = "ag1_native";
    // 所有值来自同版真实SceneOutput；位置沿当前Renderer frame，不冒充稳定绝对世界坐标。
    // 原normal是未取材质法线贴图的网格着色法线；front处理仍沿原表面输出Owner。
    prelude.push_str(&format!(
        "let {prefix}_input={} (input.uv.xy,input.uv.zw,dpdx(input.uv.xy),dpdy(input.uv.xy),dpdx(input.uv.zw),dpdy(input.uv.zw),input.world_position,dpdx(input.world_position),dpdy(input.world_position),input.normal,input.tangent,scene.shader_frame.x,scene.camera_position.xyz,scene.shader_frame.yzw,scene.camera_position.w>0.5,input.position.xy,scene.viewport_rect.xy,scene.viewport_rect.zw);\n",
        export.input
    ));
    let mut body = format!(
        "let {prefix}_parameters={} (author_material.base_color,author_material.pbr.x,author_material.pbr.y,author_material.emissive.rgb,author_material.emissive.w,author_material.pbr.w,author_material.pbr.z,author_material.named_parameters,author_material.specular.w,author_material.specular.xyz,author_material.optics.x);\nlet {prefix}_result={}({prefix}_input,{prefix}_parameters);\n",
        export.parameters, export.material
    );
    let interface = module.parameter_interface();
    if !interface.declarations().is_empty() {
        let digest = interface.layout_digest();
        let lo = u32::from_le_bytes(digest[..4].try_into().unwrap());
        let hi = u32::from_le_bytes(digest[4..8].try_into().unwrap());
        // 不在作者导数前引入varying控制；调用后才拒绝坏描述，永不把越界零当有效参数。
        body.push_str(&format!("if !xsl_named_valid(author_material.named_parameters,{}u,vec2<u32>({lo}u,{hi}u)){{discard;}}\n",interface.declarations().len()));
    }
    // 沿原有效值合同逐输出检查；一个非法输出不能污染其它输出或另造材质状态。
    for descriptor in super::fields::fields(consumer) {
        let location = descriptor.surface.expect("表面目录");
        let bit = location.connected_bit();
        let result_field = &export.surface_fields[location.location.index];
        let connected = &export.surface_connected;
        super::fields::write_value(
            &mut body,
            descriptor,
            &format!("{prefix}_result.{result_field}"),
            &format!("({prefix}_result.{connected}&{bit}u)!=0u"),
        );
    }
    Ok(Emitted {
        body,
        bindings: host.bindings,
    })
}
