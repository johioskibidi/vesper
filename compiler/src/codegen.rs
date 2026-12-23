//! Vesper AOT code generator: typed AST -> C -> native machine code via Clang.

use std::collections::{HashMap, HashSet};
use crate::ast::*;
use crate::types::{mangle_type_args, Subst, Ty};

pub const RUNTIME_HEADER: &str = include_str!("../runtime/vesper_runtime.h");
pub const RUNTIME_C: &str = include_str!("../runtime/vesper_runtime.c");
pub const RUNTIME_HTTP_C: &str = include_str!("../runtime/vesper_http.c");
pub const RUNTIME_UI_C: &str = include_str!("../runtime/vesper_ui.c");

#[derive(Debug, Clone)]
pub struct CompileError {
    pub line: usize,
    pub message: String,
}

impl CompileError {
    pub fn new(line: usize, msg: impl Into<String>) -> Self {
        CompileError { line, message: msg.into() }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct LocalVar {
    pub ty: Ty,
    pub mutable: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct FnCtx {
    pub scopes: Vec<HashMap<String, LocalVar>>,
    pub ret_ty: Ty,
    pub subst: Subst,
    pub type_params: Vec<String>,
    pub self_ty: Option<Ty>,
    pub loop_depth: usize,
    pub unsafe_depth: usize,
    pub top_main: bool,
}

impl FnCtx {
    pub fn new(ret_ty: Ty) -> Self {
        FnCtx {
            scopes: vec![HashMap::new()],
            ret_ty,
            subst: HashMap::new(),
            type_params: vec![],
            self_ty: None,
            loop_depth: 0,
            unsafe_depth: 0,
            top_main: false,
        }
    }
    pub fn push(&mut self) {
        self.scopes.push(HashMap::new());
    }
    pub fn pop(&mut self) {
        if self.scopes.len() > 1 {
            self.scopes.pop();
        }
    }
    pub fn declare(&mut self, name: &str, ty: Ty, mutable: bool) -> Result<(), CompileError> {
        let scope = self.scopes.last_mut().unwrap();
        if scope.contains_key(name) {
            return Err(CompileError::new(0, format!("'{}' is already declared in this scope", name)));
        }
        scope.insert(name.to_string(), LocalVar { ty, mutable });
        Ok(())
    }
    pub fn lookup(&self, name: &str) -> Option<&LocalVar> {
        for s in self.scopes.iter().rev() {
            if let Some(v) = s.get(name) {
                return Some(v);
            }
        }
        None
    }
}

#[derive(Debug, Clone)]
pub(crate) struct StructInst {
    pub key: String,
    pub fields: Vec<(String, Ty)>,
}

#[derive(Debug, Clone)]
pub(crate) struct FieldInfo {
    pub name: String,
    pub ty: Ty,
    pub default: Option<Expr>,
}

#[derive(Debug, Clone)]
pub(crate) struct ClassInst {
    pub key: String,
    pub name: String,
    pub fields: Vec<FieldInfo>,
    pub own_methods: Vec<MethodDef>,
    pub init: Option<MethodDef>,
    pub parent: Option<String>,
    pub subst: Subst,
}

#[derive(Debug, Clone)]
pub(crate) struct FnJob {
    pub def: FnDef,
    pub subst: Subst,
    pub cname: String,
    pub type_args: Vec<Ty>,
}

#[derive(Debug, Clone)]
pub(crate) struct MethodJob {
    pub class_key: String,
    pub owner_key: String,
    pub method: MethodDef,
    pub cname: String,
    pub subst: Subst,
}

#[derive(Debug, Clone)]
pub(crate) struct GlobalVar {
    pub ty: Ty,
    pub mutable: bool,
}

pub struct Codegen {
    pub(crate) fn_defs: HashMap<String, FnDef>,
    pub(crate) struct_defs: HashMap<String, StructDef>,
    pub(crate) class_defs: HashMap<String, ClassDef>,
    pub(crate) interfaces: HashMap<String, InterfaceDef>,
    pub(crate) structs: HashMap<String, StructInst>,
    pub(crate) classes: HashMap<String, ClassInst>,
    pub(crate) globals: HashMap<String, GlobalVar>,
    pub(crate) pending_fns: Vec<FnJob>,
    pub(crate) pending_methods: Vec<MethodJob>,
    pub(crate) pending_ctors: Vec<String>,
    pub(crate) fn_specs: HashMap<String, String>,
    pub(crate) fn_protos: Vec<String>,
    pub(crate) fn_bodies: Vec<String>,
    pub(crate) struct_names: Vec<String>,
    pub(crate) class_names: Vec<String>,
    pub(crate) list_types: Vec<Ty>,
    pub(crate) list_defined: HashSet<String>,
    pub(crate) lambda_counter: usize,
    pub(crate) top_globals_init: HashSet<String>,
    pub(crate) main_body: String,
    pub(crate) extern_symbols: Vec<String>,
}

pub fn generate(program: &Program) -> Result<String, CompileError> {
    let mut cg = Codegen::new(program)?;
    cg.run(program)?;
    Ok(cg.assemble())
}

impl Codegen {
    fn new(program: &Program) -> Result<Self, CompileError> {
        let mut cg = Codegen {
            fn_defs: HashMap::new(),
            struct_defs: HashMap::new(),
            class_defs: HashMap::new(),
            interfaces: HashMap::new(),
            structs: HashMap::new(),
            classes: HashMap::new(),
            globals: HashMap::new(),
            pending_fns: vec![],
            pending_methods: vec![],
            pending_ctors: vec![],
            fn_specs: HashMap::new(),
            fn_protos: vec![],
            fn_bodies: vec![],
            struct_names: vec![],
            class_names: vec![],
            list_types: vec![],
            list_defined: HashSet::new(),
            lambda_counter: 0,
            top_globals_init: HashSet::new(),
            main_body: String::new(),
            extern_symbols: vec![],
        };
        for item in &program.items {
            match item {
                Item::Fn(f) => {
                    if cg.fn_defs.contains_key(&f.name) {
                        return Err(CompileError::new(f.line, format!("function '{}' is defined twice", f.name)));
                    }
                    cg.fn_defs.insert(f.name.clone(), f.clone());
                }
                Item::Struct(s) => {
                    if cg.struct_defs.contains_key(&s.name) {
                        return Err(CompileError::new(s.line, format!("struct '{}' is defined twice", s.name)));
                    }
                    cg.struct_defs.insert(s.name.clone(), s.clone());
                }
                Item::Class(c) => {
                    if cg.class_defs.contains_key(&c.name) {
                        return Err(CompileError::new(c.line, format!("class '{}' is defined twice", c.name)));
                    }
                    cg.class_defs.insert(c.name.clone(), c.clone());
                }
                Item::Interface(i) => {
                    cg.interfaces.insert(i.name.clone(), i.clone());
                }
                Item::Global(_) => {}
            }
        }
        // Register non-generic structs and classes first.
        let struct_names: Vec<String> = cg.struct_defs.iter().filter(|(_, s)| s.type_params.is_empty()).map(|(n, _)| n.clone()).collect();
        for name in struct_names {
            cg.ensure_struct(&name, &[], 0)?;
        }
        let class_names: Vec<String> = cg.class_defs.iter().filter(|(_, c)| c.type_params.is_empty()).map(|(n, _)| n.clone()).collect();
        for name in class_names {
            cg.ensure_class(&name, &[], 0)?;
        }
        // Register non-generic functions.
        let mut fns: Vec<FnDef> = cg.fn_defs.values().filter(|f| f.type_params.is_empty()).cloned().collect();
        fns.sort_by(|a, b| a.name.cmp(&b.name));
        for f in fns {
            cg.register_fn_instance(&f, vec![], HashMap::new(), f.line)?;
        }
        Ok(cg)
    }

    fn run(&mut self, program: &Program) -> Result<(), CompileError> {
        // Pre-scan top-level let/const declarations as globals, so functions can use them.
        let mut pre_ctx = FnCtx::new(Ty::Void);
        for st in &program.stmts {
            match st {
                Stmt::Let { name, ty, init, mutable, line } => {
                    if self.globals.contains_key(name) {
                        return Err(CompileError::new(*line, format!("global '{}' is declared twice", name)));
                    }
                    let gty = if let Some(at) = ty {
                        self.resolve_type(at, &pre_ctx.subst, *line)?
                    } else if let Some(init) = init {
                        let mut tmp = String::new();
                        let (_, t) = self.compile_expr(&mut pre_ctx, &mut tmp, init)?;
                        t
                    } else {
                        return Err(CompileError::new(*line, format!("global '{}' needs a type or an initializer", name)));
                    };
                    if let Some(init) = init {
                        let mut tmp = String::new();
                        let (code, t) = self.compile_expr(&mut pre_ctx, &mut tmp, init)?;
                        let _ = self.coerce(&code, &t, &gty, *line)?;
                    }
                    self.globals.insert(name.clone(), GlobalVar { ty: gty, mutable: *mutable });
                    self.top_globals_init.insert(name.clone());
                }
                Stmt::Const { name, ty, init, line } => {
                    if self.globals.contains_key(name) {
                        return Err(CompileError::new(*line, format!("global '{}' is declared twice", name)));
                    }
                    let gty = if let Some(at) = ty {
                        self.resolve_type(at, &pre_ctx.subst, *line)?
                    } else {
                        let mut tmp = String::new();
                        let (_, t) = self.compile_expr(&mut pre_ctx, &mut tmp, init)?;
                        t
                    };
                    let mut tmp = String::new();
                    let (code, t) = self.compile_expr(&mut pre_ctx, &mut tmp, init)?;
                    let _ = self.coerce(&code, &t, &gty, *line)?;
                    self.globals.insert(name.clone(), GlobalVar { ty: gty, mutable: false });
                    self.top_globals_init.insert(name.clone());
                }
                _ => {}
            }
        }
        // Compile main body.
        {
            let mut ctx = FnCtx::new(Ty::Void);
            ctx.top_main = true;
            let mut body = String::new();
            for st in &program.stmts {
                self.compile_stmt(&mut ctx, &mut body, st, 1)?;
            }
            self.main_body = body;
        }
        // Drain jobs (functions, methods, constructors) until fixed point.
        loop {
            if let Some(job) = self.pending_fns.pop() {
                self.compile_fn_job(&job)?;
                continue;
            }
            if let Some(job) = self.pending_methods.pop() {
                self.compile_method_job(&job)?;
                continue;
            }
            if let Some(key) = self.pending_ctors.pop() {
                self.compile_ctor_job(&key)?;
                continue;
            }
            break;
        }
        // Emit prototypes for constructors that are referenced.
        Ok(())
    }

    // ---------- declarations / type resolution ----------

    pub(crate) fn register_fn_instance(&mut self, def: &FnDef, type_args: Vec<Ty>, subst: Subst, line: usize) -> Result<String, CompileError> {
        if def.type_params.len() != type_args.len() {
            return Err(CompileError::new(line, format!("function '{}' expects {} type argument(s)", def.name, def.type_params.len())));
        }
        if def.type_params.is_empty() {
            let cname = format!("vf_{}", def.name);
            if !self.fn_specs.contains_key(&cname) {
                self.fn_specs.insert(cname.clone(), cname.clone());
                self.pending_fns.push(FnJob { def: def.clone(), subst, cname: cname.clone(), type_args });
            }
            return Ok(cname);
        }
        let args_key = format!("vf_{}", mangle_type_args(&def.name, &type_args));
        if let Some(c) = self.fn_specs.get(&args_key) {
            return Ok(c.clone());
        }
        let mut full_subst = HashMap::new();
        for (p, t) in def.type_params.iter().zip(type_args.iter()) {
            full_subst.insert(p.clone(), t.clone());
        }
        // Resolve params/ret now so missing type variables fail early.
        for p in &def.params {
            if let Some(at) = &p.ty {
                self.resolve_type(at, &full_subst, p.line)?;
            }
        }
        let mut cname = args_key.clone();
        let mut n = 1;
        while self.fn_specs.contains_key(&cname) {
            cname = format!("{}_v{}", args_key, n);
            n += 1;
        }
        self.fn_specs.insert(args_key, cname.clone());
        // Prototype is added during compile_fn_job once signatures are built.
        self.pending_fns.push(FnJob { def: def.clone(), subst: full_subst, cname: cname.clone(), type_args });
        Ok(cname)
    }

    pub(crate) fn ensure_class(&mut self, name: &str, type_args: &[Ty], line: usize) -> Result<String, CompileError> {
        let def = self.class_defs.get(name).cloned().ok_or_else(|| CompileError::new(line, format!("unknown class '{}'", name)))?;
        if def.type_params.len() != type_args.len() {
            return Err(CompileError::new(line, format!("class '{}' expects {} type argument(s), got {}", name, def.type_params.len(), type_args.len())));
        }
        let key = if type_args.is_empty() { name.to_string() } else { mangle_type_args(name, type_args) };
        if self.classes.contains_key(&key) {
            return Ok(key);
        }
        let mut subst = HashMap::new();
        for (p, t) in def.type_params.iter().zip(type_args.iter()) {
            subst.insert(p.clone(), t.clone());
        }
        // Instantiate parent first.
        let mut fields: Vec<FieldInfo> = vec![];
        let parent_key = if let Some(base_ast) = &def.extends {
            let base_ty = self.resolve_type(base_ast, &subst, line)?;
            match base_ty {
                Ty::Class(pk) => {
                    let pinst = self.classes.get(&pk).cloned().ok_or_else(|| CompileError::new(line, "internal: parent class was not registered"))?;
                    fields.extend(pinst.fields.clone());
                    Some(pk)
                }
                _ => return Err(CompileError::new(line, "'extends' needs a class type")),
            }
        } else {
            None
        };
        for f in &def.fields {
            let fty = if let Some(at) = &f.ty {
                self.resolve_type(at, &subst, f.line)?
            } else if let Some(d) = &f.default {
                let mut ctx = FnCtx::new(Ty::Void);
                let mut tmp = String::new();
                let (_, t) = self.compile_expr(&mut ctx, &mut tmp, d)?;
                t
            } else {
                return Err(CompileError::new(f.line, format!("field '{}' needs a type", f.name)));
            };
            if fields.iter().any(|x| x.name == f.name) {
                return Err(CompileError::new(f.line, format!("field '{}' is declared twice in class '{}'", f.name, name)));
            }
            fields.push(FieldInfo { name: f.name.clone(), ty: fty, default: f.default.clone() });
        }
        // Verify interface contracts against own and inherited methods.
        for iface in &def.implements {
            let idef = self.interfaces.get(iface).cloned().ok_or_else(|| CompileError::new(line, format!("unknown interface '{}'", iface)))?;
            for (mname, arity) in &idef.methods {
                if let Some((_, m)) = self.find_class_method_in(&def, &fields, mname) {
                    if m.params.len() != *arity {
                        return Err(CompileError::new(m.line, format!("method '{}' does not match interface '{}'", mname, iface)));
                    }
                } else if let Some(pk) = &parent_key {
                    if let Some((_, m, _)) = self.find_method(pk, mname) {
                        if m.params.len() != *arity {
                            return Err(CompileError::new(line, format!("method '{}' does not match interface '{}'", mname, iface)));
                        }
                        continue;
                    }
                    return Err(CompileError::new(line, format!("class '{}' does not implement method '{}' required by interface '{}'", name, mname, iface)));
                } else {
                    return Err(CompileError::new(line, format!("class '{}' does not implement method '{}' required by interface '{}'", name, mname, iface)));
                }
            }
        }
        let init = def.methods.iter().find(|m| m.name == "init").cloned();
        let own_methods: Vec<MethodDef> = def.methods.iter().filter(|m| m.name != "init").cloned().collect();
        let inst = ClassInst { key: key.clone(), name: name.to_string(), fields, own_methods: own_methods.clone(), init: init.clone(), parent: parent_key, subst: subst.clone() };
        self.class_names.push(key.clone());
        self.classes.insert(key.clone(), inst.clone());
        // Queue constructor and method jobs.
        self.pending_ctors.push(key.clone());
        let ctor_sig = self.ctor_param_sig(&inst, line)?;
        self.fn_protos.push(format!("static VC_{}* vnew_{}({});", key, key, ctor_sig));
        for m in own_methods {
            let cname = format!("vm_{}_{}", key, m.name);
            let proto = self.method_proto(&inst, &m, &cname, line)?;
            let job = MethodJob { class_key: key.clone(), owner_key: key.clone(), method: m.clone(), cname: cname.clone(), subst: subst.clone() };
            self.fn_protos.push(proto);
            self.pending_methods.push(job);
        }
        Ok(key)
    }

    fn find_class_method_in<'a>(&self, _def: &'a ClassDef, _fields: &[FieldInfo], name: &str) -> Option<(String, MethodDef)> {
        let def = self.class_defs.get(&_def.name)?;
        def.methods.iter().find(|m| m.name == name).map(|m| (_def.name.clone(), m.clone()))
    }

    pub(crate) fn find_method(&self, class_key: &str, name: &str) -> Option<(String, MethodDef, Subst)> {
        let inst = self.classes.get(class_key)?;
        if let Some(m) = inst.own_methods.iter().find(|m| m.name == name) {
            return Some((class_key.to_string(), m.clone(), inst.subst.clone()));
        }
        if let Some(p) = &inst.parent {
            return self.find_method(p, name);
        }
        None
    }

    fn ctor_param_sig(&mut self, inst: &ClassInst, line: usize) -> Result<String, CompileError> {
        let mut parts = vec![];
        if let Some(init) = &inst.init {
            for p in &init.params {
                let at = p.ty.as_ref().ok_or_else(|| CompileError::new(p.line, "constructor parameters need type annotations"))?;
                let ty = self.resolve_type(at, &inst.subst, p.line)?;
                parts.push(format!("{} v_{}", ty.c_type(), p.name));
            }
        }
        Ok(if parts.is_empty() { "void".to_string() } else { parts.join(", ") })
    }
    fn method_proto(&mut self, inst: &ClassInst, m: &MethodDef, cname: &str, line: usize) -> Result<String, CompileError> {
        let mut parts = vec![format!("VC_{}* v_self", inst.key)];
        for p in &m.params {
            let at = p.ty.as_ref().ok_or_else(|| CompileError::new(p.line, format!("parameter '{}' of method '{}' needs a type", p.name, m.name)))?;
            let ty = self.resolve_type(at, &inst.subst, p.line)?;
            parts.push(format!("{} v_{}", ty.c_type(), p.name));
        }
        let ret = match &m.ret {
            Some(at) => self.resolve_type(at, &inst.subst, line)?,
            None => Ty::Void,
        };
        let cret = if m.is_async {
            let r = ret.clone();
            let _ = r;
            "VspTask*".to_string()
        } else {
            ret.c_type()
        };
        let _ = line;
        Ok(format!("static {} {}({});", cret, cname, parts.join(", ")))
    }

    pub(crate) fn ensure_struct(&mut self, name: &str, type_args: &[Ty], line: usize) -> Result<String, CompileError> {
        let def = self.struct_defs.get(name).cloned().ok_or_else(|| CompileError::new(line, format!("unknown struct '{}'", name)))?;
        if def.type_params.len() != type_args.len() {
            return Err(CompileError::new(line, format!("struct '{}' expects {} type argument(s), got {}", name, def.type_params.len(), type_args.len())));
        }
        let key = if type_args.is_empty() { name.to_string() } else { mangle_type_args(name, type_args) };
        if self.structs.contains_key(&key) {
            return Ok(key);
        }
        let mut subst = HashMap::new();
        for (p, t) in def.type_params.iter().zip(type_args.iter()) {
            subst.insert(p.clone(), t.clone());
        }
        // Insert a placeholder first so recursive pointer fields can resolve the name.
        self.structs.insert(key.clone(), StructInst { key: key.clone(), fields: vec![] });
        let mut fields = vec![];
        for f in &def.fields {
            let at = f.ty.as_ref().ok_or_else(|| CompileError::new(f.line, format!("struct field '{}' needs a type", f.name)))?;
            let fty = self.resolve_type(at, &subst, f.line)?;
            fields.push((f.name.clone(), fty));
        }
        self.structs.get_mut(&key).unwrap().fields = fields;
        self.struct_names.retain(|k| k != &key);
        // Keep dependencies before dependents when possible: structs are emitted in insertion order;
        // a recursive/forward struct-by-value field is diagnosed by C, pointers work via forward typedefs.
        self.struct_names.push(key.clone());
        Ok(key)
    }

    pub(crate) fn resolve_type(&mut self, at: &AstType, subst: &Subst, line: usize) -> Result<Ty, CompileError> {
        match at {
            AstType::Inferred => Ok(Ty::Any),
            AstType::Ptr(inner) => Ok(Ty::Ptr(Box::new(self.resolve_type(inner, subst, line)?))),
            AstType::Named(name, args) => {
                if let Some(t) = subst.get(name) {
                    if !args.is_empty() {
                        return Err(CompileError::new(line, format!("type parameter '{}' cannot take type arguments", name)));
                    }
                    return Ok(t.clone());
                }
                let resolved_args: Result<Vec<Ty>, CompileError> = args.iter().map(|a| self.resolve_type(a, subst, line)).collect();
                let resolved_args = resolved_args?;
                match name.as_str() {
                    "int" | "i64" | "i32" | "long" => Ok(Ty::Int),
                    "float" | "f64" | "double" | "number" => Ok(Ty::Float),
                    "bool" | "boolean" => Ok(Ty::Bool),
                    "string" | "str" | "String" => Ok(Ty::Str),
                    "void" => Ok(Ty::Void),
                    "Widget" | "widget" => Ok(Ty::Widget),
                    "any" | "Any" => Ok(Ty::Any),
                    "List" | "Vec" => {
                        if resolved_args.len() != 1 {
                            return Err(CompileError::new(line, "List<T> needs one type argument"));
                        }
                        let ty = Ty::List(Box::new(resolved_args[0].clone()));
                        self.ensure_list_type(&ty);
                        Ok(ty)
                    }
                    _ => {
                        if self.class_defs.contains_key(name) {
                            let key = self.ensure_class(name, &resolved_args, line)?;
                            Ok(Ty::Class(key))
                        } else if self.struct_defs.contains_key(name) {
                            let key = self.ensure_struct(name, &resolved_args, line)?;
                            Ok(Ty::Struct(key))
                        } else {
                            Err(CompileError::new(line, format!("unknown type '{}'", name)))
                        }
                    }
                }
            }
        }
    }

    pub(crate) fn ensure_list_type(&mut self, ty: &Ty) {
        if let Ty::List(inner) = ty {
            if **inner == Ty::Str {
                return;
            }
            let m = inner.mangle();
            if self.list_defined.insert(m) {
                self.list_types.push((**inner).clone());
            }
        }
    }

    // ---------- coercion & helpers ----------

    pub(crate) fn coerce(&mut self, code: &str, from: &Ty, to: &Ty, line: usize) -> Result<String, CompileError> {
        if from == to || *to == Ty::Any {
            return Ok(code.to_string());
        }
        if from == &Ty::Null {
            return match to {
                Ty::Ptr(_) | Ty::Str | Ty::Class(_) | Ty::Widget | Ty::Task(_) | Ty::Fn(_, _) | Ty::List(_) | Ty::Null => Ok(format!("(({})NULL)", to.c_type())),
                _ => Err(CompileError::new(line, format!("cannot use null as {}", to.display()))),
            };
        }
        match (from, to) {
            (Ty::Int, Ty::Float) => Ok(format!("((double)({}))", code)),
            (Ty::Int, Ty::Bool) => Ok(format!("(({} ) != 0)", code)),
            _ => Err(CompileError::new(line, format!("type mismatch: expected {}, found {}", to.display(), from.display()))),
        }
    }

    pub(crate) fn compile_expr(&mut self, ctx: &mut FnCtx, out: &mut String, expr: &Expr) -> Result<(String, Ty), CompileError> {
        let line = expr.line();
        match expr {
            Expr::Int(v) => Ok((format!("((int64_t){})", v), Ty::Int)),
            Expr::Float(v) => {
                let s = if v.is_finite() { format!("{}", v) } else { "0.0".to_string() };
                let s = if s.contains('.') || s.contains('e') || s.contains('E') { s } else { format!("{}.0", s) };
                Ok((format!("((double){})", s), Ty::Float))
            }
            Expr::Str(s) => Ok((c_string(s), Ty::Str)),
            Expr::Bool(b) => Ok((if *b { "true".into() } else { "false".into() }, Ty::Bool)),
            Expr::Null => Ok(("NULL".into(), Ty::Null)),
            Expr::Ident(name) => self.compile_ident(ctx, name, line),
            Expr::Template(parts) => {
                let mut code = "vsp_str_c(\"\")".to_string();
                let mut ty = Ty::Str;
                for p in parts {
                    match p {
                        TemplatePart::Text(t) => {
                            code = format!("vsp_concat({}, {})", code, c_string(t));
                        }
                        TemplatePart::Expr(e) => {
                            let (ec, et) = self.compile_expr(ctx, out, e)?;
                            let sc = self.as_string(&ec, &et, e.line())?;
                            code = format!("vsp_concat({}, {})", code, sc);
                        }
                    }
                }
                ty = Ty::Str;
                Ok((code, ty))
            }
            Expr::Unary { op, expr, line } => self.compile_unary(ctx, out, op, expr, *line),
            Expr::Binary { op, left, right, line } => self.compile_binary(ctx, out, *op, left, right, *line),
            Expr::Ternary { cond, then, els, line } => {
                let (cc, ct) = self.compile_expr(ctx, out, cond)?;
                let cc = self.coerce(&cc, &ct, &Ty::Bool, *line)?;
                let (tc, tt) = self.compile_expr(ctx, out, then)?;
                let (ec, et) = self.compile_expr(ctx, out, els)?;
                let (tc, ec, rty) = if tt == et {
                    (tc, ec, tt)
                } else if tt == Ty::Int && et == Ty::Float {
                    (format!("((double)({}))", tc), ec, Ty::Float)
                } else if tt == Ty::Float && et == Ty::Int {
                    (tc, format!("((double)({}))", ec), Ty::Float)
                } else {
                    return Err(CompileError::new(*line, format!("ternary branches have different types ({}, {})", tt.display(), et.display())));
                };
                Ok((format!("(({}) ? ({}) : ({}))", cc, tc, ec), rty))
            }
            Expr::Call { callee, type_args, args, line } => self.compile_call(ctx, out, callee, type_args, args, *line),
            Expr::Field { obj, name, line } => {
                let (oc, ot) = self.compile_expr(ctx, out, obj)?;
                self.compile_field_access(&oc, &ot, name, *line)
            }
            Expr::Index { obj, index, line } => {
                let (oc, ot) = self.compile_expr(ctx, out, obj)?;
                let (ic, it) = self.compile_expr(ctx, out, index)?;
                if it != Ty::Int {
                    return Err(CompileError::new(*line, "index must be an int"));
                }
                match ot {
                    Ty::List(elem) => {
                        self.ensure_list_type(&Ty::List(elem.clone()));
                        let f = self.list_fn(&elem, "get");
                        Ok((format!("{}({}, {})", f, oc, ic), *elem))
                    }
                    Ty::Array(elem, _) => Ok((format!("({})[{}]", oc, ic), *elem)),
                    Ty::Str => Ok((format!("vsp_substr({}, {}, 1)", oc, ic), Ty::Str)),
                    _ => Err(CompileError::new(*line, format!("cannot index a value of type {}", ot.display()))),
                }
            }
            Expr::ArrayLit { items, line } => {
                if items.is_empty() {
                    return Err(CompileError::new(*line, "empty array literals need a type annotation; use new List<T>() for a growable list"));
                }
                let mut codes = vec![];
                let mut elem_ty: Option<Ty> = None;
                for item in items {
                    let (c, t) = self.compile_expr(ctx, out, item)?;
                    if let Some(et) = &elem_ty {
                        let cc = self.coerce(&c, &t, et, *line)?;
                        codes.push(cc);
                    } else {
                        elem_ty = Some(t);
                        codes.push(c);
                    }
                }
                let et = elem_ty.unwrap();
                Ok((format!("{{ {} }}", codes.join(", ")), Ty::Array(Box::new(et.clone()), items.len())))
            }
            Expr::New { class, type_args, args, line } => self.compile_new(ctx, out, class, type_args, args, *line),
            Expr::StructLit { name, type_args, fields, line } => self.compile_struct_lit(ctx, out, name, type_args, fields, *line),
            Expr::Lambda { line, .. } => Err(CompileError::new(*line, "a function value must be passed directly to a callback parameter (button, onclick, gfx_loop, httpserve, spawn)")),
            Expr::Await { expr, line } => {
                let (code, ty) = self.compile_expr(ctx, out, expr)?;
                match ty {
                    Ty::Task(inner) => {
                        let suffix = inner.task_suffix().ok_or_else(|| CompileError::new(*line, format!("cannot await a task that returns {}", inner.display())))?;
                        let fc = format!("vsp_await_{}", suffix);
                        Ok((format!("{}({})", fc, code), *inner))
                    }
                    other => Err(CompileError::new(*line, format!("await needs a Task, found {}", other.display()))),
                }
            }
            Expr::Cast { expr, ty, line } => {
                let (c, from) = self.compile_expr(ctx, out, expr)?;
                let to = self.resolve_type(ty, &ctx.subst, *line)?;
                self.compile_cast(ctx, &c, &from, &to, *line)
            }
        }
    }

    pub(crate) fn compile_ident(&mut self, ctx: &FnCtx, name: &str, line: usize) -> Result<(String, Ty), CompileError> {
        if let Some(v) = ctx.lookup(name) {
            return Ok((format!("v_{}", c_ident(name)), v.ty.clone()));
        }
        if let Some(g) = self.globals.get(name) {
            return Ok((format!("vg_{}", c_ident(name)), g.ty.clone()));
        }
        match name {
            "enabled" | "enable" => return Ok(("true".into(), Ty::Bool)),
            "disabled" | "disable" => return Ok(("false".into(), Ty::Bool)),
            "pi" | "PI" => return Ok(("3.14159265358979323846".into(), Ty::Float)),
            "inf" | "INF" => return Ok(("INFINITY".into(), Ty::Float)),
            _ => {}
        }
        if let Some(k) = key_code(name) {
            return Ok((k.to_string(), Ty::Int));
        }
        if self.fn_defs.contains_key(name) {
            return Err(CompileError::new(line, format!("function '{}' can only be used as a callback or called directly", name)));
        }
        Err(CompileError::new(line, format!("undefined variable '{}'", name)))
    }

    pub(crate) fn compile_field_access(&mut self, obj: &str, ot: &Ty, name: &str, line: usize) -> Result<(String, Ty), CompileError> {
        match ot {
            Ty::Struct(key) => {
                let inst = self.structs.get(key).cloned().ok_or_else(|| CompileError::new(line, "unknown struct"))?;
                let (_, fty) = inst.fields.iter().find(|(n, _)| n == name).ok_or_else(|| CompileError::new(line, format!("struct '{}' has no field '{}'", key, name)))?;
                Ok((format!("({}).f_{}", obj, c_ident(name)), fty.clone()))
            }
            Ty::Class(key) => {
                let inst = self.classes.get(key).cloned().ok_or_else(|| CompileError::new(line, "unknown class"))?;
                let f = inst.fields.iter().find(|f| f.name == name).ok_or_else(|| CompileError::new(line, format!("class '{}' has no field '{}'", key, name)))?;
                Ok((format!("({})->f_{}", obj, c_ident(name)), f.ty.clone()))
            }
            Ty::Widget => {
                if name == "text" || name == "value" {
                    Ok((format!("vsp_ui_inputvalue({})", obj), Ty::Str))
                } else {
                    Err(CompileError::new(line, format!("widget has no readable field '{}' (try inputvalue(widget))", name)))
                }
            }
            Ty::Str if name == "length" || name == "len" => Ok((format!("vsp_strlen({})", obj), Ty::Int)),
            Ty::List(_) if name == "length" || name == "len" => {
                if let Ty::List(elem) = ot {
                    self.ensure_list_type(ot);
                    Ok((format!("{}({})", self.list_fn(elem, "len"), obj), Ty::Int))
                } else { unreachable!() }
            }
            _ => Err(CompileError::new(line, format!("type {} has no field '{}'", ot.display(), name))),
        }
    }

    fn compile_unary(&mut self, ctx: &mut FnCtx, out: &mut String, op: &UnOp, expr: &Expr, line: usize) -> Result<(String, Ty), CompileError> {
        match op {
            UnOp::Addr => {
                // Take address of a simple lvalue.
                match expr {
                    Expr::Ident(name) => {
                        if let Some(v) = ctx.lookup(name) {
                            let cty = v.ty.clone();
                            return Ok((format!("(&v_{})", c_ident(name)), Ty::Ptr(Box::new(cty))));
                        }
                        if let Some(g) = self.globals.get(name) {
                            let cty = g.ty.clone();
                            return Ok((format!("(&vg_{})", c_ident(name)), Ty::Ptr(Box::new(cty))));
                        }
                        Err(CompileError::new(line, format!("cannot take the address of '{}'", name)))
                    }
                    _ => Err(CompileError::new(line, "can only take the address of a variable in v0.1")),
                }
            }
            UnOp::Deref => {
                if ctx.unsafe_depth == 0 {
                    return Err(CompileError::new(line, "pointer dereference is only allowed inside an unsafe block"));
                }
                let (c, t) = self.compile_expr(ctx, out, expr)?;
                match t {
                    Ty::Ptr(inner) => Ok((format!("(*({}))", c), *inner)),
                    other => Err(CompileError::new(line, format!("cannot dereference {}", other.display()))),
                }
            }
            UnOp::Neg => {
                let (c, t) = self.compile_expr(ctx, out, expr)?;
                if !t.is_numeric() {
                    return Err(CompileError::new(line, "unary '-' needs a number"));
                }
                Ok((format!("(-({}))", c), t))
            }
            UnOp::Not => {
                let (c, t) = self.compile_expr(ctx, out, expr)?;
                let c = self.coerce(&c, &t, &Ty::Bool, line)?;
                Ok((format!("(!({}))", c), Ty::Bool))
            }
            UnOp::BitNot => {
                let (c, t) = self.compile_expr(ctx, out, expr)?;
                if t != Ty::Int {
                    return Err(CompileError::new(line, "unary '~' needs an int"));
                }
                Ok((format!("(~({}))", c), Ty::Int))
            }
        }
    }

    pub(crate) fn as_string(&mut self, code: &str, ty: &Ty, line: usize) -> Result<String, CompileError> {
        match ty {
            Ty::Str => Ok(code.to_string()),
            Ty::Int => Ok(format!("vsp_str_i({})", code)),
            Ty::Float => Ok(format!("vsp_str_f({})", code)),
            Ty::Bool => Ok(format!("vsp_str_b({})", code)),
            Ty::Null => Ok("vsp_str_c(\"\")".to_string()),
            _ => Err(CompileError::new(line, format!("cannot convert {} to string implicitly", ty.display()))),
        }
    }

    fn compile_binary(&mut self, ctx: &mut FnCtx, out: &mut String, op: BinOp, left: &Expr, right: &Expr, line: usize) -> Result<(String, Ty), CompileError> {
        let (lc, lt) = self.compile_expr(ctx, out, left)?;
        let (rc, rt) = self.compile_expr(ctx, out, right)?;
        use BinOp::*;
        match op {
            Add if lt == Ty::Str || rt == Ty::Str => {
                let ls = self.as_string(&lc, &lt, line)?;
                let rs = self.as_string(&rc, &rt, line)?;
                Ok((format!("vsp_concat({}, {})", ls, rs), Ty::Str))
            }
            Add | Sub | Mul | Div | Mod | Pow => {
                if !lt.is_numeric() || !rt.is_numeric() {
                    return Err(CompileError::new(line, format!("operator needs numbers, found {} and {}", lt.display(), rt.display())));
                }
                let is_float = lt == Ty::Float || rt == Ty::Float;
                let l = if is_float && lt == Ty::Int { format!("((double)({}))", lc) } else { lc };
                let r = if is_float && rt == Ty::Int { format!("((double)({}))", rc) } else { rc };
                let c = match (op, is_float) {
                    (Add, _) => format!("(({}) + ({}))", l, r),
                    (Sub, _) => format!("(({}) - ({}))", l, r),
                    (Mul, _) => format!("(({}) * ({}))", l, r),
                    (Div, _) => format!("(({}) / ({}))", l, r),
                    (Mod, true) => format!("fmod(({}), ({}))", l, r),
                    (Mod, false) => format!("(({}) % ({}))", l, r),
                    (Pow, _) => format!("pow((double)({}), (double)({}))", l, r),
                    _ => unreachable!(),
                };
                Ok((c, if is_float { Ty::Float } else { Ty::Int }))
            }
            Eq | Ne | Lt | Gt | Le | Ge => {
                if lt == Ty::Str || rt == Ty::Str {
                    if !matches!(op, Eq | Ne) {
                        return Err(CompileError::new(line, "strings only support == and !="));
                    }
                    let ls = self.as_string(&lc, &lt, line)?;
                    let rs = self.as_string(&rc, &rt, line)?;
                    let c = if op == Eq { format!("vsp_streq({}, {})", ls, rs) } else { format!("vsp_strneq({}, {})", ls, rs) };
                    return Ok((c, Ty::Bool));
                }
                if lt.is_numeric() && rt.is_numeric() {
                    let is_float = lt == Ty::Float || rt == Ty::Float;
                    let l = if is_float && lt == Ty::Int { format!("((double)({}))", lc) } else { lc };
                    let r = if is_float && rt == Ty::Int { format!("((double)({}))", rc) } else { rc };
                    let o = match op { Eq => "==", Ne => "!=", Lt => "<", Gt => ">", Le => "<=", Ge => ">=", _ => unreachable!() };
                    return Ok((format!("(({}) {} ({}))", l, o, r), Ty::Bool));
                }
                if matches!(op, Eq | Ne) && (lt == Ty::Bool && rt == Ty::Bool || lt == Ty::Null || rt == Ty::Null || matches!(lt, Ty::Ptr(_) | Ty::Class(_) | Ty::Widget) && lt == rt) {
                    let o = if op == Eq { "==" } else { "!=" };
                    return Ok((format!("(({}) {} ({}))", lc, o, rc), Ty::Bool));
                }
                Err(CompileError::new(line, format!("cannot compare {} and {}", lt.display(), rt.display())))
            }
            And | Or => {
                let l = self.coerce(&lc, &lt, &Ty::Bool, line)?;
                let r = self.coerce(&rc, &rt, &Ty::Bool, line)?;
                let o = if op == And { "&&" } else { "||" };
                Ok((format!("(({}) {} ({}))", l, o, r), Ty::Bool))
            }
            BitAnd | BitOr | BitXor | Shl | Shr => {
                if lt != Ty::Int || rt != Ty::Int {
                    return Err(CompileError::new(line, "bitwise operators need int operands"));
                }
                let o = match op { BitAnd => "&", BitOr => "|", BitXor => "^", Shl => "<<", Shr => ">>", _ => unreachable!() };
                Ok((format!("(({}) {} ({}))", lc, o, rc), Ty::Int))
            }
        }
    }

    fn compile_cast(&mut self, ctx: &mut FnCtx, code: &str, from: &Ty, to: &Ty, line: usize) -> Result<(String, Ty), CompileError> {
        if from == to {
            return Ok((code.to_string(), to.clone()));
        }
        let c = match to {
            Ty::Int => match from {
                Ty::Float => format!("((int64_t)({}))", code),
                Ty::Bool => format!("((int64_t)({}))", code),
                Ty::Str => format!("vsp_parse_i({})", code),
                Ty::Ptr(_) => format!("((int64_t)(intptr_t)({}))", code),
                Ty::Null => "0".into(),
                _ => return Err(CompileError::new(line, format!("cannot cast {} to int", from.display()))),
            },
            Ty::Float => match from {
                Ty::Int | Ty::Bool => format!("((double)({}))", code),
                Ty::Str => format!("vsp_parse_f({})", code),
                _ => return Err(CompileError::new(line, format!("cannot cast {} to float", from.display()))),
            },
            Ty::Bool => match from {
                Ty::Int => format!("(({}) != 0)", code),
                Ty::Ptr(_) | Ty::Class(_) | Ty::Widget => format!("(({}) != NULL)", code),
                Ty::Str => format!("vsp_strlen({}) > 0", code),
                _ => return Err(CompileError::new(line, format!("cannot cast {} to bool", from.display()))),
            },
            Ty::Str => {
                let s = self.as_string(code, from, line)?;
                s
            }
            Ty::Ptr(_) => {
                if ctx.unsafe_depth == 0 {
                    return Err(CompileError::new(line, "pointer casts are only allowed inside an unsafe block"));
                }
                match from {
                    Ty::Ptr(_) | Ty::Null => format!("(({})({}))", to.c_type(), code),
                    Ty::Int => format!("(({})(intptr_t)({}))", to.c_type(), code),
                    _ => return Err(CompileError::new(line, format!("cannot cast {} to {}", from.display(), to.display()))),
                }
            }
            Ty::Class(_) | Ty::Widget | Ty::Task(_) | Ty::Fn(_, _) | Ty::List(_) => match from {
                Ty::Null | Ty::Ptr(_) | Ty::Any => format!("(({})({}))", to.c_type(), code),
                _ => return Err(CompileError::new(line, format!("cannot cast {} to {}", from.display(), to.display()))),
            },
            _ => return Err(CompileError::new(line, format!("cannot cast {} to {}", from.display(), to.display()))),
        };
        Ok((c, to.clone()))
    }

    pub(crate) fn list_fn(&self, elem: &Ty, op: &str) -> String {
        if *elem == Ty::Str {
            format!("vsp_list_str_{}", op)
        } else {
            format!("vsp_list_{}_{}", elem.mangle(), op)
        }
    }

    fn compile_struct_lit(&mut self, ctx: &mut FnCtx, out: &mut String, name: &str, type_args: &[AstType], fields: &[(String, Expr)], line: usize) -> Result<(String, Ty), CompileError> {
        let targs: Vec<Ty> = type_args.iter().map(|t| self.resolve_type(t, &ctx.subst, line)).collect::<Result<_, _>>()?;
        let key = self.ensure_struct(name, &targs, line)?;
        let inst = self.structs.get(&key).cloned().unwrap();
        let mut inits: Vec<String> = vec![];
        for (fname, fty) in &inst.fields {
            if let Some((_, expr)) = fields.iter().find(|(n, _)| n == fname) {
                let (c, t) = self.compile_expr(ctx, out, expr)?;
                let cc = self.coerce(&c, &t, fty, expr.line())?;
                inits.push(format!(".f_{} = {}", c_ident(fname), cc));
            } else {
                inits.push(format!(".f_{} = {}", c_ident(fname), fty.zero_value()));
            }
        }
        for (fname, _) in fields {
            if !inst.fields.iter().any(|(n, _)| n == fname) {
                return Err(CompileError::new(line, format!("struct '{}' has no field '{}'", name, fname)));
            }
        }
        Ok((format!("((VT_{}){{ {} }})", key, inits.join(", ")), Ty::Struct(key)))
    }

    fn compile_new(&mut self, ctx: &mut FnCtx, out: &mut String, class: &str, type_args: &[AstType], args: &[CallArg], line: usize) -> Result<(String, Ty), CompileError> {
        let targs: Vec<Ty> = type_args.iter().map(|t| self.resolve_type(t, &ctx.subst, line)).collect::<Result<_, _>>()?;
        // Built-in generic List<T>.
        if class == "List" || class == "Vec" {
            if targs.len() != 1 {
                return Err(CompileError::new(line, "List<T>() needs one type argument, for example new List<int>()"));
            }
            if !args.is_empty() {
                return Err(CompileError::new(line, "List<T>() takes no arguments"));
            }
            let ty = Ty::List(Box::new(targs[0].clone()));
            self.ensure_list_type(&ty);
            let newfn = self.list_fn(&targs[0], "new");
            return Ok((format!("{}()", newfn), ty));
        }
        let def = self.class_defs.get(class).cloned().ok_or_else(|| CompileError::new(line, format!("unknown class '{}'", class)))?;
        if def.type_params.len() != targs.len() {
            if def.type_params.is_empty() {
                return Err(CompileError::new(line, format!("class '{}' is not generic; remove the type arguments", class)));
            }
            return Err(CompileError::new(line, format!("class '{}' needs {} type argument(s), e.g. new {}<{}>()", class, def.type_params.len(), class, def.type_params.join(", "))));
        }
        let key = self.ensure_class(class, &targs, line)?;
        let inst = self.classes.get(&key).cloned().unwrap();
        let init_params: Vec<Param> = inst.init.as_ref().map(|m| m.params.clone()).unwrap_or_default();
        let slots = bind_args(args, &init_params.iter().map(|p| p.name.clone()).collect::<Vec<_>>(), line)?;
        let mut cargs = vec![];
        for (i, p) in init_params.iter().enumerate() {
            let at = p.ty.as_ref().ok_or_else(|| CompileError::new(p.line, "constructor parameters need type annotations"))?;
            let pty = self.resolve_type(at, &inst.subst, p.line)?;
            let expr = match &slots[i] {
                Some(a) => a.value.clone(),
                None => p.default.clone().ok_or_else(|| CompileError::new(line, format!("missing argument '{}' in new {}", p.name, class)))?,
            };
            let (c, t) = self.compile_expr(ctx, out, &expr)?;
            let cc = self.coerce(&c, &t, &pty, expr.line())?;
            cargs.push(cc);
        }
        Ok((format!("vnew_{}({})", key, cargs.join(", ")), Ty::Class(key)))
    }

    // ---------- statements ----------

    pub(crate) fn compile_stmt(&mut self, ctx: &mut FnCtx, out: &mut String, stmt: &Stmt, indent: usize) -> Result<(), CompileError> {
        let pad = "  ".repeat(indent);
        match stmt {
            Stmt::Let { name, ty, init, mutable, line } => {
                if ctx.top_main && self.top_globals_init.contains(name) && ctx.scopes.len() == 1 && !ctx.lookup(name).is_some() {
                    let g = self.globals.get(name).cloned().unwrap();
                    if let Ty::Array(elem, n) = &g.ty {
                        let items = match init {
                            Some(Expr::ArrayLit { items, .. }) => items,
                            _ => return Err(CompileError::new(*line, "top-level array globals need an array literal initializer")),
                        };
                        if items.len() != *n { return Err(CompileError::new(*line, "array initializer length mismatch")); }
                        for (i, it) in items.iter().enumerate() {
                            let (ic, it_t) = self.compile_expr(ctx, out, it)?;
                            let cc = self.coerce(&ic, &it_t, elem, it.line())?;
                            out.push_str(&format!("{}vg_{}[{}] = {};\n", pad, c_ident(name), i, cc));
                        }
                        return Ok(());
                    }
                    let code = if let Some(init) = init {
                        let (c, t) = self.compile_expr(ctx, out, init)?;
                        self.coerce(&c, &t, &g.ty, *line)?
                    } else {
                        g.ty.zero_value()
                    };
                    out.push_str(&format!("{}vg_{} = {};\n", pad, c_ident(name), code));
                    return Ok(());
                }
                let mut decl_arr: Option<(Ty, usize, Vec<Expr>)> = None;
                let (cname, vty) = if let Some(annot) = ty {
                    let want = self.resolve_type(annot, &ctx.subst, *line)?;
                    let (c, t) = if let Some(init) = init {
                        let (c0, t0) = self.compile_expr(ctx, out, init)?;
                        if let Expr::ArrayLit { items, .. } = init {
                            if let Ty::Array(elem, n) = t0.clone() {
                                if want != *elem {
                                    return Err(CompileError::new(*line, format!("array element type mismatch: expected {}, found {}", want.display(), elem.display())));
                                }
                                decl_arr = Some(((*elem).clone(), n, items.clone()));
                                let mut parts = vec![];
                                for it in items {
                                    let (ic, it_t) = self.compile_expr(ctx, out, it)?;
                                    parts.push(self.coerce(&ic, &it_t, &want, it.line())?);
                                }
                                (format!("{{ {} }}", parts.join(", ")), t0)
                            } else {
                                return Err(CompileError::new(*line, "array initializer expected"));
                            }
                        } else {
                            (self.coerce(&c0, &t0, &want, *line)?, want)
                        }
                    } else {
                        (want.zero_value(), want)
                    };
                    (c, t)
                } else if let Some(init) = init {
                    if let Expr::ArrayLit { items, .. } = init {
                        let (_, t0) = self.compile_expr(ctx, out, init)?;
                        if let Ty::Array(elem, n) = t0.clone() {
                            decl_arr = Some(((*elem).clone(), n, items.clone()));
                        }
                        (String::new(), t0)
                    } else {
                        self.compile_expr(ctx, out, init)?
                    }
                } else {
                    return Err(CompileError::new(*line, format!("let '{}' needs a type annotation or initializer", name)));
                };
                if let Some((elem, n, items)) = decl_arr {
                    let mut parts = vec![];
                    for it in &items {
                        let (ic, it_t) = self.compile_expr(ctx, out, it)?;
                        parts.push(self.coerce(&ic, &it_t, &elem, it.line())?);
                    }
                    out.push_str(&format!("{}{} v_{}[{}] = {{ {} }};\n", pad, elem.c_type(), c_ident(name), n, parts.join(", ")));
                    ctx.declare(name, vty, *mutable).map_err(|e| CompileError::new(*line, e.message))?;
                    return Ok(());
                }
                out.push_str(&format!("{}{} v_{} = {};\n", pad, vty.c_type(), c_ident(name), cname));
                ctx.declare(name, vty, *mutable).map_err(|e| CompileError::new(*line, e.message))?;
                Ok(())
            }
            Stmt::Const { name, ty, init, line } => {
                if ctx.top_main && self.top_globals_init.contains(name) && ctx.scopes.len() == 1 && ctx.lookup(name).is_none() {
                    let g = self.globals.get(name).cloned().unwrap();
                    let (c, t) = self.compile_expr(ctx, out, init)?;
                    let cc = self.coerce(&c, &t, &g.ty, *line)?;
                    out.push_str(&format!("{}vg_{} = {};\n", pad, c_ident(name), cc));
                    return Ok(());
                }
                let vty = if let Some(at) = ty {
                    self.resolve_type(at, &ctx.subst, *line)?
                } else {
                    let (_, t) = self.compile_expr(ctx, out, init)?;
                    t
                };
                let (c0, t0) = self.compile_expr(ctx, out, init)?;
                let c = self.coerce(&c0, &t0, &vty, *line)?;
                out.push_str(&format!("{}const {} v_{} = {};\n", pad, vty.c_type(), c_ident(name), c));
                ctx.declare(name, vty, false).map_err(|e| CompileError::new(*line, e.message))?;
                Ok(())
            }
            Stmt::Assign { target, op, value, line } => self.compile_assign(ctx, out, target, *op, value, *line, indent),
            Stmt::Expr { expr, print, line } => {
                if *print {
                    let (c, t) = self.compile_expr(ctx, out, expr)?;
                    out.push_str(&format!("{}{};\n", pad, self.print_call(&c, &t, *line)?));
                } else {
                    let (c, _t) = self.compile_expr(ctx, out, expr)?;
                    out.push_str(&format!("{}(void)({});\n", pad, c));
                }
                Ok(())
            }
            Stmt::Return { value, line } => {
                if ctx.ret_ty == Ty::Void {
                    if let Some(v) = value {
                        // Allow returning a void expression result.
                        let (c, t) = self.compile_expr(ctx, out, v)?;
                        if t != Ty::Void {
                            return Err(CompileError::new(*line, format!("cannot return {} from a void function", t.display())));
                        }
                        out.push_str(&format!("{}{};\n{}return;\n", pad, c, pad));
                    } else {
                        out.push_str(&format!("{}return;\n", pad));
                    }
                } else {
                    let v = value.as_ref().ok_or_else(|| CompileError::new(*line, "this function must return a value"))?;
                    let (c, t) = self.compile_expr(ctx, out, v)?;
                    let rty = ctx.ret_ty.clone();
                    let cc = self.coerce(&c, &t, &rty, *line)?;
                    out.push_str(&format!("{}return {};\n", pad, cc));
                }
                Ok(())
            }
            Stmt::If { cond, then, els, line } => {
                let (cc, ct) = self.compile_expr(ctx, out, cond)?;
                let cc = self.coerce(&cc, &ct, &Ty::Bool, *line)?;
                out.push_str(&format!("{}if ({}) {{\n", pad, cc));
                ctx.push();
                for s in then { self.compile_stmt(ctx, out, s, indent + 1)?; }
                ctx.pop();
                if let Some(els) = els {
                    out.push_str(&format!("{}}} else {{\n", pad));
                    ctx.push();
                    for s in els { self.compile_stmt(ctx, out, s, indent + 1)?; }
                    ctx.pop();
                }
                out.push_str(&format!("{}}}\n", pad));
                Ok(())
            }
            Stmt::While { cond, body, line } => {
                let (cc, ct) = self.compile_expr(ctx, out, cond)?;
                let cc = self.coerce(&cc, &ct, &Ty::Bool, *line)?;
                out.push_str(&format!("{}while ({}) {{\n", pad, cc));
                ctx.push(); ctx.loop_depth += 1;
                for s in body { self.compile_stmt(ctx, out, s, indent + 1)?; }
                ctx.loop_depth -= 1; ctx.pop();
                out.push_str(&format!("{}}}\n", pad));
                Ok(())
            }
            Stmt::Loop { body, .. } => {
                out.push_str(&format!("{}for (;;) {{\n", pad));
                ctx.push(); ctx.loop_depth += 1;
                for s in body { self.compile_stmt(ctx, out, s, indent + 1)?; }
                ctx.loop_depth -= 1; ctx.pop();
                out.push_str(&format!("{}}}\n", pad));
                Ok(())
            }
            Stmt::ForRange { var, start, end, inclusive, body, line } => {
                let (sc, st) = self.compile_expr(ctx, out, start)?;
                let sc = self.coerce(&sc, &st, &Ty::Int, *line)?;
                let (ec, et) = self.compile_expr(ctx, out, end)?;
                let ec = self.coerce(&ec, &et, &Ty::Int, *line)?;
                let cvar = format!("v_{}", c_ident(var));
                out.push_str(&format!("{}for (int64_t {} = {}; {} {} {}; {}++) {{\n", pad, cvar, sc, cvar, if *inclusive { "<=" } else { "<" }, ec, cvar));
                ctx.push();
                ctx.declare(var, Ty::Int, false).map_err(|e| CompileError::new(*line, e.message))?;
                ctx.loop_depth += 1;
                for s in body { self.compile_stmt(ctx, out, s, indent + 1)?; }
                ctx.loop_depth -= 1; ctx.pop();
                out.push_str(&format!("{}}}\n", pad));
                Ok(())
            }
            Stmt::Break { line } => {
                if ctx.loop_depth == 0 { return Err(CompileError::new(*line, "'break' is only allowed inside a loop")); }
                out.push_str(&format!("{}break;\n", pad));
                Ok(())
            }
            Stmt::Continue { line } => {
                if ctx.loop_depth == 0 { return Err(CompileError::new(*line, "'continue' is only allowed inside a loop")); }
                out.push_str(&format!("{}continue;\n", pad));
                Ok(())
            }
            Stmt::Unsafe { body, .. } => {
                out.push_str(&format!("{}{{\n", pad));
                ctx.push(); ctx.unsafe_depth += 1;
                for s in body { self.compile_stmt(ctx, out, s, indent + 1)?; }
                ctx.unsafe_depth -= 1; ctx.pop();
                out.push_str(&format!("{}}}\n", pad));
                Ok(())
            }
            Stmt::Block(body) => {
                out.push_str(&format!("{}{{\n", pad));
                ctx.push();
                for s in body { self.compile_stmt(ctx, out, s, indent + 1)?; }
                ctx.pop();
                out.push_str(&format!("{}}}\n", pad));
                Ok(())
            }
        }
    }

    pub(crate) fn print_call(&self, code: &str, ty: &Ty, line: usize) -> Result<String, CompileError> {
        match ty {
            Ty::Str => Ok(format!("vsp_print_s({})", code)),
            Ty::Int => Ok(format!("vsp_print_i({})", code)),
            Ty::Float => Ok(format!("vsp_print_f({})", code)),
            Ty::Bool => Ok(format!("vsp_print_b({})", code)),
            Ty::Void => Ok(format!("(void)({})", code)),
            Ty::Null => Ok("vsp_print_s(\"null\")".into()),
            _ => Err(CompileError::new(line, format!("cannot print a value of type {}", ty.display()))),
        }
    }

    fn compile_assign(&mut self, ctx: &mut FnCtx, out: &mut String, target: &Expr, op: AssignOp, value: &Expr, line: usize, indent: usize) -> Result<(), CompileError> {
        let pad = "  ".repeat(indent);
        // Ultra-simple built-in switches.
        if let Expr::Ident(name) = target {
            if name == "ui" || name == "game" {
                let (vc, vt) = self.compile_expr(ctx, out, value)?;
                let vc = self.coerce(&vc, &vt, &Ty::Bool, line)?;
                let f = if name == "ui" { "vsp_set_ui" } else { "vsp_set_game" };
                out.push_str(&format!("{}{}({});\n", pad, f, vc));
                return Ok(());
            }
        }
        if let Expr::Call { callee, args, .. } = target {
            if let Expr::Ident(fname) = callee.as_ref() {
                if fname == "fullscreentoggle" {
                    if args.len() != 1 || args[0].name.is_some() {
                        return Err(CompileError::new(line, "fullscreentoggle(key) takes one key argument, e.g. fullscreentoggle(f11) = true"));
                    }
                    let key = self.compile_key_expr(&args[0].value, line)?;
                    let (vc, vt) = self.compile_expr(ctx, out, value)?;
                    let vc = self.coerce(&vc, &vt, &Ty::Bool, line)?;
                    out.push_str(&format!("{}vsp_set_fullscreen_key({}, {});\n", pad, key, vc));
                    return Ok(());
                }
            }
        }
        if op == AssignOp::Set {
            // Implicit declaration of a new local variable when assigning to an unknown identifier.
            if let Expr::Ident(name) = target {
                if ctx.lookup(name).is_none() && !self.globals.contains_key(name) {
                    let (vc, vt) = self.compile_expr(ctx, out, value)?;
                    out.push_str(&format!("{}{} v_{} = {};\n", pad, vt.c_type(), c_ident(name), vc));
                    ctx.declare(name, vt, true).map_err(|e| CompileError::new(line, e.message))?;
                    return Ok(());
                }
            }
            // Widget properties.
            if let Expr::Field { obj, name, .. } = target {
                if name == "text" || name == "color" || name == "visible" {
                    let (oc, ot) = self.compile_expr(ctx, out, obj)?;
                    if ot == Ty::Widget {
                        let (vc, vt) = self.compile_expr(ctx, out, value)?;
                        if name == "text" {
                            let vc = self.coerce(&vc, &vt, &Ty::Str, line)?;
                            out.push_str(&format!("{}vsp_ui_settext({}, {});\n", pad, oc, vc));
                        } else if name == "color" {
                            let vc = self.coerce(&vc, &vt, &Ty::Str, line)?;
                            out.push_str(&format!("{}vsp_ui_setcolor({}, {});\n", pad, oc, vc));
                        } else {
                            let vc = self.coerce(&vc, &vt, &Ty::Bool, line)?;
                            out.push_str(&format!("{}vsp_ui_show({}, {});\n", pad, oc, vc));
                        }
                        return Ok(());
                    }
                }
                // List .length? not assignable. Class/struct field handled below by generic path.
            }
            let (vcode, vty) = self.compile_expr(ctx, out, value)?;
            self.emit_store(ctx, out, target, &vcode, &vty, line, indent, true)?;
            return Ok(());
        }
        // Compound assignment: read, combine, store.
        let (cur_code, cur_ty) = self.compile_expr(ctx, out, target)?;
        let (rhs_code, rhs_ty) = self.compile_expr(ctx, out, value)?;
        let (lc, lt, rc, rt) = if let Expr::Ident(n) = target {
            (format!("v_{}", c_ident(n)), cur_ty.clone(), rhs_code, rhs_ty.clone())
        } else {
            (cur_code.clone(), cur_ty.clone(), rhs_code, rhs_ty.clone())
        };
        let bin = match op { AssignOp::Add => BinOp::Add, AssignOp::Sub => BinOp::Sub, AssignOp::Mul => BinOp::Mul, AssignOp::Div => BinOp::Div, AssignOp::Mod => BinOp::Mod, AssignOp::Set => unreachable!() };
        let combined = match bin {
            BinOp::Add if lt == Ty::Str || rt == Ty::Str => {
                let l = self.as_string(&lc, &lt, line)?;
                let r = self.as_string(&rc, &rt, line)?;
                (format!("vsp_concat({}, {})", l, r), Ty::Str)
            }
            _ => {
                if !lt.is_numeric() || !rt.is_numeric() {
                    return Err(CompileError::new(line, format!("compound assignment needs numbers, found {} and {}", lt.display(), rt.display())));
                }
                let isf = lt == Ty::Float || rt == Ty::Float;
                let l = if isf && lt == Ty::Int { format!("((double)({}))", lc) } else { lc };
                let r = if isf && rt == Ty::Int { format!("((double)({}))", rc) } else { rc };
                let c = match (bin, isf) {
                    (BinOp::Add, _) => format!("(({}) + ({}))", l, r),
                    (BinOp::Sub, _) => format!("(({}) - ({}))", l, r),
                    (BinOp::Mul, _) => format!("(({}) * ({}))", l, r),
                    (BinOp::Div, _) => format!("(({}) / ({}))", l, r),
                    (BinOp::Mod, true) => format!("fmod(({}), ({}))", l, r),
                    (BinOp::Mod, false) => format!("(({}) % ({}))", l, r),
                    _ => unreachable!(),
                };
                (c, if isf { Ty::Float } else { Ty::Int })
            }
        };
        self.emit_store(ctx, out, target, &combined.0, &combined.1, line, indent, false)?;
        Ok(())
    }

    fn emit_store(&mut self, ctx: &mut FnCtx, out: &mut String, target: &Expr, value_code: &str, value_ty: &Ty, line: usize, indent: usize, _declared: bool) -> Result<(), CompileError> {
        let pad = "  ".repeat(indent);
        match target {
            Expr::Ident(name) => {
                if let Some(v) = ctx.lookup(name).cloned() {
                    if !v.mutable {
                        return Err(CompileError::new(line, format!("cannot assign to '{}' because it is a let/const binding; use var to make it mutable", name)));
                    }
                    let vc = self.coerce(value_code, value_ty, &v.ty, line)?;
                    out.push_str(&format!("{}v_{} = {};\n", pad, c_ident(name), vc));
                    Ok(())
                } else if let Some(g) = self.globals.get(name).cloned() {
                    if !g.mutable {
                        return Err(CompileError::new(line, format!("cannot assign to global '{}' because it is not var", name)));
                    }
                    let vc = self.coerce(value_code, value_ty, &g.ty, line)?;
                    out.push_str(&format!("{}vg_{} = {};\n", pad, c_ident(name), vc));
                    Ok(())
                } else {
                    Err(CompileError::new(line, format!("undefined variable '{}'", name)))
                }
            }
            Expr::Field { obj, name, .. } => {
                let (oc, ot) = self.compile_expr(ctx, out, obj)?;
                match ot {
                    Ty::Struct(key) => {
                        let inst = self.structs.get(&key).cloned().ok_or_else(|| CompileError::new(line, "unknown struct"))?;
                        let (_, fty) = inst.fields.iter().find(|(n, _)| n == name).ok_or_else(|| CompileError::new(line, format!("struct '{}' has no field '{}'", key, name)))?;
                        let vc = self.coerce(value_code, value_ty, fty, line)?;
                        out.push_str(&format!("{}({}).f_{} = {};\n", pad, oc, c_ident(name), vc));
                        Ok(())
                    }
                    Ty::Class(key) => {
                        let inst = self.classes.get(&key).cloned().ok_or_else(|| CompileError::new(line, "unknown class"))?;
                        let f = inst.fields.iter().find(|f| f.name.as_str() == name.as_str()).ok_or_else(|| CompileError::new(line, format!("class '{}' has no field '{}'", key, name)))?;
                        let vc = self.coerce(value_code, value_ty, &f.ty, line)?;
                        out.push_str(&format!("{}({})->f_{} = {};\n", pad, oc, c_ident(name), vc));
                        Ok(())
                    }
                    Ty::Widget if name == "text" || name == "color" || name == "visible" => {
                        let vc = match name.as_str() {
                            "text" => { let x = self.coerce(value_code, value_ty, &Ty::Str, line)?; format!("vsp_ui_settext({}, {})", oc, x) }
                            "color" => { let x = self.coerce(value_code, value_ty, &Ty::Str, line)?; format!("vsp_ui_setcolor({}, {})", oc, x) }
                            _ => { let x = self.coerce(value_code, value_ty, &Ty::Bool, line)?; format!("vsp_ui_show({}, {})", oc, x) }
                        };
                        out.push_str(&format!("{}{};\n", pad, vc));
                        Ok(())
                    }
                    other => Err(CompileError::new(line, format!("cannot assign a field on {}", other.display()))),
                }
            }
            Expr::Index { obj, index, .. } => {
                let (oc, ot) = self.compile_expr(ctx, out, obj)?;
                let (ic, it) = self.compile_expr(ctx, out, index)?;
                let ic = self.coerce(&ic, &it, &Ty::Int, line)?;
                match ot {
                    Ty::List(elem) => {
                        self.ensure_list_type(&Ty::List(elem.clone()));
                        let vc = self.coerce(value_code, value_ty, &elem, line)?;
                        out.push_str(&format!("{}{}({}, {}, {});\n", pad, self.list_fn(&elem, "set"), oc, ic, vc));
                        Ok(())
                    }
                    Ty::Array(elem, _) => {
                        let vc = self.coerce(value_code, value_ty, &elem, line)?;
                        out.push_str(&format!("{}({})[{}] = {};\n", pad, oc, ic, vc));
                        Ok(())
                    }
                    other => Err(CompileError::new(line, format!("cannot assign into {}", other.display()))),
                }
            }
            Expr::Unary { op: UnOp::Deref, expr, .. } => {
                if ctx.unsafe_depth == 0 {
                    return Err(CompileError::new(line, "writing through a pointer is only allowed inside an unsafe block"));
                }
                let (pc, pt) = self.compile_expr(ctx, out, expr)?;
                match pt {
                    Ty::Ptr(inner) => {
                        let vc = self.coerce(value_code, value_ty, &inner, line)?;
                        out.push_str(&format!("{}(*({})) = {};\n", pad, pc, vc));
                        Ok(())
                    }
                    other => Err(CompileError::new(line, format!("cannot assign through {}", other.display()))),
                }
            }
            _ => Err(CompileError::new(line, "invalid assignment target")),
        }
    }

    pub(crate) fn compile_key_expr(&mut self, expr: &Expr, line: usize) -> Result<String, CompileError> {
        if let Expr::Ident(name) = expr {
            if let Some(k) = key_code(name) {
                return Ok(k.to_string());
            }
            return Err(CompileError::new(line, format!("unknown key name '{}' (use f1..f12, escape, space, enter, anykey, w, a, s, d, arrows)", name)));
        }
        let mut tmp = String::new();
        let mut ctx = FnCtx::new(Ty::Void);
        let (c, t) = self.compile_expr(&mut ctx, &mut tmp, expr)?;
        let cc = self.coerce(&c, &t, &Ty::Int, line)?;
        Ok(cc)
    }

    // ---------- jobs ----------

    fn compile_fn_job(&mut self, job: &FnJob) -> Result<(), CompileError> {
        let f = &job.def;
        if f.is_async && f.ret.as_ref().is_none() {
            // async void is fine
        }
        let mut param_types = vec![];
        let mut params_c = vec![];
        for p in &f.params {
            let at = p.ty.as_ref().ok_or_else(|| CompileError::new(p.line, format!("parameter '{}' of '{}' needs a type annotation", p.name, f.name)))?;
            let ty = self.resolve_type(at, &job.subst, p.line)?;
            param_types.push((p.name.clone(), ty.clone()));
            params_c.push(format!("{} v_{}", ty.c_type(), c_ident(&p.name)));
        }
        let ret_ty = match &f.ret {
            Some(at) => self.resolve_type(at, &job.subst, f.line)?,
            None => Ty::Void,
        };
        if f.is_async {
            let suffix = ret_ty.task_suffix().ok_or_else(|| CompileError::new(f.line, format!("async function '{}' cannot return {} (supported: int, float, bool, string, void)", f.name, ret_ty.display())))?;
            let _ = suffix;
        }
        let cret = if f.is_async { "VspTask*".to_string() } else { ret_ty.c_type() };
        let proto_params = if params_c.is_empty() { "void".to_string() } else { params_c.join(", ") };
        self.fn_protos.push(format!("static {} {}({});", cret, job.cname, proto_params));
        let mut ctx = FnCtx::new(ret_ty.clone());
        ctx.subst = job.subst.clone();
        ctx.type_params = f.type_params.clone();
        for (name, ty) in &param_types {
            ctx.declare(name, ty.clone(), false).map_err(|e| CompileError::new(f.line, e.message))?;
        }
        let mut body = String::new();
        for st in &f.body {
            self.compile_stmt(&mut ctx, &mut body, st, 1)?;
        }
        if f.is_async {
            self.emit_async_wrapper(&job.cname, None, &param_types, &ret_ty, &body);
        } else {
            let mut s = format!("static {} {}({}) {{\n", ret_ty.c_type(), job.cname, proto_params);
            s.push_str(&body);
            s.push_str("}\n");
            self.fn_bodies.push(s);
        }
        Ok(())
    }

    fn compile_method_job(&mut self, job: &MethodJob) -> Result<(), CompileError> {
        let inst = self.classes.get(&job.owner_key).cloned().ok_or_else(|| CompileError::new(job.method.line, "internal: unknown class for method"))?;
        let m = &job.method;
        if !m.type_params.is_empty() {
            return Err(CompileError::new(m.line, "generic methods are not supported in v0.1; make the class generic instead"));
        }
        let mut param_types = vec![];
        let mut params_c = vec![format!("VC_{}* v_self", inst.key)];
        let mut ctx = FnCtx::new(Ty::Void);
        ctx.subst = job.subst.clone();
        ctx.self_ty = Some(Ty::Class(job.owner_key.clone()));
        ctx.declare("self", Ty::Class(job.owner_key.clone()), true).map_err(|e| CompileError::new(m.line, e.message))?;
        for p in &m.params {
            let at = p.ty.as_ref().ok_or_else(|| CompileError::new(p.line, format!("parameter '{}' of method '{}' needs a type annotation", p.name, m.name)))?;
            let ty = self.resolve_type(at, &job.subst, p.line)?;
            param_types.push((p.name.clone(), ty.clone()));
            params_c.push(format!("{} v_{}", ty.c_type(), c_ident(&p.name)));
            ctx.declare(&p.name, ty, false).map_err(|e| CompileError::new(m.line, e.message))?;
        }
        let ret_ty = match &m.ret {
            Some(at) => self.resolve_type(at, &job.subst, m.line)?,
            None => Ty::Void,
        };
        if m.is_async && ret_ty.task_suffix().is_none() {
            return Err(CompileError::new(m.line, "async methods must return int, float, bool, string, or void"));
        }
        ctx.ret_ty = ret_ty.clone();
        let mut body = String::new();
        for st in &m.body {
            self.compile_stmt(&mut ctx, &mut body, st, 1)?;
        }
        let params_joined = params_c.join(", ");
        if m.is_async {
            self.emit_async_wrapper(&job.cname, Some(&format!("VC_{}* v_self", inst.key)), &param_types, &ret_ty, &body);
        } else {
            let mut s = format!("static {} {}({}) {{\n", ret_ty.c_type(), job.cname, params_joined);
            s.push_str(&body);
            s.push_str("}\n");
            self.fn_bodies.push(s);
        }
        Ok(())
    }

    pub(crate) fn emit_async_wrapper(&mut self, cname: &str, self_param: Option<&str>, params: &[(String, Ty)], ret: &Ty, body: &str) {
        let mut sig_parts = vec![];
        if let Some(sp) = self_param { sig_parts.push(sp.to_string()); }
        for (n, t) in params { sig_parts.push(format!("{} v_{}", t.c_type(), c_ident(n))); }
        let param_sig = if sig_parts.is_empty() { "void".into() } else { sig_parts.join(", ") };
        let def_sig = if params.is_empty() { "void".into() } else { params.iter().map(|(n, t)| format!("{} v_{}", t.c_type(), c_ident(n))).collect::<Vec<_>>().join(", ") };
        let mut impl_fn = format!("static {} {}_impl({}) {{\n{}}}\n", ret.c_type(), cname, param_sig, body);
        let mut arg_fields = vec!["VspTask* task;".to_string()];
        if self_param.is_some() { arg_fields.push("void* self;".to_string()); }
        for (n, t) in params { arg_fields.push(format!("{} a_{};", t.c_type(), c_ident(n))); }
        impl_fn.push_str(&format!("typedef struct {{ {} }} VspArgs_{};\n", arg_fields.join(" "), cname));
        let mut call_args = vec![];
        if self_param.is_some() { call_args.push("a->self".to_string()); }
        for (n, _) in params { call_args.push(format!("a->a_{}", c_ident(n))); }
        let call_args = call_args.join(", ");
        let suffix = ret.task_suffix().unwrap_or("void");
        let mut thunk = format!("static void* VspThunk_{}(void* p) {{\n  VspArgs_{}* a = (VspArgs_{}*)p;\n  VspTask* t = a->task;\n", cname, cname, cname);
        match suffix {
            "void" => thunk.push_str(&format!("  {}_impl({});\n", cname, call_args)),
            "i" | "b" => thunk.push_str(&format!("  vsp_task_set_i(t, (int64_t){}_impl({}));\n", cname, call_args)),
            "f" => thunk.push_str(&format!("  vsp_task_set_f(t, {}_impl({}));\n", cname, call_args)),
            "s" => thunk.push_str(&format!("  vsp_task_set_p(t, (void*){}_impl({}));\n", cname, call_args)),
            _ => {}
        }
        thunk.push_str("  free(a);\n  return NULL;\n}\n");
        let wrapper_def_sig = if sig_parts.is_empty() { "void".to_string() } else { sig_parts.join(", ") };
        let _ = def_sig;
        let mut assigns = String::new();
        if self_param.is_some() { assigns.push_str("  a->self = (void*)v_self;\n"); }
        for (n, _) in params { assigns.push_str(&format!("  a->a_{} = v_{};\n", c_ident(n), c_ident(n))); }
        let wrapper = format!(
            "static VspTask* {}({}) {{\n  VspTask* t = vsp_task_new();\n  VspArgs_{}* a = (VspArgs_{}*)calloc(1, sizeof(VspArgs_{}));\n  a->task = t;\n{}  vsp_task_start(t, VspThunk_{}, a);\n  return t;\n}}\n",
            cname, wrapper_def_sig, cname, cname, cname, assigns, cname
        );
        self.fn_bodies.push(impl_fn + &thunk + &wrapper);
    }

    fn compile_ctor_job(&mut self, key: &str) -> Result<(), CompileError> {
        let inst = self.classes.get(key).cloned().ok_or_else(|| CompileError::new(0, "internal: unknown class for constructor"))?;
        let mut ctx = FnCtx::new(Ty::Void);
        ctx.subst = inst.subst.clone();
        ctx.self_ty = Some(Ty::Class(key.to_string()));
        ctx.declare("self", Ty::Class(key.to_string()), true).map_err(|e| CompileError::new(0, e.message))?;
        let mut params_c = vec![];
        if let Some(init) = &inst.init {
            for p in &init.params {
                let at = p.ty.as_ref().ok_or_else(|| CompileError::new(p.line, "constructor parameters need types"))?;
                let ty = self.resolve_type(at, &inst.subst, p.line)?;
                params_c.push(format!("{} v_{}", ty.c_type(), c_ident(&p.name)));
                ctx.declare(&p.name, ty, false).map_err(|e| CompileError::new(p.line, e.message))?;
            }
        }
        let sig = if params_c.is_empty() { "void".to_string() } else { params_c.join(", ") };
        let mut body = format!("static VC_{}* vnew_{}({}) {{\n  VC_{}* v_self = (VC_{}*)calloc(1, sizeof(VC_{}));\n", key, key, sig, key, key, key);
        for f in &inst.fields {
            let val = if let Some(d) = &f.default {
                let mut tmp = String::new();
                let (c, t) = self.compile_expr(&mut ctx, &mut tmp, d)?;
                body.push_str(&tmp);
                self.coerce(&c, &t, &f.ty, d.line())?
            } else {
                f.ty.zero_value()
            };
            body.push_str(&format!("  v_self->f_{} = {};\n", c_ident(&f.name), val));
        }
        if let Some(init) = &inst.init {
            for st in &init.body {
                self.compile_stmt(&mut ctx, &mut body, st, 1)?;
            }
        }
        body.push_str("  return v_self;\n}\n");
        self.fn_bodies.push(body);
        Ok(())
    }

    // ---------- final assembly ----------

    fn assemble(&self) -> String {
        let mut c = String::new();
        c.push_str("/* Generated by the Vesper AOT compiler. Do not edit. */\n");
        c.push_str("#include \"vesper_runtime.h\"\n#include <stdint.h>\n#include <string.h>\n\n");
        // Forward declarations for all structs/classes.
        for key in &self.struct_names {
            c.push_str(&format!("typedef struct VT_{} VT_{};\n", key, key));
        }
        for key in &self.class_names {
            c.push_str(&format!("typedef struct VC_{} VC_{};\n", key, key));
        }
        c.push('\n');
        // Struct definitions. Order: emit those whose by-value dependencies are already emitted.
        let mut emitted: HashSet<String> = HashSet::new();
        let mut remaining: Vec<String> = self.struct_names.clone();
        let mut guard = 0;
        while !remaining.is_empty() && guard < 10000 {
            guard += 1;
            let mut progress = false;
            let mut next = vec![];
            for key in remaining {
                let inst = self.structs.get(&key).unwrap();
                let ready = inst.fields.iter().all(|(_, t)| match t {
                    Ty::Struct(dep) if dep != &key => emitted.contains(dep),
                    _ => true,
                });
                if ready {
                    let fields = inst.fields.iter().map(|(n, t)| format!("  {} f_{};", t.c_type(), c_ident(n))).collect::<Vec<_>>().join("\n");
                    c.push_str(&format!("struct VT_{} {{\n{}\n}};\n", key, fields));
                    emitted.insert(key);
                    progress = true;
                } else {
                    next.push(key);
                }
            }
            remaining = next;
            if !progress {
                // Break cycles by emitting as-is; C will report a useful diagnostic.
                for key in remaining {
                    let inst = &self.structs[&key];
                    let fields = inst.fields.iter().map(|(n, t)| format!("  {} f_{};", t.c_type(), c_ident(n))).collect::<Vec<_>>().join("\n");
                    c.push_str(&format!("struct VT_{} {{\n{}\n}};\n", key, fields));
                }
                break;
            }
        }
        c.push('\n');
        for key in &self.class_names {
            let inst = &self.classes[key];
            let fields = inst.fields.iter().map(|f| format!("  {} f_{};", f.ty.c_type(), c_ident(&f.name))).collect::<Vec<_>>().join("\n");
            c.push_str(&format!("struct VC_{} {{\n{}\n}};\n", key, if fields.is_empty() { "  int _empty;".to_string() } else { fields }));
        }
        c.push('\n');
        // Typed list helpers.
        for elem in &self.list_types {
            let m = elem.mangle();
            let ct = elem.c_type();
            let z = elem.zero_value();
            c.push_str(&format!(
                "typedef struct VspList_{m} {{ {ct}* data; int64_t len; int64_t cap; }} VspList_{m};\n\
                 static VspList_{m}* vsp_list_{m}_new(void) {{ return (VspList_{m}*)calloc(1, sizeof(VspList_{m})); }}\n\
                 static void vsp_list_{m}_push(VspList_{m}* l, {ct} v) {{ if (l->len >= l->cap) {{ l->cap = l->cap ? l->cap * 2 : 8; l->data = ({ct}*)realloc(l->data, sizeof({ct}) * (size_t)l->cap); }} l->data[l->len++] = v; }}\n\
                 static {ct} vsp_list_{m}_pop(VspList_{m}* l) {{ return l->len > 0 ? l->data[--l->len] : ({ct})({z}); }}\n\
                 static {ct} vsp_list_{m}_get(VspList_{m}* l, int64_t i) {{ return (l && i >= 0 && i < l->len) ? l->data[i] : ({ct})({z}); }}\n\
                 static void vsp_list_{m}_set(VspList_{m}* l, int64_t i, {ct} v) {{ if (l && i >= 0 && i < l->len) l->data[i] = v; }}\n\
                 static int64_t vsp_list_{m}_len(VspList_{m}* l) {{ return l ? l->len : 0; }}\n\
                 static void vsp_list_{m}_clear(VspList_{m}* l) {{ if (l) l->len = 0; }}\n",
                m = m, ct = ct, z = z
            ));
        }
        c.push('\n');
        // Global declarations.
        let mut gnames: Vec<&String> = self.globals.keys().collect();
        gnames.sort();
        for name in gnames {
            let g = &self.globals[name];
            if let Ty::Array(elem, n) = &g.ty {
                c.push_str(&format!("static {} vg_{}[{}];\n", elem.c_type(), c_ident(name), n));
            } else {
                c.push_str(&format!("static {} vg_{};\n", g.ty.c_type(), c_ident(name)));
            }
        }
        c.push('\n');
        // Function prototypes.
        let mut seen_protos: HashSet<String> = HashSet::new();
        for p in &self.fn_protos {
            if seen_protos.insert(p.clone()) {
                c.push_str(p);
                c.push('\n');
            }
        }
        c.push('\n');
        for b in &self.fn_bodies {
            c.push_str(b);
            c.push('\n');
        }
        c.push_str("int main(int argc, char** argv) {\n  vsp_runtime_init(argc, argv);\n");
        c.push_str(&self.main_body);
        c.push_str("  if (!vsp_headless(argc, argv) && vsp_ui_has_window()) { return vsp_ui_run(); }\n  return 0;\n}\n");
        c
    }
}

// ---------- shared helpers ----------

pub(crate) fn c_ident(name: &str) -> String {
    let mut s = String::new();
    for (i, ch) in name.chars().enumerate() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            s.push(ch);
        } else {
            s.push_str(&format!("_{:x}_", ch as u32));
        }
        let _ = i;
    }
    s
}

