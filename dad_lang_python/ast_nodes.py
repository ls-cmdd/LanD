# -*- coding: utf-8 -*-
"""عُقد شجرة التركيب المجردة (AST nodes) للغة ضاد."""


class Node:
    _fields = ()

    def __repr__(self):
        parts = ", ".join(f"{f}={getattr(self, f)!r}" for f in self._fields)
        return f"{self.__class__.__name__}({parts})"


# ---------- التعابير (Expressions) ----------

class NumberLiteral(Node):
    _fields = ("value",)
    def __init__(self, value): self.value = value


class StringLiteral(Node):
    _fields = ("value",)
    def __init__(self, value): self.value = value


class BoolLiteral(Node):
    _fields = ("value",)
    def __init__(self, value): self.value = value


class NoneLiteral(Node):
    pass


class ListLiteral(Node):
    _fields = ("elements",)
    def __init__(self, elements): self.elements = elements


class DictLiteral(Node):
    _fields = ("pairs",)
    def __init__(self, pairs): self.pairs = pairs  # list of (key_node, value_node)


class Identifier(Node):
    _fields = ("name",)
    def __init__(self, name): self.name = name


class BinOp(Node):
    _fields = ("op", "left", "right")
    def __init__(self, op, left, right):
        self.op = op
        self.left = left
        self.right = right


class UnaryOp(Node):
    _fields = ("op", "operand")
    def __init__(self, op, operand):
        self.op = op
        self.operand = operand


class LogicalOp(Node):
    _fields = ("op", "left", "right")
    def __init__(self, op, left, right):
        self.op = op
        self.left = left
        self.right = right


class Call(Node):
    _fields = ("callee", "args")
    def __init__(self, callee, args):
        self.callee = callee
        self.args = args


class Index(Node):
    _fields = ("obj", "index")
    def __init__(self, obj, index):
        self.obj = obj
        self.index = index


class Attribute(Node):
    _fields = ("obj", "name")
    def __init__(self, obj, name):
        self.obj = obj
        self.name = name


class LambdaExpr(Node):
    _fields = ("params", "body")
    def __init__(self, params, body):
        self.params = params
        self.body = body


# ---------- العبارات (Statements) ----------

class Program(Node):
    _fields = ("statements",)
    def __init__(self, statements): self.statements = statements


class ExprStatement(Node):
    _fields = ("expr",)
    def __init__(self, expr): self.expr = expr


class Assign(Node):
    _fields = ("target", "value", "op")
    def __init__(self, target, value, op="="):
        self.target = target
        self.value = value
        self.op = op


class VarDecl(Node):
    """تعريف/تعيين متغير بسيط باسم مباشر (يشمل نفس الشيء مثل Assign باسم)."""
    _fields = ("name", "value")
    def __init__(self, name, value):
        self.name = name
        self.value = value


class If(Node):
    _fields = ("branches", "else_body")
    def __init__(self, branches, else_body):
        # branches: list of (condition, body)
        self.branches = branches
        self.else_body = else_body


class While(Node):
    _fields = ("condition", "body")
    def __init__(self, condition, body):
        self.condition = condition
        self.body = body


class For(Node):
    _fields = ("var_name", "iterable", "body")
    def __init__(self, var_name, iterable, body):
        self.var_name = var_name
        self.iterable = iterable
        self.body = body


class FuncDef(Node):
    _fields = ("name", "params", "defaults", "body")
    def __init__(self, name, params, defaults, body):
        self.name = name
        self.params = params
        self.defaults = defaults  # dict param_name -> default_expr (or None)
        self.body = body


class ClassDef(Node):
    _fields = ("name", "base", "body")
    def __init__(self, name, base, body):
        self.name = name
        self.base = base
        self.body = body


class Return(Node):
    _fields = ("value",)
    def __init__(self, value): self.value = value


class Break(Node):
    pass


class Continue(Node):
    pass


class TryStatement(Node):
    _fields = ("try_body", "except_clauses", "finally_body")
    def __init__(self, try_body, except_clauses, finally_body):
        self.try_body = try_body
        self.except_clauses = except_clauses  # list of (exc_name_or_None, as_name_or_None, body)
        self.finally_body = finally_body


class Raise(Node):
    _fields = ("value",)
    def __init__(self, value): self.value = value


class ImportModule(Node):
    """استورد وحدة [كـ اسم_مستعار]"""
    _fields = ("module_name", "alias")
    def __init__(self, module_name, alias=None):
        self.module_name = module_name
        self.alias = alias


class ImportFrom(Node):
    """من وحدة استورد اسم1 [كـ مستعار1], اسم2 [كـ مستعار2] ..."""
    _fields = ("module_name", "names")
    def __init__(self, module_name, names):
        self.module_name = module_name
        self.names = names  # قائمة من (اسم, مستعار_أو_عدم)


class ImportPython(Node):
    """استورد_بايثون "اسم_الوحدة" كـ اسم_مستعار"""
    _fields = ("module_name", "alias")
    def __init__(self, module_name, alias):
        self.module_name = module_name
        self.alias = alias
