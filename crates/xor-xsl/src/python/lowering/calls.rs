//! 用户/标准函数同一类型实例化；内建只描述GPU语义，不执行宿主函数。
use super::*;
mod abstract_float;
mod bitcast;
impl Compiler<'_> {
    pub(super) fn call(&mut self, call: &ast::ExprCall, ctx: &mut Context) -> Result<Value> {
        if matches!(call.func.as_ref(), ast::Expr::Subscript(_)) {
            let result = self.generic_bitcast(call, ctx)?;
            return self.finish_call(call, ctx, result);
        }
        let ast::Expr::Name(n) = call.func.as_ref() else {
            return Err(self.error(call, ctx, "调用须使用命名着色函数"));
        };
        let name = n.id.as_str();
        if self.target == LoweringTarget::Surface
            && (name == "material_mask" || self.mask_context && name == "material")
        {
            return Err(self.error(
                call,
                ctx,
                "material与material_mask是独立作者根，不能互相调用",
            ));
        }
        if self.mask_context
            && !self.functions.contains_key(name)
            && matches!(
                name,
                "surface"
                    | "param"
                    | "texture"
                    | "texture_grad"
                    | "texture_lod"
                    | "texture_load_checked"
                    | "texture_size"
                    | "texture_levels"
                    | "world_position"
                    | "normal_world"
                    | "tangent_world"
                    | "time_seconds"
                    | "camera_position"
                    | "camera_forward"
                    | "is_orthographic"
                    | "fragment_position"
                    | "viewport_origin"
                    | "viewport_size"
                    | "dpdx"
                    | "dpdy"
                    | "fwidth"
            )
        {
            return Err(self.error(
                call,
                ctx,
                "作者遮罩首域仅支持UV0和纯数学，不读取表面/帧/资源上下文",
            ));
        }
        if name == "abstract_float" && !self.functions.contains_key(name) {
            return self.abstract_float_literal(call, ctx);
        }
        if name == "enable" && !self.functions.contains_key(name) {
            return Err(self.error(call, ctx, "enable仅用于Module顶部扩展声明"));
        }
        if name == "bitcast" && !self.functions.contains_key(name) {
            return Err(self.error(call, ctx, "bitcast使用显式泛型：bitcast[目标类型](值)"));
        }
        if !self.functions.contains_key(name)
            && let Some(value) = self.memory_call(call, ctx, name)?
        {
            return Ok(value);
        }
        if !self.functions.contains_key(name)
            && let Some(value) = self.module_resource_call(call, ctx, name)?
        {
            return Ok(value);
        }
        if self.target == LoweringTarget::Module && self.entries.contains_key(name) {
            return Err(self.error(call, ctx, "阶段入口不能作为普通函数调用"));
        }
        if matches!(
            name,
            "workgroup_barrier" | "storage_barrier" | "texture_barrier" | "discard"
        ) {
            if self.target != LoweringTarget::Module
                || ctx.constant
                || !call.args.is_empty()
                || !call.keywords.is_empty()
            {
                return Err(self.error(call, ctx, format!("{name}只用于Module运行时无参语句")));
            }
            self.emit(
                ctx,
                call,
                match name {
                    "workgroup_barrier" => "workgroupBarrier();",
                    "storage_barrier" => "storageBarrier();",
                    "texture_barrier" => "textureBarrier();",
                    _ => "discard;",
                },
            );
            return Ok(Value::new("", Ty::Void));
        }
        if self.target == LoweringTarget::Module
            && matches!(
                name,
                "surface"
                    | "parameter"
                    | "param"
                    | "uv"
                    | "texture"
                    | "texture_grad"
                    | "texture_lod"
                    | "texture_load_checked"
                    | "texture_size"
                    | "texture_levels"
                    | "world_position"
                    | "normal_world"
                    | "tangent_world"
                    | "time_seconds"
                    | "camera_position"
                    | "camera_forward"
                    | "is_orthographic"
                    | "fragment_position"
                    | "viewport_origin"
                    | "viewport_size"
            )
        {
            return Err(self.error(
                call,
                ctx,
                "此内建属于Surface适配；通用Module显式声明资源/入口上下文",
            ));
        }
        if name == "parameter" {
            return Err(self.error(call, ctx, "parameter只允许在模块赋值中声明"));
        }
        if name == "surface" {
            if ctx.constant {
                return Err(self.error(call, ctx, "定义期常量不能构造运行时材质输出"));
            }
            return self.surface(call, ctx);
        }
        if !call.keywords.is_empty() && !self.functions.contains_key(name) {
            return Err(self.error(call, ctx, "普通着色调用使用位置参数"));
        }
        let values = call
            .args
            .iter()
            .map(|a| self.expr(a, ctx))
            .collect::<Result<Vec<_>>>()?;
        let builtin = !self.functions.contains_key(name);
        if builtin
            && let Some(count) = match name {
                "abstract_vec2" => Some(2),
                "abstract_vec3" => Some(3),
                "abstract_vec4" => Some(4),
                _ => None,
            }
        {
            return self.abstract_float_vector(call, ctx, count, &values);
        }
        if values.iter().any(|value| value.ty.abstract_float())
            && !(builtin
                && matches!(values.as_slice(), [value] if match value.ty {
                    Ty::AbstractFloat => matches!(name, "f32" | "f16"),
                    Ty::AbstractFloatVector(_) => matches!(name, "vec2" | "vec3" | "vec4" | "vec2h" | "vec3h" | "vec4h"),
                    _ => false,
                }))
        {
            return Err(self.error(call, ctx, "抽象浮点只接受显式同形 f32/f16 构造物化"));
        }
        let result = if let Some(def) = self.functions.get(name).cloned() {
            if ctx.constant {
                return Err(self.error(call, ctx, "定义期默认值不调用用户或标准函数"));
            }
            let values = self.bind_arguments(call, ctx, &def, values)?;
            if values.iter().any(|value| value.ty.abstract_float()) {
                return Err(self.error(call, ctx, "抽象浮点不能作为函数实参，请显式物化"));
            }
            let (generated, ty) = self.function(name, values.clone(), Some((call, ctx)), false)?;
            let mut args = values
                .iter()
                .filter(|v| !matches!(v.ty, Ty::Symbol(_)))
                .map(|v| v.code.clone())
                .collect::<Vec<_>>();
            if self.mask_context {
                args.push("mask_uv".into());
            } else if self.target == LoweringTarget::Surface {
                args.push("input".into());
                args.push("parameters".into());
            }
            Value::new(format!("{generated}({})", args.join(",")), ty)
        } else {
            if ctx.constant
                && matches!(
                    name,
                    "surface"
                        | "param"
                        | "uv"
                        | "texture"
                        | "texture_grad"
                        | "texture_lod"
                        | "texture_load_checked"
                        | "texture_size"
                        | "texture_levels"
                        | "world_position"
                        | "normal_world"
                        | "tangent_world"
                        | "time_seconds"
                        | "camera_position"
                        | "camera_forward"
                        | "is_orthographic"
                        | "fragment_position"
                        | "viewport_origin"
                        | "viewport_size"
                        | "dpdx"
                        | "dpdy"
                        | "fwidth"
                )
            {
                return Err(self.error(call, ctx, "定义期常量不能读取GPU上下文或资源"));
            }
            match name {
                "texture"
                | "texture_grad"
                | "texture_lod"
                | "texture_load_checked"
                | "texture_size"
                | "texture_levels" => self.texture_intrinsic(call, ctx, name, values)?,
                "param" | "uv" | "world_position" | "normal_world" | "tangent_world"
                | "time_seconds" | "camera_position" | "camera_forward" | "is_orthographic"
                | "fragment_position" | "viewport_origin" | "viewport_size" => {
                    self.context_intrinsic(call, ctx, name, values)?
                }
                "array_length" if self.target == LoweringTarget::Module => {
                    let [v] = values.as_slice() else {
                        return Err(self.error(
                            call,
                            ctx,
                            "array_length接受一个runtime数组地址空间引用",
                        ));
                    };
                    if !matches!(v.ty, Ty::RuntimeArray(_)) {
                        return Err(self.error(call, ctx, "array_length只接受runtime数组"));
                    }
                    Value::new(format!("arrayLength(&{})", v.code), Ty::Scalar(Scalar::U32))
                }
                "len" => {
                    if let [
                        Value {
                            ty: Ty::Array(_, n),
                            ..
                        },
                    ] = values.as_slice()
                    {
                        let mut v = Value::new(format!("{n}i"), Ty::Scalar(Scalar::I32))
                            .with_stage(ValueStage::Const);
                        v.integer = Some(*n as i64);
                        return Ok(v);
                    }
                    return Err(self.error(call, ctx, "len只接受固定数组"));
                }
                "color" => self.construct(call, ctx, Ty::Vector(Scalar::F32, 3), values)?,
                _ => {
                    let fake = ast::Expr::Name(n.clone());
                    if let Ok(ty) = self.annotation(&fake, ctx) {
                        self.construct(call, ctx, ty, values)?
                    } else {
                        self.math(call, ctx, name, values)?
                    }
                }
            }
        };
        self.finish_call(call, ctx, result)
    }
    /// 命名和泛型调用共用一次求值与阶段收尾，不复制运行时副作用顺序。
    fn finish_call(
        &mut self,
        call: &ast::ExprCall,
        ctx: &mut Context,
        result: Value,
    ) -> Result<Value> {
        if ctx.constant
            || matches!(result.ty, Ty::Symbol(_))
            || result.integer.is_some()
            || self.target == LoweringTarget::Module && result.stage != ValueStage::Runtime
        {
            return Ok(result);
        }
        if result.ty == Ty::Void {
            self.emit(ctx, call, format!("{};", result.code));
            return Ok(result);
        }
        // 一次调用只计算一次；这些语句会由if/短路表达式保留在其真实执行分支。
        let temporary = self.fresh();
        self.emit(ctx, call, format!("let {temporary} = {};", result.code));
        Ok(Value::new(temporary, result.ty))
    }
}
