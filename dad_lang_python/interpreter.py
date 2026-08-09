# -*- coding: utf-8 -*-
"""المفسّر (Tree-Walking Interpreter) للغة ضاد."""

import sys
import ast_nodes as A


class DadError(Exception):
    """خطأ عام أثناء تنفيذ برنامج ضاد (يُعرض للمستخدم برسالة عربية)."""
    def __init__(self, message, line=None, kind="استثناء"):
        self.message = message
        self.line = line
        self.kind = kind
        loc = f" (السطر {line})" if line else ""
        super().__init__(f"{message}{loc}")


class DadRaise(Exception):
    """يُستخدم لتنفيذ 'ارفع' وربطها بـ 'حاول/عدا'."""
    def __init__(self, value):
        self.value = value


class BreakSignal(Exception):
    pass


class ContinueSignal(Exception):
    pass


class ReturnSignal(Exception):
    def __init__(self, value):
        self.value = value


class Environment:
    __slots__ = ("vars", "parent")

    def __init__(self, parent=None):
        self.vars = {}
        self.parent = parent

    def get(self, name):
        env = self
        while env is not None:
            if name in env.vars:
                return env.vars[name]
            env = env.parent
        raise DadError(f"المتغيّر '{name}' غير معرّف", kind="خطأ_اسم")

    def set_existing_or_global(self, name, value):
        env = self
        while env is not None:
            if name in env.vars:
                env.vars[name] = value
                return
            env = env.parent
        self.vars[name] = value  # تعريف جديد في النطاق الحالي

    def define(self, name, value):
        self.vars[name] = value


class DadFunction:
    def __init__(self, decl: A.FuncDef, closure: Environment, interpreter):
        self.decl = decl
        self.closure = closure
        self.interpreter = interpreter
        self.bound_self = None

    def bind(self, instance):
        bound = DadFunction(self.decl, self.closure, self.interpreter)
        bound.bound_self = instance
        return bound

    def call(self, args):
        env = Environment(self.closure)
        params = list(self.decl.params)
        if self.bound_self is not None:
            if params and params[0] in ("نفسه", "self"):
                env.define(params[0], self.bound_self)
                params = params[1:]
        if len(args) > len(params):
            raise DadError(
                f"الدالة '{self.decl.name}' تستقبل {len(params)} معطى/معطيات لكن تم تمرير {len(args)}"
            )
        for i, p in enumerate(params):
            if i < len(args):
                env.define(p, args[i])
            else:
                default_expr = self.decl.defaults.get(p)
                if default_expr is None:
                    raise DadError(
                        f"معطى ناقص عند استدعاء '{self.decl.name}': '{p}'"
                    )
                env.define(p, self.interpreter.evaluate(default_expr, env))
        try:
            self.interpreter.exec_block(self.decl.body, env)
        except ReturnSignal as r:
            return r.value
        return None

    def __repr__(self):
        return f"<دالة {self.decl.name}>"


class DadLambda:
    def __init__(self, expr: A.LambdaExpr, closure, interpreter):
        self.expr = expr
        self.closure = closure
        self.interpreter = interpreter

    def call(self, args):
        env = Environment(self.closure)
        for p, a in zip(self.expr.params, args):
            env.define(p, a)
        return self.interpreter.evaluate(self.expr.body, env)


class NativeMethod:
    """يسمح بتعريف دالة مدمجة بلغة بايثون تتصرف كـ 'طريقة' (method) عادية
    قابلة للربط بكائن (bind) واستدعاء (call)، بنفس واجهة DadFunction."""
    def __init__(self, fn, bound_self=None):
        self.fn = fn  # fn(instance, *args)
        self.bound_self = bound_self

    def bind(self, instance):
        return NativeMethod(self.fn, bound_self=instance)

    def call(self, args):
        return self.fn(self.bound_self, *args)


class DadClass:
    def __init__(self, name, base, methods):
        self.name = name
        self.base = base
        self.methods = methods

    def find_method(self, name):
        if name in self.methods:
            return self.methods[name]
        if self.base is not None:
            return self.base.find_method(name)
        return None

    def call(self, args):
        instance = DadInstance(self)
        init = self.find_method("__تهيئة__") or self.find_method("__init__")
        if init is not None:
            init.bind(instance).call(args)
        return instance

    def __repr__(self):
        return f"<صنف {self.name}>"


