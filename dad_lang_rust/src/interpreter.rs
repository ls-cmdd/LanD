// المفسّر (Interpreter) للغة ضاد بلغة Rust.
use crate::ast::*;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::io::{self, Write};
use std::rc::Rc;

// ---------- القيم ----------

pub type Env = Rc<RefCell<Scope>>;

pub struct Scope {
    pub vars: HashMap<String, Value>,
    pub parent: Option<Env>,
}

impl Scope {
    pub fn new(parent: Option<Env>) -> Env {
        Rc::new(RefCell::new(Scope { vars: HashMap::new(), parent }))
    }
}

pub fn env_get(env: &Env, name: &str) -> Option<Value> {
    if let Some(v) = env.borrow().vars.get(name) {
        return Some(v.clone());
    }
    let parent = env.borrow().parent.clone();
    match parent {
        Some(p) => env_get(&p, name),
        None => None,
    }
}

pub fn env_define(env: &Env, name: &str, value: Value) {
    env.borrow_mut().vars.insert(name.to_string(), value);
}

pub fn env_set_existing_or_global(env: &Env, name: &str, value: Value) {
    fn helper(env: &Env, name: &str, value: &Value) -> bool {
        let has = env.borrow().vars.contains_key(name);
        if has {
            env.borrow_mut().vars.insert(name.to_string(), value.clone());
            return true;
        }
        let parent = env.borrow().parent.clone();
        match parent {
            Some(p) => helper(&p, name, value),
            None => false,
        }
    }
    if !helper(env, name, &value) {
        env.borrow_mut().vars.insert(name.to_string(), value);
    }
}

pub type NativeFn = dyn Fn(&Interpreter, &[Value]) -> Result<Value, Signal>;
pub type NativeInit = Rc<dyn Fn(&Rc<RefCell<DadInstance>>, &[Value])>;

#[derive(Clone)]
pub enum Value {
    Number(f64),
    Str(String),
    Bool(bool),
    NoneV,
    List(Rc<RefCell<Vec<Value>>>),
    Dict(Rc<RefCell<Vec<(Value, Value)>>>),
    Function(Rc<DadFunction>),
    Lambda(Rc<DadLambda>),
    Native(Rc<NativeFn>),
    Class(Rc<DadClass>),
    Instance(Rc<RefCell<DadInstance>>),
}

pub struct DadFunction {
    pub decl: Rc<FuncDecl>,
    pub closure: Env,
    pub bound_self: Option<Value>,
}

impl DadFunction {
    pub fn bind(&self, instance: Value) -> Rc<DadFunction> {
        Rc::new(DadFunction {
            decl: self.decl.clone(),
            closure: self.closure.clone(),
            bound_self: Some(instance),
        })
    }

    pub fn call(&self, interp: &Interpreter, args: &[Value]) -> Result<Value, Signal> {
        let env = Scope::new(Some(self.closure.clone()));
        let mut params: Vec<String> = self.decl.params.clone();
        let mut default_offset = 0usize;
        if let Some(self_val) = &self.bound_self {
            if !params.is_empty() && (params[0] == "نفسه" || params[0] == "self") {
                env_define(&env, &params[0], self_val.clone());
                params.remove(0);
                default_offset = 1;
            }
        }
        if args.len() > params.len() {
            return Err(interp.make_error(
                "خطأ_قيمة",
                &format!(
                    "الدالة '{}' تستقبل {} معطى/معطيات لكن تم تمرير {}",
                    self.decl.name,
                    params.len(),
                    args.len()
                ),
            ));
        }
        for (i, p) in params.iter().enumerate() {
            if i < args.len() {
                env_define(&env, p, args[i].clone());
            } else {
                let default_expr = self.decl.defaults.get(i + default_offset).cloned().flatten();
                match default_expr {
                    Some(expr) => {
                        let v = interp.eval_expr(&expr, &env)?;
                        env_define(&env, p, v);
                    }
                    None => {
                        return Err(interp.make_error(
                            "خطأ_قيمة",
                            &format!("معطى ناقص عند استدعاء '{}': '{}'", self.decl.name, p),
                        ))
                    }
                }
            }
        }
        match interp.exec_block(&self.decl.body, &env) {
            Ok(()) => Ok(Value::NoneV),
            Err(Signal::Return(v)) => Ok(v),
            Err(other) => Err(other),
        }
    }
}

pub struct DadLambda {
    pub params: Vec<String>,
    pub body: Expr,
    pub closure: Env,
}

impl DadLambda {
    pub fn call(&self, interp: &Interpreter, args: &[Value]) -> Result<Value, Signal> {
        let env = Scope::new(Some(self.closure.clone()));
        for (p, a) in self.params.iter().zip(args.iter()) {
            env_define(&env, p, a.clone());
        }
        interp.eval_expr(&self.body, &env)
    }
}

