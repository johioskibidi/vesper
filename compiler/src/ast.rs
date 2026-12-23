//! Vesper abstract syntax tree.

#[derive(Debug, Clone, PartialEq)]
pub enum AstType {
    Named(String, Vec<AstType>),
    Ptr(Box<AstType>),
    Inferred,
}

#[derive(Debug, Clone)]
pub struct Program {
    pub imports: Vec<(String, usize)>,
    pub items: Vec<Item>,
    pub stmts: Vec<Stmt>,
}

#[derive(Debug, Clone)]
pub enum Item {
    Fn(FnDef),
    Struct(StructDef),
    Class(ClassDef),
    Interface(InterfaceDef),
    Global(Stmt), // top-level let/const compiled into globals when simple
}

#[derive(Debug, Clone)]
pub struct Param {
    pub name: String,
    pub ty: Option<AstType>,
    pub default: Option<Expr>,
    pub line: usize,
}

#[derive(Debug, Clone)]
pub struct FnDef {
    pub name: String,
    pub type_params: Vec<String>,
    pub params: Vec<Param>,
    pub ret: Option<AstType>,
    pub body: Vec<Stmt>,
    pub is_async: bool,
    pub is_pub: bool,
    pub line: usize,
}

#[derive(Debug, Clone)]
pub struct FieldDef {
    pub name: String,
    pub ty: Option<AstType>,
    pub default: Option<Expr>,
    pub line: usize,
}

#[derive(Debug, Clone)]
pub struct StructDef {
    pub name: String,
    pub type_params: Vec<String>,
    pub fields: Vec<FieldDef>,
    pub line: usize,
}

#[derive(Debug, Clone)]
pub struct MethodDef {
    pub name: String,
    pub type_params: Vec<String>,
    pub params: Vec<Param>,
    pub ret: Option<AstType>,
    pub body: Vec<Stmt>,
    pub is_async: bool,
    pub line: usize,
}

#[derive(Debug, Clone)]
pub struct ClassDef {
    pub name: String,
    pub type_params: Vec<String>,
    pub extends: Option<AstType>,
    pub implements: Vec<String>,
    pub fields: Vec<FieldDef>,
    pub methods: Vec<MethodDef>,
    pub line: usize,
}

#[derive(Debug, Clone)]
pub struct InterfaceDef {
    pub name: String,
    pub methods: Vec<(String, usize)>,
    pub line: usize,
}

#[derive(Debug, Clone)]
pub enum Stmt {
    Let {
        name: String,
        ty: Option<AstType>,
        init: Option<Expr>,
        mutable: bool,
        line: usize,
    },
    Const {
        name: String,
        ty: Option<AstType>,
        init: Expr,
        line: usize,
    },
    Assign {
        target: Expr,
        op: AssignOp,
        value: Expr,
        line: usize,
    },
    Expr {
        expr: Expr,
        print: bool,
        line: usize,
    },
    Return { value: Option<Expr>, line: usize },
    If { cond: Expr, then: Vec<Stmt>, els: Option<Vec<Stmt>>, line: usize },
    While { cond: Expr, body: Vec<Stmt>, line: usize },
    Loop { body: Vec<Stmt>, line: usize },
    ForRange { var: String, start: Expr, end: Expr, inclusive: bool, body: Vec<Stmt>, line: usize },
    Break { line: usize },
    Continue { line: usize },
    Unsafe { body: Vec<Stmt>, line: usize },
    Block(Vec<Stmt>),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AssignOp {
    Set,
    Add,
    Sub,
    Mul,
    Div,
    Mod,
}

#[derive(Debug, Clone, PartialEq)]
pub enum UnOp {
    Neg,
    Not,
    BitNot,
    Addr,
    Deref,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BinOp {
    Add, Sub, Mul, Div, Mod, Pow,
    Eq, Ne, Lt, Gt, Le, Ge,
    And, Or,
    BitAnd, BitOr, BitXor, Shl, Shr,
}

#[derive(Debug, Clone)]
pub enum Expr {
    Int(i64),
    Float(f64),
    Str(String),
    Bool(bool),
    Null,
    Ident(String),
    Template(Vec<TemplatePart>),
    Unary { op: UnOp, expr: Box<Expr>, line: usize },
    Binary { op: BinOp, left: Box<Expr>, right: Box<Expr>, line: usize },
    Ternary { cond: Box<Expr>, then: Box<Expr>, els: Box<Expr>, line: usize },
    Call {
        callee: Box<Expr>,
        type_args: Vec<AstType>,
        args: Vec<CallArg>,
        line: usize,
    },
    Field { obj: Box<Expr>, name: String, line: usize },
    Index { obj: Box<Expr>, index: Box<Expr>, line: usize },
    New { class: String, type_args: Vec<AstType>, args: Vec<CallArg>, line: usize },
    StructLit { name: String, type_args: Vec<AstType>, fields: Vec<(String, Expr)>, line: usize },
    ArrayLit { items: Vec<Expr>, line: usize },
    Lambda { params: Vec<Param>, ret: Option<AstType>, body: Vec<Stmt>, is_async: bool, line: usize },
    Await { expr: Box<Expr>, line: usize },
    Cast { expr: Box<Expr>, ty: AstType, line: usize },
}

#[derive(Debug, Clone)]
pub enum TemplatePart {
    Text(String),
    Expr(Expr),
}

#[derive(Debug, Clone)]
pub struct CallArg {
    pub name: Option<String>,
    pub value: Expr,
    pub line: usize,
}

impl Expr {
    pub fn line(&self) -> usize {
        match self {
            Expr::Int(_) | Expr::Float(_) | Expr::Str(_) | Expr::Bool(_) | Expr::Null | Expr::Ident(_) | Expr::Template(_) => 0,
            Expr::Unary { line, .. } | Expr::Binary { line, .. } | Expr::Ternary { line, .. }
            | Expr::Call { line, .. } | Expr::Field { line, .. } | Expr::Index { line, .. }
            | Expr::New { line, .. } | Expr::StructLit { line, .. } | Expr::ArrayLit { line, .. }
            | Expr::Lambda { line, .. } | Expr::Await { line, .. } | Expr::Cast { line, .. } => *line,
        }
    }
}

impl AstType {
    pub fn simple(name: &str) -> AstType {
        AstType::Named(name.to_string(), vec![])
    }
}
