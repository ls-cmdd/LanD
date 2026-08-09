# -*- coding: utf-8 -*-
"""
المكتبة القياسية المدمجة للغة ضاد.
كل وحدة هنا تُبنى عند أول استيراد لها فقط (lazy)، وتُغلَّف كـ DadModule.
"""

import math
import json as _json
import os as _os
import sys as _sys
import time as _time
import random as _random

# نستورد من interpreter داخل الدوال (وليس أعلى الملف) لتفادي أي مشاكل استيراد دائري
from interpreter import DadModule, DadError


def _math_module():
    def جذر(x):
        if x < 0:
            raise DadError("لا يمكن حساب الجذر التربيعي لعدد سالب")
        return math.sqrt(x)

    def قوة(base, exp):
        return base ** exp

    def أرضية(x):
        return math.floor(x)

    def سقف(x):
        return math.ceil(x)

    def مطلق(x):
        return abs(x)

    def جيب(x):
        return math.sin(x)

    def جتا(x):
        return math.cos(x)

    def ظا(x):
        return math.tan(x)

    def لوغاريتم(x, base=math.e):
        return math.log(x, base)

    vars_ = {
        "باي": math.pi,
        "الأس_الطبيعي": math.e,
        "جذر": جذر,
        "قوة": قوة,
        "أرضية": أرضية,
        "سقف": سقف,
        "مطلق": مطلق,
        "جيب": جيب,
        "جتا": جتا,
        "ظا": ظا,
        "لوغاريتم": لوغاريتم,
    }
    return DadModule("رياضيات", vars_)


def _json_module():
    def تحليل(نص):
        try:
            return _json.loads(نص)
        except _json.JSONDecodeError as e:
            raise DadError(f"نص JSON غير صالح: {e}")

    def تحويل_إلى_نص(قيمة, تنسيق_جميل=False):
        return _json.dumps(قيمة, ensure_ascii=False, indent=2 if تنسيق_جميل else None)

    vars_ = {
        "تحليل": تحليل,
        "تحويل_إلى_نص": تحويل_إلى_نص,
    }
    return DadModule("جيسون", vars_)


def _system_module():
    def مسار_حالي():
        return _os.getcwd()

    def قائمة_الملفات(مسار="."):
        return _os.listdir(مسار)

    def موجود(مسار):
        return _os.path.exists(مسار)

    def اقرأ_ملف(مسار):
        with open(مسار, "r", encoding="utf-8") as f:
            return f.read()

    def اكتب_ملف(مسار, محتوى):
        with open(مسار, "w", encoding="utf-8") as f:
            f.write(محتوى)
        return None

    vars_ = {
        "مسار_حالي": مسار_حالي,
        "قائمة_الملفات": قائمة_الملفات,
        "موجود": موجود,
        "اقرأ_ملف": اقرأ_ملف,
        "اكتب_ملف": اكتب_ملف,
        "معطيات_سطر_الأوامر": _sys.argv[2:] if len(_sys.argv) > 2 else [],
    }
    return DadModule("نظام", vars_)


def _time_module():
    def الآن():
        return _time.time()

    def التاريخ_والوقت():
        return _time.strftime("%Y-%m-%d %H:%M:%S")

    def نم(ثواني):
        _time.sleep(ثواني)
        return None

    vars_ = {
        "الآن": الآن,
        "التاريخ_والوقت": التاريخ_والوقت,
        "نم": نم,
    }
    return DadModule("وقت", vars_)


def _random_module():
    def عدد_عشوائي(أ, ب):
        return _random.randint(int(أ), int(ب))

    def عشوائي_عشري():
        return _random.random()

    def اختر(قائمة):
        if not قائمة:
            raise DadError("لا يمكن الاختيار من قائمة فارغة")
        return _random.choice(قائمة)

    def اخلط(قائمة):
        _random.shuffle(قائمة)
        return None

    vars_ = {
        "عدد_عشوائي": عدد_عشوائي,
        "عشوائي_عشري": عشوائي_عشري,
        "اختر": اختر,
        "اخلط": اخلط,
    }
    return DadModule("عشوائي", vars_)


_BUILDERS = {
    "رياضيات": _math_module,
    "جيسون": _json_module,
    "نظام": _system_module,
    "وقت": _time_module,
    "عشوائي": _random_module,
}


def get_builtin_module(name):
    """يُرجع وحدة قياسية مدمجة باسمها العربي، أو None إن لم تكن موجودة."""
    builder = _BUILDERS.get(name)
    if builder is None:
        return None
    return builder()
