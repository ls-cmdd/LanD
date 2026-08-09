# -*- coding: utf-8 -*-
"""
المحلل اللغوي (Lexer) للغة "ضاد"
يحوّل النص الخام إلى قائمة من الرموز (Tokens) تشمل:
- الأرقام، النصوص، المعرفات، الكلمات المفتاحية
- الرموز والعوامل
- NEWLINE / INDENT / DEDENT لتحديد الكتل بالمسافات البادئة
"""

# جدول تطبيع الأرقام العربية/الهندية إلى أرقام لاتينية
ARABIC_DIGITS = "٠١٢٣٤٥٦٧٨٩"
LATIN_DIGITS = "0123456789"
DIGIT_MAP = str.maketrans(ARABIC_DIGITS, LATIN_DIGITS)

KEYWORDS = {
    "دالة": "DEF",
    "أرجع": "RETURN",
    "إذا": "IF",
    "وإلا_إذا": "ELIF",
    "وإلا": "ELSE",
    "طالما": "WHILE",
    "لكل": "FOR",
    "في": "IN",
    "توقف": "BREAK",
    "استمر": "CONTINUE",
    "صنف": "CLASS",
    "استورد": "IMPORT",
    "استورد_بايثون": "IMPORT_PY",
    "من": "FROM",
    "حاول": "TRY",
    "عدا": "EXCEPT",
    "أخيرًا": "FINALLY",
    "أخيرا": "FINALLY",
    "ارفع": "RAISE",
    "صحيح": "TRUE",
    "خطأ": "FALSE",
    "عدم": "NONE",
    "و": "AND",
    "أو": "OR",
    "ليس": "NOT",
    "مع": "WITH",
    "كـ": "AS",
    "كَ": "AS",
    "لامدا": "LAMBDA",
}


class Token:
    __slots__ = ("type", "value", "line", "col")

    def __init__(self, type_, value, line, col):
        self.type = type_
        self.value = value
        self.line = line
        self.col = col

    def __repr__(self):
        return f"Token({self.type}, {self.value!r}, line={self.line})"


class LexError(Exception):
    def __init__(self, message, line):
        self.message = message
        self.line = line
        super().__init__(f"خطأ لغوي في السطر {line}: {message}")


import unicodedata


def _is_ident_start(ch):
    return ch.isalpha() or ch == "_"


def _is_ident_continue(ch):
    # يشمل الحروف والأرقام والشرطة السفلية، بالإضافة إلى علامات التشكيل العربية
    # (مثل الفتحة والتنوين) التي تُصنَّف كعلامات غير متباعدة (Mn) في يونيكود.
    return ch.isalnum() or ch == "_" or unicodedata.category(ch) == "Mn"