pub struct DadClass {
    pub name: String,
    pub base: Option<Rc<DadClass>>,
    pub methods: HashMap<String, Rc<DadFunction>>,
    pub statics: HashMap<String, Value>,
    pub native_init: Option<NativeInit>,
}

impl DadClass {
    pub fn find_method(&self, name: &str) -> Option<Rc<DadFunction>> {
        if let Some(m) = self.methods.get(name) {
            return Some(m.clone());
        }
        if let Some(b) = &self.base {
            return b.find_method(name);
        }
        None
    }

    pub fn find_native_init(&self) -> Option<NativeInit> {
        if let Some(n) = &self.native_init {
            return Some(n.clone());
        }
        if let Some(b) = &self.base {
            return b.find_native_init();
        }
        None
    }

    pub fn call(self_rc: &Rc<DadClass>, interp: &Interpreter, args: &[Value]) -> Result<Value, Signal> {
        let instance = Rc::new(RefCell::new(DadInstance {
            klass: self_rc.clone(),
            fields: HashMap::new(),
        }));
        if let Some(native) = self_rc.find_native_init() {
            native(&instance, args);
        } else if let Some(init) = self_rc
            .find_method("__تهيئة__")
            .or_else(|| self_rc.find_method("__init__"))
        {
            let bound = init.bind(Value::Instance(instance.clone()));
            bound.call(interp, args)?;
        }
        Ok(Value::Instance(instance))
    }
}

pub struct DadInstance {
    pub klass: Rc<DadClass>,
    pub fields: HashMap<String, Value>,
}

pub fn class_ancestor_names(klass: &Rc<DadClass>) -> Vec<String> {
    let mut names = Vec::new();
    let mut cur = Some(klass.clone());
    while let Some(k) = cur {
        names.push(k.name.clone());
        cur = k.base.clone();
    }
    names
}

pub fn values_equal(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x == y,
        (Value::Str(x), Value::Str(y)) => x == y,
        (Value::Bool(x), Value::Bool(y)) => x == y,
        (Value::NoneV, Value::NoneV) => true,
        (Value::List(x), Value::List(y)) => {
            let xb = x.borrow();
            let yb = y.borrow();
            xb.len() == yb.len() && xb.iter().zip(yb.iter()).all(|(p, q)| values_equal(p, q))
        }
        (Value::Instance(x), Value::Instance(y)) => Rc::ptr_eq(x, y),
        _ => false,
    }
}

pub fn is_truthy(v: &Value) -> bool {
    match v {
        Value::NoneV => false,
        Value::Bool(b) => *b,
        Value::Number(n) => *n != 0.0,
        Value::Str(s) => !s.is_empty(),
        Value::List(l) => !l.borrow().is_empty(),
        Value::Dict(d) => !d.borrow().is_empty(),
        _ => true,
    }
}

fn to_i64(v: &Value) -> i64 {
    match v {
        Value::Number(n) => *n as i64,
        _ => 0,
    }
}

/// تحويل مبسّط لقيمة إلى نص، يُستخدم فقط داخل مُنشِئ الاستثناء الأصلي
/// (الذي لا يملك مرجعًا للمفسّر الكامل لاستدعاء dad_str).
fn quick_str(v: &Value) -> String {
    match v {
        Value::Str(s) => s.clone(),
        Value::Number(n) => {
            if n.fract() == 0.0 {
                format!("{}", *n as i64)
            } else {
                format!("{}", n)
            }
        }
        Value::Bool(true) => "صحيح".to_string(),
        Value::Bool(false) => "خطأ".to_string(),
        Value::NoneV => "عدم".to_string(),
        _ => "<قيمة>".to_string(),
    }
}

// ---------- إشارات التحكم غير المحلي (Return/Break/Continue/Raise) ----------

pub enum Signal {
    Return(Value),
    Break,
    Continue,
    Raise(Value),
}

// ---------- المفسّر ----------

pub struct Interpreter {
    pub globals: Env,
    pub builtins: Env,
    pub exception_classes: HashMap<String, Rc<DadClass>>,
}

fn define_native<F>(env: &Env, name: &str, f: F)
where
    F: Fn(&Interpreter, &[Value]) -> Result<Value, Signal> + 'static,
{
    let rc: Rc<NativeFn> = Rc::new(f);
    env_define(env, name, Value::Native(rc));
}

