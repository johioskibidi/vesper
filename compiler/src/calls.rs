//! Call lowering: user functions, methods, callbacks, async tasks and spawn.

use std::collections::HashMap;
use crate::ast::*;
use crate::codegen::{bind_args, c_ident, c_string, Codegen, CompileError, FnCtx, MethodJob};
use crate::types::{mangle_type_args, Ty};

impl Codegen {
    pub(crate) fn compile_call(&mut self, ctx: &mut FnCtx, out: &mut String, callee: &Expr, type_args: &[AstType], args: &[CallArg], line: usize) -> Result<(String, Ty), CompileError> {
        match callee {
            Expr::Ident(name) => {
                if name == "spawn" {
                    return self.compile_spawn(ctx, out, args, line);
                }
                if self.fn_defs.contains_key(name) {
                    return self.compile_user_fn_call(ctx, out, name, type_args, args, line);
                }
                if type_args.len() > 0 {
                    return Err(CompileError::new(line, format!("'{}' is not a generic function", name)));
                }
                self.compile_builtin(ctx, out, name, args, line)
            }
            Expr::Field { obj, name, .. } => self.compile_method_call(ctx, out, obj, name, args, line),
            _ => Err(CompileError::new(line, "this expression is not callable (only named functions, methods, and built-ins can be called)")),
        }
    }

    pub(crate) fn eval_arg(&mut self, ctx: &mut FnCtx, out: &mut String, slot: &Option<CallArg>, default: Option<Expr>, expected: Option<&Ty>, line: usize, what: &str) -> Result<(String, Ty), CompileError> {
        let expr = match slot {
            Some(a) => a.value.clone(),
            None => match default {
                Some(d) => d,
                None => return Err(CompileError::new(line, format!("missing required argument '{}'", what))),
            },
        };
        let (code, ty) = self.compile_expr(ctx, out, &expr)?;
        match expected {
            Some(want) => {
                let cc = self.coerce(&code, &ty, want, line)?;
                Ok((cc, want.clone()))
            }
            None => Ok((code, ty)),
        }
    }

    pub(crate) fn compile_concrete_args(&mut self, ctx: &mut FnCtx, out: &mut String, params: &[Param], subst: &HashMap<String, Ty>, args: &[CallArg], line: usize) -> Result<Vec<String>, CompileError> {
        let names: Vec<String> = params.iter().map(|p| p.name.clone()).collect();
        let slots = bind_args(args, &names, line)?;
        let mut cargs = vec![];
        for (i, p) in params.iter().enumerate() {
            let at = p.ty.as_ref().ok_or_else(|| CompileError::new(p.line, format!("parameter '{}' needs a type annotation", p.name)))?;
            let pty = self.resolve_type(at, subst, p.line)?;
            let (c, _) = self.eval_arg(ctx, out, &slots[i], p.default.clone(), Some(&pty), line, &p.name)?;
            cargs.push(c);
        }
        Ok(cargs)
    }