pub(crate) fn c_string(s: &str) -> String {
    let mut out = String::from("\"");
    for b in s.bytes() {
        match b {
            b'\\' => out.push_str("\\\\"),
            b'"' => out.push_str("\\\""),
            b'\n' => out.push_str("\\n"),
            b'\r' => out.push_str("\\r"),
            b'\t' => out.push_str("\\t"),
            0 => out.push_str("\\0"),
            32..=126 => out.push(b as char),
            other => out.push_str(&format!("\\x{:02x}", other)),
        }
    }
    out.push('"');
    out
}

pub(crate) fn key_code(name: &str) -> Option<i32> {
    Some(match name {
        "anykey" => -1,
        "backspace" => 8,
        "tab" => 9,
        "enter" | "return" => 13,
        "shift" => 16,
        "ctrl" | "control" => 17,
        "alt" => 18,
        "escape" | "esc" => 27,
        "space" => 32,
        "left" => 37,
        "up" => 38,
        "right" => 39,
        "down" => 40,
        "a" => 65, "b" => 66, "c" => 67, "d" => 68, "e" => 69, "f" => 70, "g" => 71, "h" => 72,
        "i" => 73, "j" => 74, "k" => 75, "l" => 76, "m" => 77, "n" => 78, "o" => 79, "p" => 80,
        "q" => 81, "r" => 82, "s" => 83, "t" => 84, "u" => 85, "v" => 86, "w" => 87, "x" => 88,
        "y" => 89, "z" => 90,
        "f1" => 112, "f2" => 113, "f3" => 114, "f4" => 115, "f5" => 116, "f6" => 117,
        "f7" => 118, "f8" => 119, "f9" => 120, "f10" => 121, "f11" => 122, "f12" => 123,
        _ => return None,
    })
}