fn setup_exceptions(builtins: &Env, exception_classes: &mut HashMap<String, Rc<DadClass>>) {
    let root = Rc::new(DadClass {
        name: "استثناء".to_string(),
        base: None,
        methods: HashMap::new(),
        statics: HashMap::new(),
        native_init: Some(Rc::new(|inst, args| {
            let msg = args.get(0).map(quick_str).unwrap_or_default();
            inst.borrow_mut().fields.insert("رسالة".to_string(), Value::Str(msg));
        })),
    });
    exception_classes.insert("استثناء".to_string(), root.clone());
    env_define(builtins, "استثناء", Value::Class(root.clone()));

    for kind in [
        "خطأ_قيمة", "خطأ_نوع", "خطأ_قسمة",
        "خطأ_فهرس", "خطأ_مفتاح", "خطأ_اسم", "خطأ_استيراد",
    ] {
        let klass = Rc::new(DadClass {
            name: kind.to_string(),
            base: Some(root.clone()),
            methods: HashMap::new(),
            statics: HashMap::new(),
            native_init: None, // يرث native_init من الجذر عبر find_native_init
        });
        exception_classes.insert(kind.to_string(), klass.clone());
        env_define(builtins, kind, Value::Class(klass));
    }
}

fn setup_builtin_functions(builtins: &Env) {
    define_native(builtins, "طباعة", |interp, args| {
        let parts: Vec<String> = args.iter().map(|a| interp.dad_str(a)).collect();
        println!("{}", parts.join(" "));
        Ok(Value::NoneV)
    });

    define_native(builtins, "مدخل", |_interp, args| {
        if let Some(Value::Str(s)) = args.get(0) {
            print!("{}", s);
            let _ = io::stdout().flush();
        }
        let mut line = String::new();
        io::stdin().read_line(&mut line).ok();
        let trimmed = line.trim_end_matches(['\n', '\r']).to_string();
        Ok(Value::Str(trimmed))
    });

    define_native(builtins, "طول", |interp, args| match args.get(0) {
        Some(Value::Str(s)) => Ok(Value::Number(s.chars().count() as f64)),
        Some(Value::List(l)) => Ok(Value::Number(l.borrow().len() as f64)),
        Some(Value::Dict(d)) => Ok(Value::Number(d.borrow().len() as f64)),
        _ => Err(interp.make_error("خطأ_نوع", "طول: نوع غير مدعوم")),
    });

    define_native(builtins, "مدى", |interp, args| {
        let (start, stop, step) = match args.len() {
            1 => (0i64, to_i64(&args[0]), 1i64),
            2 => (to_i64(&args[0]), to_i64(&args[1]), 1i64),
            3 => (to_i64(&args[0]), to_i64(&args[1]), to_i64(&args[2])),
            _ => return Err(interp.make_error("خطأ_قيمة", "مدى: عدد معطيات غير صحيح (توقع 1 إلى 3)")),
        };
        if step == 0 {
            return Err(interp.make_error("خطأ_قيمة", "مدى: لا يمكن أن تكون الخطوة صفرًا"));
        }
        let mut result = Vec::new();
        if step > 0 {
            let mut i = start;
            while i < stop {
                result.push(Value::Number(i as f64));
                i += step;
            }
        } else {
            let mut i = start;
            while i > stop {
                result.push(Value::Number(i as f64));
                i += step;
            }
        }
        Ok(Value::List(Rc::new(RefCell::new(result))))
    });

    define_native(builtins, "عدد_صحيح", |interp, args| match args.get(0) {
        Some(Value::Number(n)) => Ok(Value::Number(n.trunc())),
        Some(Value::Str(s)) => s
            .trim()
            .parse::<f64>()
            .map(|v| Value::Number(v.trunc()))
            .map_err(|_| interp.make_error("خطأ_قيمة", &format!("تعذّر تحويل '{}' إلى عدد", s))),
        Some(Value::Bool(b)) => Ok(Value::Number(if *b { 1.0 } else { 0.0 })),
        _ => Err(interp.make_error("خطأ_نوع", "لا يمكن تحويل هذه القيمة إلى عدد صحيح")),
    });

    define_native(builtins, "عدد_عشري", |interp, args| match args.get(0) {
        Some(Value::Number(n)) => Ok(Value::Number(*n)),
        Some(Value::Str(s)) => s
            .trim()
            .parse::<f64>()
            .map(Value::Number)
            .map_err(|_| interp.make_error("خطأ_قيمة", &format!("تعذّر تحويل '{}' إلى عدد عشري", s))),
        Some(Value::Bool(b)) => Ok(Value::Number(if *b { 1.0 } else { 0.0 })),
        _ => Err(interp.make_error("خطأ_نوع", "لا يمكن تحويل هذه القيمة إلى عدد عشري")),
    });

    define_native(builtins, "نص", |interp, args| {
        let v = args.get(0).cloned().unwrap_or(Value::NoneV);
        Ok(Value::Str(interp.dad_str(&v)))
    });

    define_native(builtins, "نوع", |_interp, args| {
        let type_name = match args.get(0) {
            Some(Value::Bool(_)) => "منطقي",
            Some(Value::Number(_)) => "عدد",
            Some(Value::Str(_)) => "نص",
            Some(Value::List(_)) => "قائمة",
            Some(Value::Dict(_)) => "قاموس",
            Some(Value::NoneV) | None => "عدم",
            _ => "كائن",
        };
        Ok(Value::Str(type_name.to_string()))
    });

    define_native(builtins, "أضف", |interp, args| match args.get(0) {
        Some(Value::List(l)) => {
            let item = args.get(1).cloned().unwrap_or(Value::NoneV);
            l.borrow_mut().push(item);
            Ok(Value::NoneV)
        }
        _ => Err(interp.make_error("خطأ_نوع", "أضف: المعطى الأول يجب أن يكون قائمة")),
    });
}