    fn compile_user_fn_call(&mut self, ctx: &mut FnCtx, out: &mut String, name: &str, type_args_ast: &[AstType], args: &[CallArg], line: usize) -> Result<(String, Ty), CompileError> {
        let def = self.fn_defs.get(name).cloned().unwrap();
        let names: Vec<String> = def.params.iter().map(|p| p.name.clone()).collect();
        let slots = bind_args(args, &names, line)?;
        let ret_ast = def.ret.clone();
        if def.type_params.is_empty() {
            if !type_args_ast.is_empty() {
                return Err(CompileError::new(line, format!("function '{}' is not generic", name)));
            }
            let cname = self.register_fn_instance(&def, vec![], HashMap::new(), line)?;
            let subst = ctx.subst.clone();
            let cargs = self.compile_concrete_args(ctx, out, &def.params, &subst, args, line)?;
            let ret = match &ret_ast { Some(at) => self.resolve_type(at, &ctx.subst, line)?, None => Ty::Void };
            let call_ty = if def.is_async { Ty::Task(Box::new(ret)) } else { ret };
            return Ok((format!("{}({})", cname, cargs.join(", ")), call_ty));
        }
        // Compile all supplied arguments first so their types can drive inference.
        let mut compiled: Vec<Option<(String, Ty)>> = vec![None; def.params.len()];
        for (i, p) in def.params.iter().enumerate() {
            let expr = match &slots[i] {
                Some(a) => Some(a.value.clone()),
                None => p.default.clone(),
            };
            if let Some(e) = expr {
                let (c, t) = self.compile_expr(ctx, out, &e)?;
                compiled[i] = Some((c, t));
            } else {
                return Err(CompileError::new(line, format!("missing required argument '{}' in call to '{}'", p.name, name)));
            }
        }
        let mut subst: HashMap<String, Ty> = HashMap::new();
        if !type_args_ast.is_empty() {
            if type_args_ast.len() != def.type_params.len() {
                return Err(CompileError::new(line, format!("function '{}' expects {} type argument(s)", name, def.type_params.len())));
            }
            for (tp, at) in def.type_params.iter().zip(type_args_ast.iter()) {
                let t = self.resolve_type(at, &ctx.subst, line)?;
                subst.insert(tp.clone(), t);
            }
        }
        for (i, p) in def.params.iter().enumerate() {
            if let (Some(at), Some((_, actual))) = (&p.ty, &compiled[i]) {
                self.infer_generic_type(at, actual, &def.type_params, &mut subst, p.line)?;
            }
        }
        let mut ordered_types = vec![];
        for tp in &def.type_params {
            match subst.get(tp) {
                Some(t) => ordered_types.push(t.clone()),
                None => return Err(CompileError::new(line, format!("cannot infer type parameter '{}' for '{}'; use explicit type arguments like {}<int>(...)", tp, name, name))),
            }
        }
        let cname = self.register_fn_instance(&def, ordered_types.clone(), subst.clone(), line)?;
        let mut cargs = vec![];
        for (i, p) in def.params.iter().enumerate() {
            let at = p.ty.as_ref().ok_or_else(|| CompileError::new(p.line, format!("parameter '{}' needs a type annotation", p.name)))?;
            let pty = self.resolve_type(at, &subst, p.line)?;
            let (c, t) = compiled[i].clone().unwrap();
            cargs.push(self.coerce(&c, &t, &pty, line)?);
        }
        let ret = match &ret_ast { Some(at) => self.resolve_type(at, &subst, line)?, None => Ty::Void };
        let call_ty = if def.is_async { Ty::Task(Box::new(ret)) } else { ret };
        Ok((format!("{}({})", cname, cargs.join(", ")), call_ty))
    }

    fn infer_generic_type(&mut self, at: &AstType, actual: &Ty, tps: &[String], subst: &mut HashMap<String, Ty>, line: usize) -> Result<(), CompileError> {
        match at {
            AstType::Inferred => Ok(()),
            AstType::Ptr(inner) => match actual {
                Ty::Ptr(t) => self.infer_generic_type(inner, t, tps, subst, line),
                _ => Err(CompileError::new(line, format!("generic argument mismatch: expected a pointer, found {}", actual.display()))),
            },
            AstType::Named(n, args) => {
                if args.is_empty() && tps.contains(n) {
                    match subst.get(n) {
                        Some(existing) => {
                            if existing != actual {
                                return Err(CompileError::new(line, format!("conflicting types for type parameter '{}': {} and {}", n, existing.display(), actual.display())));
                            }
                            Ok(())
                        }
                        None => {
                            subst.insert(n.clone(), actual.clone());
                            Ok(())
                        }
                    }
                } else if n == "List" && args.len() == 1 {
                    match actual {
                        Ty::List(t) => self.infer_generic_type(&args[0], t, tps, subst, line),
                        _ => Err(CompileError::new(line, format!("expected List<...>, found {}", actual.display()))),
                    }
                } else {
                    // Concrete parameter type: it constrains but does not bind type variables here.
                    // Coercion after inference will validate it.
                    Ok(())
                }
            }
        }
    }