class DadInstance:
    def __init__(self, klass: DadClass):
        self.klass = klass
        self.fields = {}

    def get(self, name):
        if name in self.fields:
            return self.fields[name]
        method = self.klass.find_method(name)
        if method is not None:
            return method.bind(self)
        raise DadError(f"لا توجد خاصية أو دالة باسم '{name}' في الصنف '{self.klass.name}'", kind="خطأ_اسم")

    def set(self, name, value):
        self.fields[name] = value

    def __repr__(self):
        return f"<كائن من {self.klass.name}>"


EXCEPTION_ROOT_NAME = "استثناء"


def class_ancestor_names(klass: DadClass):
    """يُرجع أسماء الصنف وكل أصنافه الأب صعودًا (تُستخدم لمطابقة 'عدا' هرميًا)."""
    names = []
    k = klass
    while k is not None:
        names.append(k.name)
        k = k.base
    return names


def is_exception_instance(value):
    return isinstance(value, DadInstance) and EXCEPTION_ROOT_NAME in class_ancestor_names(value.klass)


class DadModule:
    """يمثّل وحدة مستوردة (سواء وحدة قياسية مدمجة أو ملف .a آخر)."""
    def __init__(self, name, vars_dict):
        self.name = name
        self.vars = vars_dict

    def get(self, name):
        if name in self.vars:
            return self.vars[name]
        raise DadError(f"لا يوجد باسم '{name}' داخل الوحدة '{self.name}'")

    def __repr__(self):
        return f"<وحدة {self.name}>"


class PyModuleWrapper(DadModule):
    """يغلّف وحدة بايثون حقيقية (مثل math أو json) للوصول إليها من كود ضاد."""
    def __init__(self, name, py_module):
        super().__init__(name, {})
        self.py_module = py_module

    def get(self, name):
        if not hasattr(self.py_module, name):
            raise DadError(
                f"لا يوجد باسم '{name}' داخل وحدة بايثون '{self.name}'", kind="خطأ_اسم"
            )
        return getattr(self.py_module, name)

    def __repr__(self):
        return f"<وحدة بايثون {self.name}>"


def dad_str(value):
    if value is None:
        return "عدم"
    if value is True:
        return "صحيح"
    if value is False:
        return "خطأ"
    if is_exception_instance(value):
        message = value.fields.get("رسالة", "")
        return f"{value.klass.name}: {message}" if message else value.klass.name
    if isinstance(value, float) and value.is_integer():
        return str(int(value))
    if isinstance(value, list):
        return "[" + ", ".join(dad_repr(v) for v in value) + "]"
    if isinstance(value, dict):
        return "{" + ", ".join(f"{dad_repr(k)}: {dad_repr(v)}" for k, v in value.items()) + "}"
    return str(value)


def dad_repr(value):
    if isinstance(value, str):
        return f'"{value}"'
    return dad_str(value)


def is_truthy(value):
    if value is None or value is False:
        return False
    if value == 0 and not isinstance(value, bool):
        return False
    if value == "" or value == [] or value == {}:
        return False
    return True