impl Interpreter {
    pub fn new() -> Interpreter {
        let builtins = Scope::new(None);
        let globals = Scope::new(Some(builtins.clone()));
        let mut exception_classes = HashMap::new();
        setup_exceptions(&builtins, &mut exception_classes);
        setup_builtin_functions(&builtins);
        Interpreter { globals, builtins, exception_classes }
    }

    pub fn make_error(&self, kind: &str, message: &str) -> Signal {
        let klass = self
            .exception_classes
            .get(kind)
            .cloned()
            .unwrap_or_else(|| self.exception_classes.get("استثناء").unwrap().clone());
        let instance = Rc::new(RefCell::new(DadInstance { klass, fields: HashMap::new() }));
        instance.borrow_mut().fields.insert("رسالة".to_string(), Value::Str(message.to_string()));
        Signal::Raise(Value::Instance(instance))
    }

    pub fn run(&self, stmts: &[Stmt]) -> Result<(), Signal> {
        self.exec_block(stmts, &self.globals)
    }

    pub fn exec_block(&self, stmts: &[Stmt], env: &Env) -> Result<(), Signal> {
        for s in stmts {
            self.exec_stmt(s, env)?;
        }
        Ok(())
    }

    pub fn exec_stmt(&self, stmt: &Stmt, env: &Env) -> Result<(), Signal> {
        match stmt {
            Stmt::ExprStmt(e) => {
                self.eval_expr(e, env)?;
                Ok(())
            }
            Stmt::Assign(target, op, value_expr) => {
                let mut value = self.eval_expr(value_expr, env)?;
                if op != "=" {
                    let current = self.eval_expr(target, env)?;
                    let bin_op = match op.as_str() {
                        "+=" => "+",
                        "-=" => "-",
                        "*=" => "*",
                        "/=" => "/",
                        _ => "+",
                    };
                    value = self.binop(bin_op, current, value)?;
                }
                self.assign_target(target, value, env)
            }
            Stmt::If(branches, else_body) => {
                for (cond, body) in branches {
                    if is_truthy(&self.eval_expr(cond, env)?) {
                        let block_env = Scope::new(Some(env.clone()));
                        return self.exec_block(body, &block_env);
                    }
                }
                if let Some(eb) = else_body {
                    let block_env = Scope::new(Some(env.clone()));
                    return self.exec_block(eb, &block_env);
                }
                Ok(())
            }
            Stmt::While(cond, body) => {
                while is_truthy(&self.eval_expr(cond, env)?) {
                    let block_env = Scope::new(Some(env.clone()));
                    match self.exec_block(body, &block_env) {
                        Ok(()) => {}
                        Err(Signal::Break) => break,
                        Err(Signal::Continue) => continue,
                        Err(other) => return Err(other),
                    }
                }
                Ok(())
            }
            Stmt::For(var_name, iterable_expr, body) => {
                let iterable = self.eval_expr(iterable_expr, env)?;
                let items: Vec<Value> = match &iterable {
                    Value::List(l) => l.borrow().clone(),
                    Value::Dict(d) => d.borrow().iter().map(|(k, _)| k.clone()).collect(),
                    Value::Str(s) => s.chars().map(|c| Value::Str(c.to_string())).collect(),
                    _ => return Err(self.make_error("خطأ_نوع", "لا يمكن التكرار على هذا النوع من القيم")),
                };
                for item in items {
                    let loop_env = Scope::new(Some(env.clone()));
                    env_define(&loop_env, var_name, item);
                    match self.exec_block(body, &loop_env) {
                        Ok(()) => {}
                        Err(Signal::Break) => break,
                        Err(Signal::Continue) => continue,
                        Err(other) => return Err(other),
                    }
                }
                Ok(())
            }
            Stmt::FuncDef(decl) => {
                let func = Rc::new(DadFunction { decl: decl.clone(), closure: env.clone(), bound_self: None });
                env_define(env, &decl.name, Value::Function(func));
                Ok(())
            }
            Stmt::ClassDef(name, base_name, body) => {
                let base = match base_name {
                    Some(bn) => match env_get(env, bn) {
                        Some(Value::Class(c)) => Some(c),
                        _ => return Err(self.make_error("خطأ_اسم", &format!("الصنف الأب '{}' غير معرّف", bn))),
                    },
                    None => None,
                };
                let mut methods = HashMap::new();
                let mut statics = HashMap::new();
                let class_env = Scope::new(Some(env.clone()));
                for s in body {
                    match s {
                        Stmt::FuncDef(decl) => {
                            let func = Rc::new(DadFunction {
                                decl: decl.clone(),
                                closure: class_env.clone(),
                                bound_self: None,
                            });
                            methods.insert(decl.name.clone(), func);
                        }
                        Stmt::Assign(Expr::Ident(fname), op, value_expr) if op == "=" => {
                            let v = self.eval_expr(value_expr, &class_env)?;
                            statics.insert(fname.clone(), v);
                        }
                        other => {
                            self.exec_stmt(other, &class_env)?;
                        }
                    }
                }
                let klass = Rc::new(DadClass { name: name.clone(), base, methods, statics, native_init: None });
                env_define(env, name, Value::Class(klass));
                Ok(())
            }
            Stmt::Return(value_expr) => {
                let v = match value_expr {
                    Some(e) => self.eval_expr(e, env)?,
                    None => Value::NoneV,
                };
                Err(Signal::Return(v))
            }
            Stmt::Break => Err(Signal::Break),
            Stmt::Continue => Err(Signal::Continue),
            Stmt::Raise(value_expr) => {
                let v = match value_expr {
                    Some(e) => self.eval_expr(e, env)?,
                    None => Value::NoneV,
                };
                Err(Signal::Raise(v))
            }
            Stmt::Try(try_body, excepts, finally) => self.exec_try(try_body, excepts, finally, env),
        }
    }

