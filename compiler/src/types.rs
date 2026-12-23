//! Vesper static type representation and C lowering helpers.

use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Ty {
    Int,
    Float,
    Bool,
    Str,
    Void,
    Widget,
    Ptr(Box<Ty>),
    List(Box<Ty>),
    Array(Box<Ty>, usize),
    Struct(String),
    Class(String),
    Task(Box<Ty>),
    Fn(Vec<Ty>, Box<Ty>),
    Null,
    Any,
}

impl Ty {
    pub fn is_numeric(&self) -> bool {
        matches!(self, Ty::Int | Ty::Float)
    }
    pub fn mangle(&self) -> String {
        match self {
            Ty::Int => "i".into(),
            Ty::Float => "f".into(),
            Ty::Bool => "b".into(),
            Ty::Str => "s".into(),
            Ty::Void => "v".into(),
            Ty::Widget => "w".into(),
            Ty::Ptr(t) => format!("p_{}", t.mangle()),
            Ty::List(t) => format!("l_{}", t.mangle()),
            Ty::Array(t, n) => format!("a{}_{}", n, t.mangle()),
            Ty::Struct(k) => format!("st_{}", k),
            Ty::Class(k) => format!("cl_{}", k),
            Ty::Task(t) => format!("t_{}", t.mangle()),
            Ty::Fn(params, ret) => {
                let ps: Vec<String> = params.iter().map(|p| p.mangle()).collect();
                format!("fn_{}__{}", ps.join("_"), ret.mangle())
            }
            Ty::Null => "null".into(),
            Ty::Any => "any".into(),
        }
    }
    pub fn c_type(&self) -> String {
        match self {
            Ty::Int => "int64_t".into(),
            Ty::Float => "double".into(),
            Ty::Bool => "bool".into(),
            Ty::Str => "const char*".into(),
            Ty::Void => "void".into(),
            Ty::Widget => "VspWidget*".into(),
            Ty::Ptr(t) => {
                if **t == Ty::Void {
                    "void*".into()
                } else {
                    format!("{}*", t.c_type())
                }
            }
            Ty::List(t) => {
                if **t == Ty::Str {
                    "VspListStr*".into()
                } else {
                    format!("VspList_{}*", t.mangle())
                }
            }
            Ty::Array(t, n) => format!("{}[{}]", t.c_type(), n),
            Ty::Struct(k) => format!("VT_{}", k),
            Ty::Class(k) => format!("VC_{}*", k),
            Ty::Task(_) => "VspTask*".into(),
            Ty::Fn(_, _) => "void*".into(),
            Ty::Null => "void*".into(),
            Ty::Any => "int64_t".into(),
        }
    }
    pub fn zero_value(&self) -> String {
        match self {
            Ty::Int => "0".into(),
            Ty::Float => "0.0".into(),
            Ty::Bool => "false".into(),
            Ty::Str => "\"\"".into(),
            Ty::Struct(_) => "{0}".into(),
            Ty::List(t) => {
                if **t == Ty::Str {
                    "vsp_list_str_new()".into()
                } else {
                    format!("vsp_list_{}_new()", t.mangle())
                }
            }
            _ => "NULL".into(),
        }
    }
    pub fn display(&self) -> String {
        match self {
            Ty::Int => "int".into(),
            Ty::Float => "float".into(),
            Ty::Bool => "bool".into(),
            Ty::Str => "string".into(),
            Ty::Void => "void".into(),
            Ty::Widget => "Widget".into(),
            Ty::Ptr(t) => format!("*{}", t.display()),
            Ty::List(t) => format!("List<{}>", t.display()),
            Ty::Array(t, n) => format!("[{}; {}]", t.display(), n),
            Ty::Struct(k) => k.clone(),
            Ty::Class(k) => k.clone(),
            Ty::Task(t) => format!("Task<{}>", t.display()),
            Ty::Fn(params, ret) => {
                let ps: Vec<String> = params.iter().map(|p| p.display()).collect();
                format!("fn({}) -> {}", ps.join(", "), ret.display())
            }
            Ty::Null => "null".into(),
            Ty::Any => "any".into(),
        }
    }
    pub fn task_suffix(&self) -> Option<&'static str> {
        match self {
            Ty::Int => Some("i"),
            Ty::Bool => Some("b"),
            Ty::Float => Some("f"),
            Ty::Str => Some("s"),
            Ty::Void => Some("void"),
            _ => None,
        }
    }
}

pub fn mangle_type_args(def_name: &str, args: &[Ty]) -> String {
    if args.is_empty() {
        def_name.to_string()
    } else {
        let parts: Vec<String> = args.iter().map(|t| t.mangle()).collect();
        format!("{}__{}", def_name, parts.join("__"))
    }
}

pub type Subst = HashMap<String, Ty>;
