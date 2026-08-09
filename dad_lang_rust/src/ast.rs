// عُقد شجرة التركيب المجردة (AST) للغة ضاد.
use std::rc::Rc;

#[derive(Debug, Clone)]
pub enum Expr {
    Number(f64),
    Str(String),
    Bool(bool),
    NoneLit,
    Ident(String),
    ListLit(Vec<Expr>),
    DictLit(Vec<(Expr, Expr)>),
    Unary(String, Box<Expr>),
    Binary(String, Box<Expr>, Box<Expr>),
    Logical(String, Box<Expr>, Box<Expr>),
    Call(Box<Expr>, Vec<Expr>),
    Index(Box<Expr>, Box<Expr>),
    Attribute(Box<Expr>, String),
    Lambda(Vec<String>, Box<Expr>),
}

#[derive(Debug, Clone)]
pub enum Stmt {
    ExprStmt(Expr),
    /// الهدف، العامل ("=", "+=", "-=", "*=", "/="), القيمة
    Assign(Expr, String, Expr),
    /// قائمة (شرط، جسم) للفروع، ثم جسم "وإلا" الاختياري
    If(Vec<(Expr, Vec<Stmt>)>, Option<Vec<Stmt>>),
    While(Expr, Vec<Stmt>),
    For(String, Expr, Vec<Stmt>),
    FuncDef(Rc<FuncDecl>),
    ClassDef(String, Option<String>, Vec<Stmt>),
    Return(Option<Expr>),
    Break,
    Continue,
    Try(Vec<Stmt>, Vec<ExceptClause>, Option<Vec<Stmt>>),
    Raise(Option<Expr>),
}

#[derive(Debug, Clone)]
pub struct ExceptClause {
    pub exc_name: Option<String>,
    pub as_name: Option<String>,
    pub body: Vec<Stmt>,
}

#[derive(Debug, Clone)]
pub struct FuncDecl {
    pub name: String,
    pub params: Vec<String>,
    pub defaults: Vec<Option<Expr>>,
    pub body: Vec<Stmt>,
}
