#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
نقطة الدخول الرئيسية للغة "ضاد".
الاستخدام:
    python3 dad.py برنامجي.a
    python3 dad.py            # يفتح بيئة تفاعلية (REPL)
"""

import os
import sys
from lexer import LexError, tokenize
from parser import Parser, ParseError
from interpreter import Interpreter, DadError, DadRaise, dad_str


def run_file(path):
    if not path.endswith(".a"):
        print(f"تنبيه: يُفضّل أن ينتهي اسم الملف بامتداد .a (الملف الحالي: {path})")
    try:
        with open(path, "r", encoding="utf-8") as f:
            source = f.read()
    except FileNotFoundError:
        print(f"خطأ: لم يتم العثور على الملف '{path}'")
        sys.exit(1)

    base_dir = os.path.dirname(os.path.abspath(path))
    interpreter = Interpreter(base_dir=base_dir)
    try:
        tokens = tokenize(source)
        program = Parser(tokens).parse_program()
        interpreter.run(program)
    except LexError as e:
        print(f"خطأ لغوي: {e.message} (السطر {e.line})")
        sys.exit(1)
    except ParseError as e:
        print(f"خطأ نحوي: {e.message} (السطر {e.line})")
        sys.exit(1)
    except DadError as e:
        print(f"خطأ في التنفيذ: {e.message}")
        sys.exit(1)
    except DadRaise as e:
        print(f"استثناء غير مُعالَج: {dad_str(e.value)}")
        sys.exit(1)


def repl():
    print("مرحبًا بك في بيئة ضاد التفاعلية (REPL). اكتب 'خروج' للإنهاء.")
    interpreter = Interpreter()
    while True:
        try:
            line = input("ضاد> ")
        except EOFError:
            print()
            break
        if line.strip() == "خروج":
            break
        if line.strip() == "":
            continue

        buffer = line + "\n"
        # إن كان السطر يفتح كتلة (ينتهي بـ ':')، نستمر بقراءة الأسطر التالية
        # حتى يُدخِل المستخدم سطرًا فارغًا، تمامًا كما تعمل بيئة بايثون التفاعلية.
        if line.rstrip().endswith(":"):
            while True:
                try:
                    cont_line = input("...   ")
                except EOFError:
                    print()
                    break
                if cont_line.strip() == "":
                    break
                buffer += cont_line + "\n"

        try:
            tokens = tokenize(buffer)
            program = Parser(tokens).parse_program()
            interpreter.run(program)
        except LexError as e:
            print(f"خطأ لغوي: {e.message} (السطر {e.line})")
        except ParseError as e:
            print(f"خطأ نحوي: {e.message} (السطر {e.line})")
        except DadError as e:
            print(f"خطأ: {e.message}")
        except DadRaise as e:
            print(f"استثناء غير مُعالَج: {dad_str(e.value)}")


if __name__ == "__main__":
    if len(sys.argv) > 1:
        run_file(sys.argv[1])
    else:
        repl()
