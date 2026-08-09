#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
مجموعة اختبارات آلية بسيطة (regression tests) للغة ضاد.
تُشغِّل كل ملف في examples/ وتتحقق من أن التنفيذ ينجح (رمز خروج 0).
لاختبار مخرجات محددة، أضف قاموس EXPECTED_SUBSTRINGS أدناه.

الاستخدام:
    python3 tests/run_examples.py
"""

import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
EXAMPLES_DIR = ROOT / "examples"
DAD_PY = ROOT / "dad.py"

# أمثلة يجب أن تفشل عمدًا (لاختبار رسائل الخطأ)، وليست جزءًا من الاختبار العام
# (اتركها فارغة الآن؛ كل أمثلة examples/ الحالية يجب أن تنجح)
EXPECTED_TO_FAIL = set()

# فحوصات إضافية: تأكد أن نص معين موجود في مخرجات ملف معين
EXPECTED_SUBSTRINGS = {
    "شامل.a": ["مرحبًا بالعالم", "المجموع هو: 15", "اسمي أحمد"],
    "استثناءات_مخصصة.a": [
        "التُقط كخطأ تحقق دقيق",
        "التُقط عبر الصنف الأب خطأ_تطبيق",
        "التُقط عبر الجذر استثناء",
        "صحيح: لم يتطابق مع الابن",
    ],
    "استثناءات_وبايثون.a": ["المتوسط الحسابي: 5.2", "رُفض الاستيراد كما هو متوقع"],
    "مكتبة_قياسية.a": ["الجذر التربيعي لـ 16: 4"],
}


def run_example(path: Path):
    result = subprocess.run(
        [sys.executable, str(DAD_PY), str(path)],
        capture_output=True,
        text=True,
        cwd=str(ROOT),
    )
    return result.returncode, result.stdout, result.stderr


def main():
    example_files = sorted(EXAMPLES_DIR.glob("*.a"))
    if not example_files:
        print("لم يتم العثور على أي ملفات أمثلة!")
        sys.exit(1)

    passed = 0
    failed = 0

    for path in example_files:
        name = path.name
        expected_fail = name in EXPECTED_TO_FAIL
        code, out, err = run_example(path)

        ok = (code != 0) if expected_fail else (code == 0)
        details = []

        if ok and name in EXPECTED_SUBSTRINGS:
            for substr in EXPECTED_SUBSTRINGS[name]:
                if substr not in out:
                    ok = False
                    details.append(f"  ⚠ لم يُعثر على النص المتوقع: {substr!r}")

        status = "✅ نجح" if ok else "❌ فشل"
        print(f"{status} — {name}")
        if not ok:
            print(f"  رمز الخروج: {code}")
            if out:
                print(f"  المخرجات: {out.strip()[:300]}")
            if err:
                print(f"  الأخطاء: {err.strip()[:300]}")
            for d in details:
                print(d)

        if ok:
            passed += 1
        else:
            failed += 1

    print()
    print(f"النتيجة النهائية: {passed} نجح، {failed} فشل، من أصل {len(example_files)}")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