    fn compile_method_call(&mut self, ctx: &mut FnCtx, out: &mut String, obj: &Expr, name: &str, args: &[CallArg], line: usize) -> Result<(String, Ty), CompileError> {
        let (oc, ot) = self.compile_expr(ctx, out, obj)?;
        match &ot {
            Ty::List(elem) => {
                self.ensure_list_type(&ot);
                match name {
                    "len" | "length" => {
                        if !args.is_empty() { return Err(CompileError::new(line, "len() takes no arguments")); }
                        Ok((format!("{}({})", self.list_fn(elem, "len"), oc), Ty::Int))
                    }
                    "clear" => {
                        if !args.is_empty() { return Err(CompileError::new(line, "clear() takes no arguments")); }
                        Ok((format!("{}({})", self.list_fn(elem, "clear"), oc), Ty::Void))
                    }
                    "push" => {
                        let slots = bind_args(args, &["value".to_string()], line)?;
                        let (vc, _) = self.eval_arg(ctx, out, &slots[0], None, Some(elem), line, "value")?;
                        Ok((format!("{}({}, {})", self.list_fn(elem, "push"), oc, vc), Ty::Void))
                    }
                    "pop" => {
                        if !args.is_empty() { return Err(CompileError::new(line, "pop() takes no arguments")); }
                        Ok((format!("{}({})", self.list_fn(elem, "pop"), oc), (**elem).clone()))
                    }
                    "get" => {
                        let slots = bind_args(args, &["index".to_string()], line)?;
                        let (ic, _) = self.eval_arg(ctx, out, &slots[0], None, Some(&Ty::Int), line, "index")?;
                        Ok((format!("{}({}, {})", self.list_fn(elem, "get"), oc, ic), (**elem).clone()))
                    }
                    "set" => {
                        let slots = bind_args(args, &["index".to_string(), "value".to_string()], line)?;
                        let (ic, _) = self.eval_arg(ctx, out, &slots[0], None, Some(&Ty::Int), line, "index")?;
                        let (vc, _) = self.eval_arg(ctx, out, &slots[1], None, Some(elem), line, "value")?;
                        Ok((format!("{}({}, {}, {})", self.list_fn(elem, "set"), oc, ic, vc), Ty::Void))
                    }
                    "join" => {
                        if **elem != Ty::Str {
                            return Err(CompileError::new(line, "join() is available on List<string> only"));
                        }
                        let slots = bind_args(args, &["separator".to_string()], line)?;
                        let (sc, _) = self.eval_arg(ctx, out, &slots[0], Some(Expr::Str(String::new())), Some(&Ty::Str), line, "separator")?;
                        Ok((format!("vsp_join_str({}, {})", oc, sc), Ty::Str))
                    }
                    _ => Err(CompileError::new(line, format!("List has no method '{}' (try push, pop, get, set, len, clear, join)", name))),
                }
            }
            Ty::Str => match name {
                "len" | "length" => {
                    if !args.is_empty() { return Err(CompileError::new(line, "len() takes no arguments")); }
                    Ok((format!("vsp_strlen({})", oc), Ty::Int))
                }
                "upper" | "uppercase" => Ok((format!("vsp_upper({})", oc), Ty::Str)),
                "lower" | "lowercase" => Ok((format!("vsp_lower({})", oc), Ty::Str)),
                "trim" => Ok((format!("vsp_trim({})", oc), Ty::Str)),
                "contains" => {
                    let slots = bind_args(args, &["text".to_string()], line)?;
                    let (a, _) = self.eval_arg(ctx, out, &slots[0], None, Some(&Ty::Str), line, "text")?;
                    Ok((format!("vsp_contains({}, {})", oc, a), Ty::Bool))
                }
                "starts_with" | "startswith" => {
                    let slots = bind_args(args, &["prefix".to_string()], line)?;
                    let (a, _) = self.eval_arg(ctx, out, &slots[0], None, Some(&Ty::Str), line, "prefix")?;
                    Ok((format!("vsp_startswith({}, {})", oc, a), Ty::Bool))
                }
                "ends_with" | "endswith" => {
                    let slots = bind_args(args, &["suffix".to_string()], line)?;
                    let (a, _) = self.eval_arg(ctx, out, &slots[0], None, Some(&Ty::Str), line, "suffix")?;
                    Ok((format!("vsp_endswith({}, {})", oc, a), Ty::Bool))
                }
                "replace" => {
                    let slots = bind_args(args, &["from".to_string(), "to".to_string()], line)?;
                    let (a, _) = self.eval_arg(ctx, out, &slots[0], None, Some(&Ty::Str), line, "from")?;
                    let (b, _) = self.eval_arg(ctx, out, &slots[1], None, Some(&Ty::Str), line, "to")?;
                    Ok((format!("vsp_replace({}, {}, {})", oc, a, b), Ty::Str))
                }
                "split" => {
                    let slots = bind_args(args, &["separator".to_string()], line)?;
                    let (a, _) = self.eval_arg(ctx, out, &slots[0], None, Some(&Ty::Str), line, "separator")?;
                    Ok((format!("vsp_split({}, {})", oc, a), Ty::List(Box::new(Ty::Str))))
                }
                "substr" | "substring" => {
                    let slots = bind_args(args, &["start".to_string(), "length".to_string()], line)?;
                    let (a, _) = self.eval_arg(ctx, out, &slots[0], None, Some(&Ty::Int), line, "start")?;
                    let (b, _) = self.eval_arg(ctx, out, &slots[1], Some(Expr::Int(-1)), Some(&Ty::Int), line, "length")?;
                    Ok((format!("vsp_substr({}, {}, {})", oc, a, b), Ty::Str))
                }
                _ => Err(CompileError::new(line, format!("string has no method '{}'", name))),
            },
            Ty::Class(key) => {
                let key = key.clone();
                let found = self.find_method(&key, name);
                let (owner_key, m, subst) = found.ok_or_else(|| CompileError::new(line, format!("class '{}' has no method '{}'", key, name)))?;
                if !m.type_params.is_empty() {
                    return Err(CompileError::new(line, "generic methods are not supported yet"));
                }
                let cargs = self.compile_concrete_args(ctx, out, &m.params, &subst, args, line)?;
                let cname = format!("vm_{}_{}", owner_key, m.name);
                let ret = match &m.ret { Some(at) => self.resolve_type(at, &subst, m.line)?, None => Ty::Void };
                if m.is_async {
                    let suffix = ret.task_suffix().ok_or_else(|| CompileError::new(line, "async methods must return int, float, bool, string, or void"))?;
                    let _ = suffix;
                }
                // Ensure the method instance exists (it is queued when the class is created).
                let ret_ty = if m.is_async { Ty::Task(Box::new(ret)) } else { ret };
                let call = format!("{}((VC_{}*)({}), {})", cname, owner_key, oc, cargs.join(", "));
                let call = if cargs.is_empty() { format!("{}((VC_{}*)({}))", cname, owner_key, oc) } else { call };
                Ok((call, ret_ty))
            }
            Ty::Widget => match name {
                "settext" => {
                    let slots = bind_args(args, &["text".to_string()], line)?;
                    let (a, _) = self.eval_arg(ctx, out, &slots[0], None, Some(&Ty::Str), line, "text")?;
                    Ok((format!("vsp_ui_settext({}, {})", oc, a), Ty::Void))
                }
                "setcolor" => {
                    let slots = bind_args(args, &["color".to_string()], line)?;
                    let (a, _) = self.eval_arg(ctx, out, &slots[0], None, Some(&Ty::Str), line, "color")?;
                    Ok((format!("vsp_ui_setcolor({}, {})", oc, a), Ty::Void))
                }
                "value" | "gettext" => Ok((format!("vsp_ui_inputvalue({})", oc), Ty::Str)),
                "hide" => Ok((format!("vsp_ui_show({}, false)", oc), Ty::Void)),
                "show" => Ok((format!("vsp_ui_show({}, true)", oc), Ty::Void)),
                _ => Err(CompileError::new(line, format!("widget has no method '{}'", name))),
            },
            _ => Err(CompileError::new(line, format!("type {} has no methods", ot.display()))),
        }
    }

