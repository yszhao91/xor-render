//! 声明元数据只读取静态AST，不能插入作者WGSL文本。
use super::*;
impl Compiler<'_> {
    pub(in crate::python::lowering) fn declaration_keywords<'a>(
        &self,
        call: &'a ast::ExprCall,
        ctx: &Context,
    ) -> Result<BTreeMap<&'a str, &'a ast::Expr>> {
        let mut result = BTreeMap::new();
        for keyword in &call.keywords {
            let name = keyword
                .arg
                .as_ref()
                .ok_or_else(|| self.error(keyword, ctx, "声明不接受**展开"))?
                .as_str();
            if result.insert(name, &keyword.value).is_some() {
                return Err(self.error(keyword, ctx, "声明命名实参重复"));
            }
        }
        Ok(result)
    }
    pub(in crate::python::lowering) fn declaration_keys(
        &self,
        at: &impl Ranged,
        ctx: &Context,
        values: &BTreeMap<&str, &ast::Expr>,
        allowed: &[&str],
    ) -> Result<()> {
        if let Some(name) = values.keys().find(|name| !allowed.contains(name)) {
            return Err(self.error(at, ctx, format!("未知声明实参{name}")));
        }
        Ok(())
    }
    pub(in crate::python::lowering) fn required_declaration<'a>(
        &self,
        at: &impl Ranged,
        ctx: &Context,
        values: &BTreeMap<&str, &'a ast::Expr>,
        name: &str,
    ) -> Result<&'a ast::Expr> {
        values
            .get(name)
            .copied()
            .ok_or_else(|| self.error(at, ctx, format!("缺少声明实参{name}")))
    }
    pub(in crate::python::lowering) fn declaration_u32(
        &self,
        e: &ast::Expr,
        ctx: &Context,
    ) -> Result<u32> {
        if let ast::Expr::Constant(c) = e
            && let ast::Constant::Int(n) = &c.value
        {
            return n
                .to_string()
                .parse::<u32>()
                .map_err(|_| self.error(e, ctx, "声明整数超出u32范围"));
        }
        Err(self.error(e, ctx, "声明元数据必须为非负u32整数字面量"))
    }
    pub(in crate::python::lowering) fn declaration_string<'a>(
        &self,
        e: &'a ast::Expr,
        ctx: &Context,
    ) -> Result<&'a str> {
        if let ast::Expr::Constant(c) = e
            && let ast::Constant::Str(s) = &c.value
        {
            return Ok(s);
        }
        Err(self.error(e, ctx, "声明元数据必须为静态字符串字面量"))
    }
}