class Interpreter:
    def __init__(self, base_dir="."):
        self.builtins_env = Environment()
        self.globals = Environment(self.builtins_env)
        self.base_dir = base_dir
        self.module_cache = {}
        self._setup_builtins()

    # ---------- الدوال المدمجة ----------
    def _setup_builtins(self):
        g = self.builtins_env

        def builtin_print(*args):
            print(" ".join(dad_str(a) for a in args))
            return None

        def builtin_input(prompt=""):
            return input(dad_str(prompt) if prompt != "" else "")

        def builtin_len(x):
            return len(x)

        def builtin_range(*args):
            return list(range(*[int(a) for a in args]))

        def builtin_int(x):
            return int(x)

        def builtin_float(x):
            return float(x)

        def builtin_str(x):
            return dad_str(x)

        def builtin_type(x):
            if isinstance(x, bool):
                return "منطقي"
            if isinstance(x, (int, float)):
                return "عدد"
            if isinstance(x, str):
                return "نص"
            if isinstance(x, list):
                return "قائمة"
            if isinstance(x, dict):
                return "قاموس"
            if x is None:
                return "عدم"
            return "كائن"

        def builtin_append(lst, item):
            lst.append(item)
            return None

        def _make_exception_init(default_kind_note=""):
            def init(instance, رسالة=""):
                instance.set("رسالة", رسالة)
                return None
            return init

        g.define("طباعة", builtin_print)
        g.define("مدخل", builtin_input)
        g.define("طول", builtin_len)
        g.define("مدى", builtin_range)
        g.define("عدد_صحيح", builtin_int)
        g.define("عدد_عشري", builtin_float)
        g.define("نص", builtin_str)
        g.define("نوع", builtin_type)
        g.define("أضف", builtin_append)

        exception_root = DadClass(
            "استثناء", None, {"__تهيئة__": NativeMethod(_make_exception_init())}
        )
        self.exception_classes = {"استثناء": exception_root}
        g.define("استثناء", exception_root)
        for exc_kind in (
            "خطأ_قيمة", "خطأ_نوع", "خطأ_قسمة",
            "خطأ_فهرس", "خطأ_مفتاح", "خطأ_اسم", "خطأ_استيراد",
        ):
            klass = DadClass(exc_kind, exception_root, {})
            self.exception_classes[exc_kind] = klass
            g.define(exc_kind, klass)

    # ---------- التنفيذ ----------
    def run(self, program: A.Program):
        self.exec_block(program.statements, self.globals)

    def exec_block(self, statements, env):
        for stmt in statements:
            self.execute(stmt, env)

    def execute(self, node, env):
        method = getattr(self, f"exec_{type(node).__name__}", None)
        if method is None:
            raise DadError(f"عبارة غير مدعومة: {type(node).__name__}")
        return method(node, env)

    def exec_ExprStatement(self, node, env):
        self.evaluate(node.expr, env)

    def exec_Assign(self, node, env):
        value = self.evaluate(node.value, env)
        target = node.target
        if node.op != "ASSIGN":
            current = self.evaluate(target, env)
            if node.op == "PLUS_ASSIGN":
                value = self.binop("+", current, value)
            elif node.op == "MINUS_ASSIGN":
                value = self.binop("-", current, value)
            elif node.op == "STAR_ASSIGN":
                value = self.binop("*", current, value)
            elif node.op == "SLASH_ASSIGN":
                value = self.binop("/", current, value)
        self.assign_target(target, value, env)

    def assign_target(self, target, value, env):
        if isinstance(target, A.Identifier):
            env.set_existing_or_global(target.name, value)
        elif isinstance(target, A.Attribute):
            obj = self.evaluate(target.obj, env)
            if isinstance(obj, DadInstance):
                obj.set(target.name, value)
            else:
                raise DadError("لا يمكن إسناد خاصية لهذا النوع من القيم")
        elif isinstance(target, A.Index):
            obj = self.evaluate(target.obj, env)
            idx = self.evaluate(target.index, env)
            obj[idx] = value
        else:
            raise DadError("هدف إسناد غير صالح")

    def exec_If(self, node, env):
        for cond, body in node.branches:
            if is_truthy(self.evaluate(cond, env)):
                self.exec_block(body, Environment(env))
                return
        if node.else_body is not None:
            self.exec_block(node.else_body, Environment(env))

    def exec_While(self, node, env):
        while is_truthy(self.evaluate(node.condition, env)):
            try:
                self.exec_block(node.body, Environment(env))
            except BreakSignal:
                break
            except ContinueSignal:
                continue

    def exec_For(self, node, env):
        iterable = self.evaluate(node.iterable, env)
        if isinstance(iterable, dict):
            iterable = list(iterable.keys())
        for item in iterable:
            loop_env = Environment(env)
            loop_env.define(node.var_name, item)
            try:
                self.exec_block(node.body, loop_env)
            except BreakSignal:
                break
            except ContinueSignal:
                continue

    def exec_FuncDef(self, node, env):
        func = DadFunction(node, env, self)
        env.define(node.name, func)

    def exec_ClassDef(self, node, env):
        base = None
        if node.base:
            base = env.get(node.base)
        methods = {}
        class_env = Environment(env)
        for stmt in node.body:
            if isinstance(stmt, A.FuncDef):
                methods[stmt.name] = DadFunction(stmt, class_env, self)
            else:
                self.execute(stmt, class_env)
        klass = DadClass(node.name, base, methods)
        env.define(node.name, klass)

    def exec_Return(self, node, env):
        value = self.evaluate(node.value, env) if node.value is not None else None
        raise ReturnSignal(value)

    def exec_Break(self, node, env):
        raise BreakSignal()

    def exec_Continue(self, node, env):
        raise ContinueSignal()

    def exec_ImportModule(self, node, env):
        module = self.load_module(node.module_name)
        bind_name = node.alias or node.module_name
        env.define(bind_name, module)

    def exec_ImportFrom(self, node, env):
        module = self.load_module(node.module_name)
        for name, alias in node.names:
            value = module.get(name)
            env.define(alias or name, value)

    def load_module(self, name):
        if name in self.module_cache:
            return self.module_cache[name]
        import modules as stdlib
        builtin = stdlib.get_builtin_module(name)
        if builtin is not None:
            self.module_cache[name] = builtin
            return builtin
        # محاولة تحميل ملف .a آخر من نفس مجلد البرنامج
        import os
        from parser import parse as parse_source
        path = os.path.join(self.base_dir, name + ".a")
        if not os.path.isfile(path):
            raise DadError(
                f"لم يتم العثور على الوحدة '{name}' (لا وحدة قياسية بهذا الاسم ولا ملف '{name}.a')"
            )
        with open(path, "r", encoding="utf-8") as f:
            source = f.read()
        program = parse_source(source)
        module_env = Environment(self.builtins_env)
        self.exec_block(program.statements, module_env)
        module = DadModule(name, module_env.vars)
        self.module_cache[name] = module
        return module

    def exec_ImportPython(self, node, env):
        module = self.load_python_module(node.module_name)
        env.define(node.alias, module)

    # الوحدات المسموح استيرادها من بايثون مباشرة (لأسباب أمنية، لا نسمح بوحدات
    # تنفّذ أوامر نظام أو تصل للشبكة أو الملفات مثل os أو subprocess أو socket)
    ALLOWED_PYTHON_MODULES = {
        "math", "random", "statistics", "itertools",
        "re", "datetime", "json", "collections", "functools", "string",
    }

    def load_python_module(self, name):
        cache_key = "بايثون:" + name
        if cache_key in self.module_cache:
            return self.module_cache[cache_key]
        if name not in self.ALLOWED_PYTHON_MODULES:
            allowed_list = "، ".join(sorted(self.ALLOWED_PYTHON_MODULES))
            raise DadError(
                f"استيراد وحدة بايثون '{name}' غير مسموح به لأسباب أمنية. "
                f"الوحدات المسموحة حاليًا: {allowed_list}",
                kind="خطأ_استيراد",
            )
        import importlib
        try:
            py_module = importlib.import_module(name)
        except ImportError:
            raise DadError(f"تعذّر العثور على وحدة بايثون '{name}'", kind="خطأ_استيراد")
        wrapper = PyModuleWrapper(name, py_module)
        self.module_cache[cache_key] = wrapper
        return wrapper

    def exec_Raise(self, node, env):
        value = self.evaluate(node.value, env) if node.value is not None else None
        raise DadRaise(value)

    def make_builtin_exception(self, kind, message):
        klass = self.exception_classes.get(kind) or self.exception_classes["استثناء"]
        return klass.call([message])

    def exec_TryStatement(self, node, env):
        try:
            try:
                self.exec_block(node.try_body, Environment(env))
            except DadRaise as r:
                bound, names = self._classify_raised(r.value)
                if not self._handle_except(node.except_clauses, names, bound, env):
                    raise
            except DadError as e:
                bound = self.make_builtin_exception(e.kind, e.message)
                _, names = self._classify_raised(bound)
                if not self._handle_except(node.except_clauses, names, bound, env):
                    raise
            except ZeroDivisionError:
                bound = self.make_builtin_exception("خطأ_قسمة", "لا يمكن القسمة على صفر")
                _, names = self._classify_raised(bound)
                if not self._handle_except(node.except_clauses, names, bound, env):
                    raise DadError("لا يمكن القسمة على صفر", kind="خطأ_قسمة")
            except (IndexError, KeyError, TypeError) as e:
                kind = "خطأ_فهرس" if isinstance(e, (IndexError, KeyError)) else "خطأ_نوع"
                bound = self.make_builtin_exception(kind, str(e))
                _, names = self._classify_raised(bound)
                if not self._handle_except(node.except_clauses, names, bound, env):
                    raise DadError(str(e), kind=kind)
        finally:
            if node.finally_body is not None:
                self.exec_block(node.finally_body, Environment(env))

    def _classify_raised(self, value):
        """يُرجع (القيمة كما هي، مجموعة كل الأسماء التي تلتقطها 'عدا' لهذه القيمة)
        بما يشمل تسلسل الأصناف الأب كاملًا (وراثة حقيقية)."""
        if isinstance(value, DadInstance):
            names = set(class_ancestor_names(value.klass))
        else:
            names = set()
        names.add("استثناء")  # 'عدا استثناء' يلتقط أي شيء دائمًا
        return value, names

    def _handle_except(self, except_clauses, matchable_names, bound_value, env):
        for exc_name, as_name, body in except_clauses:
            if exc_name is None or exc_name in matchable_names:
                catch_env = Environment(env)
                if as_name is not None:
                    catch_env.define(as_name, bound_value)
                self.exec_block(body, catch_env)
                return True
        return False

    # ---------- تقييم التعابير ----------
    def evaluate(self, node, env):
        method = getattr(self, f"eval_{type(node).__name__}", None)
        if method is None:
            raise DadError(f"تعبير غير مدعوم: {type(node).__name__}")
        return method(node, env)

    def eval_NumberLiteral(self, node, env):
        return node.value

    def eval_StringLiteral(self, node, env):
        return node.value

    def eval_BoolLiteral(self, node, env):
        return node.value

    def eval_NoneLiteral(self, node, env):
        return None

    def eval_ListLiteral(self, node, env):
        return [self.evaluate(e, env) for e in node.elements]

    def eval_DictLiteral(self, node, env):
        return {self.evaluate(k, env): self.evaluate(v, env) for k, v in node.pairs}

    def eval_Identifier(self, node, env):
        return env.get(node.name)

    def eval_LambdaExpr(self, node, env):
        return DadLambda(node, env, self)

    def eval_UnaryOp(self, node, env):
        val = self.evaluate(node.operand, env)
        if node.op == "-":
            return -val
        if node.op == "+":
            return +val
        if node.op == "not":
            return not is_truthy(val)
        raise DadError(f"عامل أحادي غير معروف: {node.op}")

    def eval_LogicalOp(self, node, env):
        left = self.evaluate(node.left, env)
        if node.op == "and":
            if not is_truthy(left):
                return left
            return self.evaluate(node.right, env)
        else:  # or
            if is_truthy(left):
                return left
            return self.evaluate(node.right, env)

    def eval_BinOp(self, node, env):
        left = self.evaluate(node.left, env)
        right = self.evaluate(node.right, env)
        return self.binop(node.op, left, right)

    def binop(self, op, left, right):
        try:
            if op == "+":
                return left + right
            if op == "-":
                return left - right
            if op == "*":
                return left * right
            if op == "/":
                return left / right
            if op == "//":
                return left // right
            if op == "%":
                return left % right
            if op == "**":
                return left ** right
            if op == "==":
                return left == right
            if op == "!=":
                return left != right
            if op == "<":
                return left < right
            if op == ">":
                return left > right
            if op == "<=":
                return left <= right
            if op == ">=":
                return left >= right
        except ZeroDivisionError:
            raise DadError("لا يمكن القسمة على صفر", kind="خطأ_قسمة")
        except TypeError:
            raise DadError(f"عملية غير صالحة بين هذه الأنواع ({op})", kind="خطأ_نوع")
        raise DadError(f"عامل غير معروف: {op}")

    def eval_Call(self, node, env):
        callee = self.evaluate(node.callee, env)
        args = [self.evaluate(a, env) for a in node.args]
        if isinstance(callee, (DadFunction, DadLambda, DadClass)):
            return callee.call(args)
        if callable(callee):
            return callee(*args)
        raise DadError("هذه القيمة ليست قابلة للاستدعاء (ليست دالة)")

    def eval_Index(self, node, env):
        obj = self.evaluate(node.obj, env)
        idx = self.evaluate(node.index, env)
        try:
            return obj[idx]
        except IndexError:
            raise DadError(f"الفهرس '{idx}' خارج حدود القائمة", kind="خطأ_فهرس")
        except KeyError:
            raise DadError(f"المفتاح '{idx}' غير موجود", kind="خطأ_مفتاح")
        except TypeError:
            raise DadError("لا يمكن الفهرسة بهذا الشكل على هذا النوع من القيم", kind="خطأ_نوع")

    def eval_Attribute(self, node, env):
        obj = self.evaluate(node.obj, env)
        if isinstance(obj, DadInstance):
            return obj.get(node.name)
        if isinstance(obj, DadClass):
            m = obj.find_method(node.name)
            if m is not None:
                return m
        if isinstance(obj, DadModule):
            return obj.get(node.name)
        raise DadError(f"لا توجد خاصية باسم '{node.name}'")


def run_source(source: str, base_dir="."):
    from parser import parse
    interpreter = Interpreter(base_dir=base_dir)
    program = parse(source)
    interpreter.run(program)