pub(crate) fn bind_args(args: &[CallArg], names: &[String], line: usize) -> Result<Vec<Option<CallArg>>, CompileError> {
    let mut slots: Vec<Option<CallArg>> = vec![None; names.len()];
    let mut pos = 0usize;
    let mut seen_named = false;
    for a in args {
        if let Some(n) = &a.name {
            seen_named = true;
            let idx = names.iter().position(|p| p == n).ok_or_else(|| CompileError::new(a.line, format!("unknown named argument '{}'", n)))?;
            if slots[idx].is_some() {
                return Err(CompileError::new(a.line, format!("argument '{}' is given twice", n)));
            }
            slots[idx] = Some(a.clone());
        } else {
            if seen_named {
                return Err(CompileError::new(a.line, "positional arguments cannot follow named arguments"));
            }
            while pos < slots.len() && slots[pos].is_some() {
                pos += 1;
            }
            if pos >= slots.len() {
                return Err(CompileError::new(a.line, format!("too many arguments (expected at most {})", names.len())));
            }
            slots[pos] = Some(a.clone());
            pos += 1;
        }
    }
    let _ = line;
    Ok(slots)
}

pub(crate) fn bind_names(names: &[&str], args: &[CallArg], line: usize) -> Result<Vec<Option<CallArg>>, CompileError> {
    let owned: Vec<String> = names.iter().map(|s| s.to_string()).collect();
    bind_args(args, &owned, line)
}
