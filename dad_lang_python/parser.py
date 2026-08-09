# -*- coding: utf-8 -*-
"""المحلل النحوي (Parser) للغة ضاد — يبني شجرة AST من قائمة الرموز (Tokens)."""

from lexer import tokenize
import ast_nodes as A


class ParseError(Exception):
    def __init__(self, message, line):
        self.message = message
        self.line = line
        super().__init__(f"خطأ نحوي في السطر {line}: {message}")


class Parser:
    def __init__(self, tokens):
        self.tokens = tokens
        self.pos = 0

    # ---------- أدوات مساعدة ----------
    def peek(self, offset=0):
        return self.tokens[min(self.pos + offset, len(self.tokens) - 1)]

    def current(self):
        return self.tokens[self.pos]

    def advance(self):
        tok = self.tokens[self.pos]
        if self.pos < len(self.tokens) - 1:
            self.pos += 1
        return tok

    def check(self, type_):
        return self.current().type == type_

    def match(self, *types):
        if self.current().type in types:
            return self.advance()
        return None

    def expect(self, type_, msg=None):
        if self.current().type != type_:
            got = self.current()
            raise ParseError(
                msg or f"كنت أتوقع '{type_}' لكن وجدت '{got.value}'", got.line
            )
        return self.advance()

    def skip_newlines(self):
        while self.check("NEWLINE"):
            self.advance()

    # ---------- نقطة الدخول ----------
    def parse_program(self):
        statements = []
        self.skip_newlines()
        while not self.check("EOF"):
            statements.append(self.parse_statement())
            self.skip_newlines()
        return A.Program(statements)

    # ---------- العبارات ----------
    def parse_block(self):
        """يتوقع NEWLINE ثم INDENT ... DEDENT"""
        self.skip_newlines_before_block()
        self.expect("INDENT", "كنت أتوقع بداية كتلة مُزاحة (indented block)")
        stmts = []
        while not self.check("DEDENT") and not self.check("EOF"):
            self.skip_newlines()
            if self.check("DEDENT") or self.check("EOF"):
                break
            stmts.append(self.parse_statement())
            self.skip_newlines()
        self.expect("DEDENT", "كنت أتوقع نهاية الكتلة (dedent)")
        return stmts

    def skip_newlines_before_block(self):
        if self.check("NEWLINE"):
            self.advance()
        self.skip_newlines()

    def parse_statement(self):
        t = self.current().type
        if t == "IF":
            return self.parse_if()
        if t == "WHILE":
            return self.parse_while()
        if t == "FOR":
            return self.parse_for()
        if t == "DEF":
            return self.parse_funcdef()
        if t == "CLASS":
            return self.parse_classdef()
        if t == "RETURN":
            return self.parse_return()
        if t == "BREAK":
            self.advance()
            self.expect("NEWLINE")
            return A.Break()
        if t == "CONTINUE":
            self.advance()
            self.expect("NEWLINE")
            return A.Continue()
        if t == "TRY":
            return self.parse_try()
        if t == "RAISE":
            return self.parse_raise()
        if t == "IMPORT_PY":
            return self.parse_import_python()
        if t == "IMPORT":
            return self.parse_import_module()
        if t == "FROM":
            return self.parse_from_import()
        return self.parse_expr_statement()

    def parse_if(self):
        self.expect("IF")
        cond = self.parse_expression()
        self.expect("COLON")
        body = self.parse_block()
        branches = [(cond, body)]
        while self.check("ELIF"):
            self.advance()
            c = self.parse_expression()
            self.expect("COLON")
            b = self.parse_block()
            branches.append((c, b))
        else_body = None
        if self.check("ELSE"):
            self.advance()
            self.expect("COLON")
            else_body = self.parse_block()
        return A.If(branches, else_body)

    def parse_while(self):
        self.expect("WHILE")
        cond = self.parse_expression()
        self.expect("COLON")
        body = self.parse_block()
        return A.While(cond, body)

    def parse_for(self):
        self.expect("FOR")
        name_tok = self.expect("IDENT")
        self.expect("IN")
        iterable = self.parse_expression()
        self.expect("COLON")
        body = self.parse_block()
        return A.For(name_tok.value, iterable, body)

    def parse_funcdef(self):
        self.expect("DEF")
        name_tok = self.expect("IDENT")
        self.expect("LPAREN")
        params = []
        defaults = {}
        while not self.check("RPAREN"):
            p_tok = self.expect("IDENT")
            params.append(p_tok.value)
            if self.check("ASSIGN"):
                self.advance()
                defaults[p_tok.value] = self.parse_expression()
            else:
                defaults[p_tok.value] = None
            if self.check("COMMA"):
                self.advance()
        self.expect("RPAREN")
        if self.check("ARROW"):
            self.advance()
            self.parse_type_hint()  # نتجاهل تلميح النوع في المفسر (نجمعه لاحقًا للتحقق الساكن)
        self.expect("COLON")
        body = self.parse_block()
        return A.FuncDef(name_tok.value, params, defaults, body)

    def parse_type_hint(self):
        # تلميح نوع بسيط: معرف واحد فقط في هذا الإصدار
        self.expect("IDENT")

    def parse_classdef(self):
        self.expect("CLASS")
        name_tok = self.expect("IDENT")
        base = None
        if self.check("LPAREN"):
            self.advance()
            if not self.check("RPAREN"):
                base_tok = self.expect("IDENT")
                base = base_tok.value
            self.expect("RPAREN")
        self.expect("COLON")
        body = self.parse_block()
        return A.ClassDef(name_tok.value, base, body)

    def parse_return(self):
        self.expect("RETURN")
        value = None
        if not self.check("NEWLINE"):
            value = self.parse_expression()
        self.expect("NEWLINE")
        return A.Return(value)

    def parse_try(self):
        self.expect("TRY")
        self.expect("COLON")
        try_body = self.parse_block()
        except_clauses = []
        while self.check("EXCEPT"):
            self.advance()
            exc_name = None
            as_name = None
            if not self.check("COLON"):
                exc_tok = self.expect("IDENT")
                exc_name = exc_tok.value
                if self.check("AS"):
                    self.advance()
                    as_tok = self.expect("IDENT")
                    as_name = as_tok.value
            self.expect("COLON")
            body = self.parse_block()
            except_clauses.append((exc_name, as_name, body))
        finally_body = None
        if self.check("FINALLY"):
            self.advance()
            self.expect("COLON")
            finally_body = self.parse_block()
        return A.TryStatement(try_body, except_clauses, finally_body)

    def parse_raise(self):
        self.expect("RAISE")
        value = None
        if not self.check("NEWLINE"):
            value = self.parse_expression()
        self.expect("NEWLINE")
        return A.Raise(value)

    def parse_import_python(self):
        self.expect("IMPORT_PY")
        name_tok = self.expect("STRING", "اسم وحدة بايثون يجب أن يكون نصًا بين علامتي اقتباس")
        if not self.check("AS"):
            raise ParseError(
                "يجب تحديد اسم عربي للوحدة بعد الاستيراد، مثال: "
                f'استورد_بايثون "{name_tok.value}" كـ اسم',
                name_tok.line,
            )
        self.advance()
        alias_tok = self.expect("IDENT")
        self.expect("NEWLINE")
        return A.ImportPython(name_tok.value, alias_tok.value)

    def parse_import_module(self):
        self.expect("IMPORT")
        name_tok = self.expect("IDENT", "اسم الوحدة المطلوب استيرادها غير موجود")
        alias = None
        if self.check("AS"):
            self.advance()
            alias = self.expect("IDENT").value
        self.expect("NEWLINE")
        return A.ImportModule(name_tok.value, alias)

    def parse_from_import(self):
        self.expect("FROM")
        module_tok = self.expect("IDENT")
        self.expect("IMPORT")
        names = []
        while True:
            n_tok = self.expect("IDENT")
            alias = None
            if self.check("AS"):
                self.advance()
                alias = self.expect("IDENT").value
            names.append((n_tok.value, alias))
            if self.check("COMMA"):
                self.advance()
                continue
            break
        self.expect("NEWLINE")
        return A.ImportFrom(module_tok.value, names)

    def parse_expr_statement(self):
        expr = self.parse_expression()
        if self.current().type in (
            "ASSIGN", "PLUS_ASSIGN", "MINUS_ASSIGN", "STAR_ASSIGN", "SLASH_ASSIGN"
        ):
            op_tok = self.advance()
            value = self.parse_expression()
            self.expect("NEWLINE")
            return A.Assign(expr, value, op_tok.type)
        self.expect("NEWLINE")
        return A.ExprStatement(expr)

    # ---------- التعابير (بحسب أولوية العمليات) ----------
    def parse_expression(self):
        return self.parse_lambda()

    def parse_lambda(self):
        if self.check("LAMBDA"):
            self.advance()
            params = []
            while not self.check("COLON"):
                p_tok = self.expect("IDENT")
                params.append(p_tok.value)
                if self.check("COMMA"):
                    self.advance()
            self.expect("COLON")
            body = self.parse_or()
            return A.LambdaExpr(params, body)
        return self.parse_or()

    def parse_or(self):
        left = self.parse_and()
        while self.check("OR"):
            self.advance()
            right = self.parse_and()
            left = A.LogicalOp("or", left, right)
        return left

    def parse_and(self):
        left = self.parse_not()
        while self.check("AND"):
            self.advance()
            right = self.parse_not()
            left = A.LogicalOp("and", left, right)
        return left

    def parse_not(self):
        if self.check("NOT"):
            self.advance()
            operand = self.parse_not()
            return A.UnaryOp("not", operand)
        return self.parse_comparison()

    def parse_comparison(self):
        left = self.parse_add_sub()
        ops = {"EQ": "==", "NEQ": "!=", "LT": "<", "GT": ">", "LE": "<=", "GE": ">="}
        while self.current().type in ops:
            op_tok = self.advance()
            right = self.parse_add_sub()
            left = A.BinOp(ops[op_tok.type], left, right)
        return left

    def parse_add_sub(self):
        left = self.parse_mul_div()
        while self.current().type in ("PLUS", "MINUS"):
            op_tok = self.advance()
            right = self.parse_mul_div()
            left = A.BinOp("+" if op_tok.type == "PLUS" else "-", left, right)
        return left

    def parse_mul_div(self):
        left = self.parse_unary()
        while self.current().type in ("STAR", "SLASH", "MOD", "FLOORDIV"):
            op_tok = self.advance()
            right = self.parse_unary()
            op_map = {"STAR": "*", "SLASH": "/", "MOD": "%", "FLOORDIV": "//"}
            left = A.BinOp(op_map[op_tok.type], left, right)
        return left

    def parse_unary(self):
        if self.current().type in ("MINUS", "PLUS"):
            op_tok = self.advance()
            operand = self.parse_unary()
            return A.UnaryOp("-" if op_tok.type == "MINUS" else "+", operand)
        return self.parse_power()

    def parse_power(self):
        left = self.parse_postfix()
        if self.check("POW"):
            self.advance()
            right = self.parse_unary()  # يمين-ترابطي
            return A.BinOp("**", left, right)
        return left

    def parse_postfix(self):
        expr = self.parse_primary()
        while True:
            if self.check("LPAREN"):
                self.advance()
                args = []
                while not self.check("RPAREN"):
                    args.append(self.parse_expression())
                    if self.check("COMMA"):
                        self.advance()
                self.expect("RPAREN")
                expr = A.Call(expr, args)
            elif self.check("LBRACKET"):
                self.advance()
                index = self.parse_expression()
                self.expect("RBRACKET")
                expr = A.Index(expr, index)
            elif self.check("DOT"):
                self.advance()
                name_tok = self.expect("IDENT")
                expr = A.Attribute(expr, name_tok.value)
            else:
                break
        return expr

    def parse_primary(self):
        tok = self.current()
        if tok.type == "NUMBER":
            self.advance()
            return A.NumberLiteral(tok.value)
        if tok.type == "STRING":
            self.advance()
            return A.StringLiteral(tok.value)
        if tok.type == "TRUE":
            self.advance()
            return A.BoolLiteral(True)
        if tok.type == "FALSE":
            self.advance()
            return A.BoolLiteral(False)
        if tok.type == "NONE":
            self.advance()
            return A.NoneLiteral()
        if tok.type == "IDENT":
            self.advance()
            return A.Identifier(tok.value)
        if tok.type == "LPAREN":
            self.advance()
            expr = self.parse_expression()
            self.expect("RPAREN")
            return expr
        if tok.type == "LBRACKET":
            self.advance()
            elements = []
            while not self.check("RBRACKET"):
                elements.append(self.parse_expression())
                if self.check("COMMA"):
                    self.advance()
            self.expect("RBRACKET")
            return A.ListLiteral(elements)
        if tok.type == "LBRACE":
            self.advance()
            pairs = []
            while not self.check("RBRACE"):
                key = self.parse_expression()
                self.expect("COLON")
                value = self.parse_expression()
                pairs.append((key, value))
                if self.check("COMMA"):
                    self.advance()
            self.expect("RBRACE")
            return A.DictLiteral(pairs)
        raise ParseError(f"تعبير غير متوقع: '{tok.value}'", tok.line)


def parse(source: str) -> A.Program:
    tokens = tokenize(source)
    parser = Parser(tokens)
    return parser.parse_program()
