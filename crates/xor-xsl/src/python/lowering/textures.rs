//! 十五固定槽共用原资源导入，源mip和实际驻留转换只由Renderer同纹理Owner完成。
use super::*;
impl Compiler<'_> {
    pub(super) fn texture_intrinsic(
        &self,
        call: &ast::ExprCall,
        ctx: &Context,
        name: &str,
        values: Vec<Value>,
    ) -> Result<Value> {
        let Some((slot, rest)) = values.split_first() else {
            return Err(self.error(call, ctx, "纹理操作需要编译期用途槽"));
        };
        let Ty::Symbol(key) = &slot.ty else {
            return Err(self.error(call, ctx, "纹理用途槽必须是编译期字符串"));
        };
        let slot: crate::MaterialGraphTextureSlot =
            serde_json::from_value(serde_json::Value::String(key.clone()))
                .map_err(|_| self.error(call, ctx, "未知纹理用途槽"))?;
        let slot = slot.ordinal();
        let vector = Ty::Vector(Scalar::F32, 2);
        let coordinate = |value: &Value| {
            self.coerce(call, ctx, value.clone(), &vector)
                .map(|v| v.code)
        };
        let level = |value: &Value| {
            self.coerce(call, ctx, value.clone(), &Ty::Scalar(Scalar::I32))
                .map(|v| v.code)
        };
        let zero = "vec2<f32>(0.0)";
        let (code,ty)=match (name,rest) {
            ("texture",[]) => (format!("xsl_sample_{slot}(input,{zero},{zero},{zero},0u)"),Ty::Vector(Scalar::F32,4)),
            ("texture",[uv]) => {
                let uv=coordinate(uv)?;
                (format!("xsl_sample_{slot}(input,{uv},dpdx({uv}),dpdy({uv}),1u)"),Ty::Vector(Scalar::F32,4))
            }
            ("texture_grad",[uv,dx,dy]) => (format!("xsl_sample_{slot}(input,{},{},{},1u)",coordinate(uv)?,coordinate(dx)?,coordinate(dy)?),Ty::Vector(Scalar::F32,4)),
            ("texture_lod",[lod])|("texture_lod",[_,lod]) => {
                let (uv,custom)=if rest.len()==2{(coordinate(&rest[0])?,1)}else{(zero.into(),0)};
                let lod=self.coerce(call,ctx,lod.clone(),&Ty::Scalar(Scalar::F32))?.code;
                (format!("xsl_sample_lod_{slot}(input,{uv},{lod},{custom}u)"),Ty::Vector(Scalar::F32,4))
            }
            ("texture_load_checked",[coordinate,mip]) => {
                let coordinate=self.coerce(call,ctx,coordinate.clone(),&Ty::Vector(Scalar::I32,2))?.code;
                // 负数与越界均是checked的合法输入，不在编译期阻断正常false结果。
                (format!("xsl_load_checked_{slot}({coordinate},{})",level(mip)?),Ty::TextureLoad)
            }
            ("texture_size",[]) => (format!("xsl_texture_size_{slot}(0i)"),Ty::Vector(Scalar::U32,2)),
            ("texture_size",[mip]) => (format!("xsl_texture_size_{slot}({})",level(mip)?),Ty::Vector(Scalar::U32,2)),
            ("texture_levels",[]) => (format!("xsl_texture_levels_{slot}()"),Ty::Scalar(Scalar::U32)),
            _=>return Err(self.error(call,ctx,"纹理操作实参不匹配；LOD使用槽、可选UV、lod，Load使用槽、ivec2、i32层，Size使用槽及可选i32层")),
        };
        Ok(Value::new(code, ty))
    }
}