    /// Compile a lambda or function name to a C function pointer. `expected_params` is used to
    /// infer untyped lambda parameters; an empty expected_ret means "infer void unless declared".
    pub(crate) fn compile_callback(&mut self, ctx: &mut FnCtx, expr: &Expr, expected_params: &[Ty], expected_ret: &Ty, line: usize) -> Result<(String, Ty), CompileError> {
        match expr {
            Expr::Ident(name) => {
                let def = self.fn_defs.get(name).cloned().ok_or_else(|| CompileError::new(line, format!("callback '{}' is not a function", name)))?;
                if !def.type_params.is_empty() {
                    return Err(CompileError::new(line, "generic functions cannot be callbacks"));
                }
                if def.is_async {
                    return Err(CompileError::new(line, "async functions cannot be callbacks"));
                }
                if def.params.len() != expected_params.len() {
                    return Err(CompileError::new(line, format!("callback '{}' expects {} parameter(s)", name, expected_params.len())));
                }
                let cname = self.register_fn_instance(&def, vec![], HashMap::new(), line)?;
                let ptypes: Vec<Ty> = def.params.iter().enumerate().map(|(i, p)| {
                    p.ty.as_ref().and_then(|at| self.resolve_type(at, &ctx.subst, p.line).ok()).unwrap_or_else(|| expected_params[i].clone())
                }).collect();
                let ret = match &def.ret { Some(at) => self.resolve_type(at, &ctx.subst, line)?, None => Ty::Void };
                Ok((cname, Ty::Fn(ptypes, Box::new(ret))))
            }
            Expr::Lambda { params, ret, body, is_async, line: lline } => {
                if *is_async {
                    return Err(CompileError::new(*lline, "async lambdas are not supported yet; use an async fn"));
                }
                if params.len() != expected_params.len() {
                    return Err(CompileError::new(*lline, format!("callback expects {} parameter(s), lambda has {}", expected_params.len(), params.len())));
                }
                let ret_ty = match ret {
                    Some(at) => self.resolve_type(at, &ctx.subst, *lline)?,
                    None => expected_ret.clone(),
                };
                let mut lctx = FnCtx::new(ret_ty.clone());
                lctx.subst = ctx.subst.clone();
                lctx.type_params = ctx.type_params.clone();
                let mut ptypes = vec![];
                let mut sig = vec![];
                for (i, p) in params.iter().enumerate() {
                    let pty = match &p.ty {
                        Some(at) => self.resolve_type(at, &ctx.subst, p.line)?,
                        None => expected_params[i].clone(),
                    };
                    if pty == Ty::Any {
                        return Err(CompileError::new(p.line, format!("cannot infer the type of lambda parameter '{}' in this position; add ': type'", p.name)));
                    }
                    lctx.declare(&p.name, pty.clone(), false).map_err(|e| CompileError::new(p.line, e.message))?;
                    sig.push(format!("{} v_{}", pty.c_type(), c_ident(&p.name)));
                    ptypes.push(pty);
                }
                let mut lbody = String::new();
                for s in body {
                    self.compile_stmt(&mut lctx, &mut lbody, s, 1)?;
                }
                self.lambda_counter += 1;
                let cname = format!("vcb_{}", self.lambda_counter);
                let psig = if sig.is_empty() { "void".to_string() } else { sig.join(", ") };
                self.fn_protos.push(format!("static {} {}({});", ret_ty.c_type(), cname, psig));
                self.fn_bodies.push(format!("static {} {}({}) {{\n{}}}\n", ret_ty.c_type(), cname, psig, lbody));
                Ok((cname, Ty::Fn(ptypes, Box::new(ret_ty))))
            }
            other => Err(CompileError::new(other.line().max(line), "this argument must be a function or a lambda such as fn() { ... }")),
        }
    }