    fn exec_try(
        &self,
        try_body: &[Stmt],
        excepts: &[ExceptClause],
        finally: &Option<Vec<Stmt>>,
        env: &Env,
    ) -> Result<(), Signal> {
        let try_env = Scope::new(Some(env.clone()));
        let try_result = self.exec_block(try_body, &try_env);

        let mut final_result: Result<(), Signal> = match try_result {
            Ok(()) => Ok(()),
            Err(Signal::Raise(v)) => {
                let names = self.classify_raised(&v);
                match self.handle_except(excepts, &names, &v, env) {
                    Ok(true) => Ok(()),
                    Ok(false) => Err(Signal::Raise(v)),
                    Err(sig) => Err(sig),
                }
            }
            Err(other) => Err(other),
        };

        if let Some(fin) = finally {
            let fin_env = Scope::new(Some(env.clone()));
            if let Err(sig) = self.exec_block(fin, &fin_env) {
                final_result = Err(sig);
            }
        }

        final_result
    }

    fn classify_raised(&self, value: &Value) -> HashSet<String> {
        let mut set = HashSet::new();
        if let Value::Instance(inst) = value {
            let klass = inst.borrow().klass.clone();
            for n in class_ancestor_names(&klass) {
                set.insert(n);
            }
        }
        set.insert("استثناء".to_string());
        set
    }