def tokenize(source: str):
    """يحوّل النص المصدري إلى قائمة Tokens."""
    tokens = []
    indent_stack = [0]
    line_no = 1
    i = 0
    n = len(source)
    at_line_start = True
    paren_depth = 0  # عند وجود أقواس مفتوحة، نتجاهل NEWLINE/INDENT

    while i < n:
        if at_line_start and paren_depth == 0:
            # قياس المسافة البادئة لهذا السطر
            start = i
            indent = 0
            while i < n and source[i] in (" ", "\t"):
                indent += 1 if source[i] == " " else 8
                i += 1
            # سطر فارغ أو تعليق بالكامل: تجاهل حساب الإزاحة
            if i < n and source[i] in ("\n", "\r"):
                # سطر فارغ، تخطّه دون NEWLINE
                if source[i] == "\r" and i + 1 < n and source[i + 1] == "\n":
                    i += 1
                i += 1
                line_no += 1
                continue
            if i < n and source[i] == "#":
                while i < n and source[i] not in ("\n", "\r"):
                    i += 1
                continue
            if i >= n:
                break
            if indent > indent_stack[-1]:
                indent_stack.append(indent)
                tokens.append(Token("INDENT", indent, line_no, 0))
            while indent < indent_stack[-1]:
                indent_stack.pop()
                tokens.append(Token("DEDENT", indent, line_no, 0))
            if indent != indent_stack[-1]:
                raise LexError("مسافة بادئة غير متطابقة (indentation error)", line_no)
            at_line_start = False
            continue

        ch = source[i]

        if ch in (" ", "\t"):
            i += 1
            continue

        if ch == "#":
            while i < n and source[i] not in ("\n", "\r"):
                i += 1
            continue

        if ch in ("\n", "\r"):
            if ch == "\r" and i + 1 < n and source[i + 1] == "\n":
                i += 1
            i += 1
            line_no += 1
            if paren_depth == 0:
                tokens.append(Token("NEWLINE", "\\n", line_no - 1, 0))
                at_line_start = True
            continue

        # نصوص ثلاثية الاقتباس (تعليقات/توثيق متعدد الأسطر)
        if source.startswith('"""', i):
            end = source.find('"""', i + 3)
            if end == -1:
                raise LexError("نص ثلاثي غير مغلق", line_no)
            text = source[i + 3:end]
            line_no += text.count("\n")
            i = end + 3
            continue

        # النصوص العادية
        if ch in ('"', "'"):
            quote = ch
            j = i + 1
            buf = []
            while j < n and source[j] != quote:
                if source[j] == "\\" and j + 1 < n:
                    nxt = source[j + 1]
                    escapes = {"n": "\n", "t": "\t", '"': '"', "'": "'", "\\": "\\"}
                    buf.append(escapes.get(nxt, nxt))
                    j += 2
                else:
                    if source[j] == "\n":
                        line_no += 1
                    buf.append(source[j])
                    j += 1
            if j >= n:
                raise LexError("نص غير مغلق (missing closing quote)", line_no)
            tokens.append(Token("STRING", "".join(buf), line_no, i))
            i = j + 1
            continue

        # الأرقام (تدعم العربية واللاتينية والفواصل العشرية)
        if ch.isdigit() or ch in ARABIC_DIGITS:
            j = i
            buf = []
            has_dot = False
            while j < n and (source[j].isdigit() or source[j] in ARABIC_DIGITS or (source[j] == "." and not has_dot)):
                if source[j] == ".":
                    has_dot = True
                buf.append(source[j].translate(DIGIT_MAP))
                j += 1
            text = "".join(buf)
            value = float(text) if has_dot else int(text)
            tokens.append(Token("NUMBER", value, line_no, i))
            i = j
            continue

        # المعرفات والكلمات المفتاحية (تدعم يونيكود العربي)
        if _is_ident_start(ch):
            j = i
            while j < n and _is_ident_continue(source[j]):
                j += 1
            word = source[i:j]
            if word in KEYWORDS:
                tokens.append(Token(KEYWORDS[word], word, line_no, i))
            else:
                tokens.append(Token("IDENT", word, line_no, i))
            i = j
            continue

        # الرموز والعوامل (مرتبة من الأطول إلى الأقصر لتفادي التعارض)
        three_char_ops = {"**=": "POW_ASSIGN"}
        two_char_ops = {
            "==": "EQ", "!=": "NEQ", "<=": "LE", ">=": "GE",
            "->": "ARROW", "//": "FLOORDIV", "**": "POW",
            "+=": "PLUS_ASSIGN", "-=": "MINUS_ASSIGN",
            "*=": "STAR_ASSIGN", "/=": "SLASH_ASSIGN",
        }
        matched = False
        for op_len, table in ((3, three_char_ops), (2, two_char_ops)):
            candidate = source[i:i + op_len]
            if candidate in table:
                tokens.append(Token(table[candidate], candidate, line_no, i))
                i += op_len
                matched = True
                break
        if matched:
            continue

        single_char_ops = {
            "+": "PLUS", "-": "MINUS", "*": "STAR", "/": "SLASH", "%": "MOD",
            "=": "ASSIGN", "<": "LT", ">": "GT",
            "(": "LPAREN", ")": "RPAREN",
            "[": "LBRACKET", "]": "RBRACKET",
            "{": "LBRACE", "}": "RBRACE",
            ",": "COMMA", ":": "COLON", ".": "DOT", ";": "SEMICOLON",
        }
        if ch in single_char_ops:
            if ch in "([{":
                paren_depth += 1
            elif ch in ")]}":
                paren_depth = max(0, paren_depth - 1)
            tokens.append(Token(single_char_ops[ch], ch, line_no, i))
            i += 1
            continue

        raise LexError(f"رمز غير معروف: '{ch}'", line_no)

    # إغلاق أي سطر مفتوح وإضافة DEDENT النهائية
    if tokens and tokens[-1].type != "NEWLINE":
        tokens.append(Token("NEWLINE", "\\n", line_no, 0))
    while len(indent_stack) > 1:
        indent_stack.pop()
        tokens.append(Token("DEDENT", 0, line_no, 0))
    tokens.append(Token("EOF", None, line_no, 0))
    return tokens