    fn compile_spawn(&mut self, ctx: &mut FnCtx, out: &mut String, args: &[CallArg], line: usize) -> Result<(String, Ty), CompileError> {
        let slots = bind_args(args, &["callback".to_string()], line)?;
        let cb_expr = slots[0].as_ref().ok_or_else(|| CompileError::new(line, "spawn needs a callback, e.g. spawn(fn() { ... })"))?.value.clone();
        let (cname, fty) = self.compile_callback(ctx, &cb_expr, &[], &Ty::Void, line)?;
        let (_, ret) = match fty {
            Ty::Fn(ps, r) => (ps, *r),
            _ => return Err(CompileError::new(line, "spawn needs a callback")),
        };
        let suffix = ret.task_suffix().ok_or_else(|| CompileError::new(line, format!("spawn callbacks must return int, float, bool, string, or void (found {})", ret.display())))?;
        self.lambda_counter += 1;
        let n = self.lambda_counter;
        let thunk = format!("vsp_spawn_thunk_{}", n);
        let helper = format!("vsp_spawn_call_{}", n);
        self.fn_protos.push(format!("static void* {}(void* p);", thunk));
        self.fn_protos.push(format!("static VspTask* {}(void);", helper));
        let mut body = format!("static void* {}(void* p) {{\n  VspTask* t = (VspTask*)p;\n", thunk);
        match suffix {
            "void" => body.push_str(&format!("  {}( ); \n", cname).replace("( )", "()")),
            "i" | "b" => body.push_str(&format!("  vsp_task_set_i(t, (int64_t){}( )); \n", cname).replace("( )", "()")),
            "f" => body.push_str(&format!("  vsp_task_set_f(t, {}( )); \n", cname).replace("( )", "()")),
            "s" => body.push_str(&format!("  vsp_task_set_p(t, (void*){}( )); \n", cname).replace("( )", "()")),
            _ => {}
        }
        body.push_str("  return NULL;\n}\n");
        body.push_str(&format!("static VspTask* {}(void) {{\n  VspTask* t = vsp_task_new();\n  vsp_task_start(t, {}, t);\n  return t;\n}}\n", helper, thunk));
        self.fn_bodies.push(body);
        let _ = out;
        Ok((format!("{}()", helper), Ty::Task(Box::new(ret))))
    }
}