    fn handle_except(
        &self,
        clauses: &[ExceptClause],
        names: &HashSet<String>,
        bound: &Value,
        env: &Env,
    ) -> Result<bool, Signal> {
        for clause in clauses {
            let matches = match &clause.exc_name {
                None => true,
                Some(n) => names.contains(n),
            };
            if matches {
                let catch_env = Scope::new(Some(env.clone()));
                if let Some(as_name) = &clause.as_name {
                    env_define(&catch_env, as_name, bound.clone());
                }
                self.exec_block(&clause.body, &catch_env)?;
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn assign_target(&self, target: &Expr, value: Value, env: &Env) -> Result<(), Signal> {
        match target {
            Expr::Ident(name) => {
                env_set_existing_or_global(env, name, value);
                Ok(())
            }
            Expr::Attribute(obj_expr, name) => {
                let obj = self.eval_expr(obj_expr, env)?;
                match obj {
                    Value::Instance(inst) => {
                        inst.borrow_mut().fields.insert(name.clone(), value);
                        Ok(())
                    }
                    _ => Err(self.make_error("خطأ_نوع", "لا يمكن إسناد خاصية لهذا النوع من القيم")),
                }
            }
            Expr::Index(obj_expr, idx_expr) => {
                let obj = self.eval_expr(obj_expr, env)?;
                let idx = self.eval_expr(idx_expr, env)?;
                match &obj {
                    Value::List(l) => {
                        let i = match &idx {
                            Value::Number(n) => *n as i64,
                            _ => return Err(self.make_error("خطأ_نوع", "فهرس القائمة يجب أن يكون عددًا")),
                        };
                        let mut list = l.borrow_mut();
                        let len = list.len() as i64;
                        let real_i = if i < 0 { i + len } else { i };
                        if real_i < 0 || real_i >= len {
                            return Err(self.make_error("خطأ_فهرس", &format!("الفهرس '{}' خارج حدود القائمة", i)));
                        }
                        list[real_i as usize] = value;
                        Ok(())
                    }
                    Value::Dict(d) => {
                        let mut dict = d.borrow_mut();
                        if let Some(pair) = dict.iter_mut().find(|(k, _)| values_equal(k, &idx)) {
                            pair.1 = value;
                        } else {
                            dict.push((idx, value));
                        }
                        Ok(())
                    }
                    _ => Err(self.make_error("خطأ_نوع", "لا يمكن الإسناد بالفهرسة على هذا النوع")),
                }
            }
            _ => Err(self.make_error("استثناء", "هدف إسناد غير صالح")),
        }
    }

    pub fn eval_expr(&self, expr: &Expr, env: &Env) -> Result<Value, Signal> {
        match expr {
            Expr::Number(n) => Ok(Value::Number(*n)),
            Expr::Str(s) => Ok(Value::Str(s.clone())),
            Expr::Bool(b) => Ok(Value::Bool(*b)),
            Expr::NoneLit => Ok(Value::NoneV),
            Expr::Ident(name) => env_get(env, name)
                .ok_or_else(|| self.make_error("خطأ_اسم", &format!("المتغيّر '{}' غير معرّف", name))),
            Expr::ListLit(items) => {
                let mut v = Vec::new();
                for it in items {
                    v.push(self.eval_expr(it, env)?);
                }
                Ok(Value::List(Rc::new(RefCell::new(v))))
            }
            Expr::DictLit(pairs) => {
                let mut v = Vec::new();
                for (k, val) in pairs {
                    let kv = self.eval_expr(k, env)?;
                    let vv = self.eval_expr(val, env)?;
                    v.push((kv, vv));
                }
                Ok(Value::Dict(Rc::new(RefCell::new(v))))
            }
            Expr::Unary(op, operand) => {
                let v = self.eval_expr(operand, env)?;
                match op.as_str() {
                    "-" => match v {
                        Value::Number(n) => Ok(Value::Number(-n)),
                        _ => Err(self.make_error("خطأ_نوع", "لا يمكن تطبيق '-' على هذا النوع")),
                    },
                    "+" => match v {
                        Value::Number(n) => Ok(Value::Number(n)),
                        _ => Err(self.make_error("خطأ_نوع", "لا يمكن تطبيق '+' على هذا النوع")),
                    },
                    "not" => Ok(Value::Bool(!is_truthy(&v))),
                    _ => Err(self.make_error("استثناء", &format!("عامل أحادي غير معروف: {}", op))),
                }
            }
            Expr::Logical(op, l, r) => {
                let lv = self.eval_expr(l, env)?;
                if op == "and" {
                    if !is_truthy(&lv) {
                        Ok(lv)
                    } else {
                        self.eval_expr(r, env)
                    }
                } else if is_truthy(&lv) {
                    Ok(lv)
                } else {
                    self.eval_expr(r, env)
                }
            }
            Expr::Binary(op, l, r) => {
                let lv = self.eval_expr(l, env)?;
                let rv = self.eval_expr(r, env)?;
                self.binop(op, lv, rv)
            }
            Expr::Call(callee, arg_exprs) => {
                let callee_val = self.eval_expr(callee, env)?;
                let mut args = Vec::new();
                for a in arg_exprs {
                    args.push(self.eval_expr(a, env)?);
                }
                self.call_value(&callee_val, &args)
            }
            Expr::Index(obj, idx) => {
                let ov = self.eval_expr(obj, env)?;
                let iv = self.eval_expr(idx, env)?;
                self.index_value(&ov, &iv)
            }
            Expr::Attribute(obj, name) => {
                let ov = self.eval_expr(obj, env)?;
                self.attribute_value(&ov, name)
            }
            Expr::Lambda(params, body) => Ok(Value::Lambda(Rc::new(DadLambda {
                params: params.clone(),
                body: (**body).clone(),
                closure: env.clone(),
            }))),
        }
    }

    fn call_value(&self, callee: &Value, args: &[Value]) -> Result<Value, Signal> {
        match callee {
            Value::Function(f) => f.call(self, args),
            Value::Lambda(l) => l.call(self, args),
            Value::Class(c) => DadClass::call(c, self, args),
            Value::Native(f) => f(self, args),
            _ => Err(self.make_error("خطأ_نوع", "هذه القيمة ليست قابلة للاستدعاء (ليست دالة)")),
        }
    }

    fn index_value(&self, obj: &Value, idx: &Value) -> Result<Value, Signal> {
        match obj {
            Value::List(l) => {
                let i = match idx {
                    Value::Number(n) => *n as i64,
                    _ => return Err(self.make_error("خطأ_نوع", "فهرس القائمة يجب أن يكون عددًا")),
                };
                let list = l.borrow();
                let len = list.len() as i64;
                let real_i = if i < 0 { i + len } else { i };
                if real_i < 0 || real_i >= len {
                    Err(self.make_error("خطأ_فهرس", &format!("الفهرس '{}' خارج حدود القائمة", i)))
                } else {
                    Ok(list[real_i as usize].clone())
                }
            }
            Value::Dict(d) => {
                let dict = d.borrow();
                for (k, v) in dict.iter() {
                    if values_equal(k, idx) {
                        return Ok(v.clone());
                    }
                }
                Err(self.make_error("خطأ_مفتاح", &format!("المفتاح '{}' غير موجود", self.dad_str(idx))))
            }
            Value::Str(s) => {
                let i = match idx {
                    Value::Number(n) => *n as i64,
                    _ => return Err(self.make_error("خطأ_نوع", "فهرس النص يجب أن يكون عددًا")),
                };
                let chars: Vec<char> = s.chars().collect();
                let len = chars.len() as i64;
                let real_i = if i < 0 { i + len } else { i };
                if real_i < 0 || real_i >= len {
                    Err(self.make_error("خطأ_فهرس", &format!("الفهرس '{}' خارج حدود النص", i)))
                } else {
                    Ok(Value::Str(chars[real_i as usize].to_string()))
                }
            }
            _ => Err(self.make_error("خطأ_نوع", "لا يمكن الفهرسة على هذا النوع من القيم")),
        }
    }

    fn attribute_value(&self, obj: &Value, name: &str) -> Result<Value, Signal> {
        match obj {
            Value::Instance(inst) => self.instance_get(inst, name),
            Value::Class(c) => {
                if let Some(m) = c.find_method(name) {
                    Ok(Value::Function(m))
                } else if let Some(v) = c.statics.get(name) {
                    Ok(v.clone())
                } else {
                    Err(self.make_error("خطأ_اسم", &format!("لا توجد خاصية باسم '{}'", name)))
                }
            }
            _ => Err(self.make_error("خطأ_اسم", &format!("لا توجد خاصية باسم '{}'", name))),
        }
    }

    fn instance_get(&self, inst: &Rc<RefCell<DadInstance>>, name: &str) -> Result<Value, Signal> {
        if let Some(v) = inst.borrow().fields.get(name) {
            return Ok(v.clone());
        }
        let klass = inst.borrow().klass.clone();
        if let Some(m) = klass.find_method(name) {
            return Ok(Value::Function(m.bind(Value::Instance(inst.clone()))));
        }
        let mut k = Some(klass.clone());
        while let Some(kk) = k {
            if let Some(v) = kk.statics.get(name) {
                return Ok(v.clone());
            }
            k = kk.base.clone();
        }
        Err(self.make_error(
            "خطأ_اسم",
            &format!("لا توجد خاصية أو دالة باسم '{}' في الصنف '{}'", name, klass.name),
        ))
    }

    fn binop(&self, op: &str, l: Value, r: Value) -> Result<Value, Signal> {
        use Value::*;
        match op {
            "+" => match (&l, &r) {
                (Number(a), Number(b)) => Ok(Number(a + b)),
                (Str(a), Str(b)) => Ok(Str(format!("{}{}", a, b))),
                (List(a), List(b)) => {
                    let mut v = a.borrow().clone();
                    v.extend(b.borrow().iter().cloned());
                    Ok(List(Rc::new(RefCell::new(v))))
                }
                _ => Err(self.make_error("خطأ_نوع", "عملية غير صالحة بين هذه الأنواع (+)")),
            },
            "-" => match (&l, &r) {
                (Number(a), Number(b)) => Ok(Number(a - b)),
                _ => Err(self.make_error("خطأ_نوع", "عملية غير صالحة بين هذه الأنواع (-)")),
            },
            "*" => match (&l, &r) {
                (Number(a), Number(b)) => Ok(Number(a * b)),
                (Str(s), Number(n)) | (Number(n), Str(s)) => {
                    Ok(Str(s.repeat(n.max(0.0) as usize)))
                }
                (List(a), Number(n)) => {
                    let mut v = Vec::new();
                    for _ in 0..(n.max(0.0) as usize) {
                        v.extend(a.borrow().iter().cloned());
                    }
                    Ok(List(Rc::new(RefCell::new(v))))
                }
                _ => Err(self.make_error("خطأ_نوع", "عملية غير صالحة بين هذه الأنواع (*)")),
            },
            "/" => match (&l, &r) {
                (Number(a), Number(b)) => {
                    if *b == 0.0 {
                        Err(self.make_error("خطأ_قسمة", "لا يمكن القسمة على صفر"))
                    } else {
                        Ok(Number(a / b))
                    }
                }
                _ => Err(self.make_error("خطأ_نوع", "عملية غير صالحة بين هذه الأنواع (/)")),
            },
            "//" => match (&l, &r) {
                (Number(a), Number(b)) => {
                    if *b == 0.0 {
                        Err(self.make_error("خطأ_قسمة", "لا يمكن القسمة على صفر"))
                    } else {
                        Ok(Number((a / b).floor()))
                    }
                }
                _ => Err(self.make_error("خطأ_نوع", "عملية غير صالحة بين هذه الأنواع (//)")),
            },
            "%" => match (&l, &r) {
                (Number(a), Number(b)) => {
                    if *b == 0.0 {
                        Err(self.make_error("خطأ_قسمة", "لا يمكن القسمة على صفر"))
                    } else {
                        Ok(Number(a - (a / b).floor() * b))
                    }
                }
                _ => Err(self.make_error("خطأ_نوع", "عملية غير صالحة بين هذه الأنواع (%)")),
            },
            "**" => match (&l, &r) {
                (Number(a), Number(b)) => Ok(Number(a.powf(*b))),
                _ => Err(self.make_error("خطأ_نوع", "عملية غير صالحة بين هذه الأنواع (**)")),
            },
            "==" => Ok(Bool(values_equal(&l, &r))),
            "!=" => Ok(Bool(!values_equal(&l, &r))),
            "<" | ">" | "<=" | ">=" => match (&l, &r) {
                (Number(a), Number(b)) => Ok(Bool(match op {
                    "<" => a < b,
                    ">" => a > b,
                    "<=" => a <= b,
                    _ => a >= b,
                })),
                (Str(a), Str(b)) => Ok(Bool(match op {
                    "<" => a < b,
                    ">" => a > b,
                    "<=" => a <= b,
                    _ => a >= b,
                })),
                _ => Err(self.make_error("خطأ_نوع", &format!("عملية غير صالحة بين هذه الأنواع ({})", op))),
            },
            _ => Err(self.make_error("استثناء", &format!("عامل غير معروف: {}", op))),
        }
    }

    pub fn dad_str(&self, v: &Value) -> String {
        match v {
            Value::NoneV => "عدم".to_string(),
            Value::Bool(true) => "صحيح".to_string(),
            Value::Bool(false) => "خطأ".to_string(),
            Value::Number(n) => {
                if n.fract() == 0.0 && n.is_finite() {
                    format!("{}", *n as i64)
                } else {
                    format!("{}", n)
                }
            }
            Value::Str(s) => s.clone(),
            Value::List(l) => {
                let items: Vec<String> = l.borrow().iter().map(|x| self.dad_repr(x)).collect();
                format!("[{}]", items.join(", "))
            }
            Value::Dict(d) => {
                let items: Vec<String> = d
                    .borrow()
                    .iter()
                    .map(|(k, v)| format!("{}: {}", self.dad_repr(k), self.dad_repr(v)))
                    .collect();
                format!("{{{}}}", items.join(", "))
            }
            Value::Instance(inst) => {
                let klass = inst.borrow().klass.clone();
                if class_ancestor_names(&klass).iter().any(|n| n == "استثناء") {
                    let msg = inst
                        .borrow()
                        .fields
                        .get("رسالة")
                        .map(|m| self.dad_str(m))
                        .unwrap_or_default();
                    if msg.is_empty() {
                        klass.name.clone()
                    } else {
                        format!("{}: {}", klass.name, msg)
                    }
                } else {
                    format!("<كائن من {}>", klass.name)
                }
            }
            Value::Function(f) => format!("<دالة {}>", f.decl.name),
            Value::Lambda(_) => "<دالة لامدا>".to_string(),
            Value::Native(_) => "<دالة مدمجة>".to_string(),
            Value::Class(c) => format!("<صنف {}>", c.name),
        }
    }

    fn dad_repr(&self, v: &Value) -> String {
        match v {
            Value::Str(s) => format!("\"{}\"", s),
            other => self.dad_str(other),
        }
    }
}

impl Default for Interpreter {
    fn default() -> Self {
        Interpreter::new()
    }
}
