// نقطة الدخول الرئيسية للغة "ضاد" — نسخة Rust.
mod ast;
mod interpreter;
mod lexer;
mod parser;

use interpreter::{Interpreter, Signal};
use std::env;
use std::fs;
use std::process;

fn run_file(path: &str) {
    let source = match fs::read_to_string(path) {
        Ok(s) => s,
        Err(_) => {
            eprintln!("خطأ: لم يتم العثور على الملف '{}'", path);
            process::exit(1);
        }
    };

    let tokens = match lexer::tokenize(&source) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("{}", e);
            process::exit(1);
        }
    };

    let mut p = parser::Parser::new(tokens);
    let program = match p.parse_program() {
        Ok(prog) => prog,
        Err(e) => {
            eprintln!("{}", e);
            process::exit(1);
        }
    };

    let interp = Interpreter::new();
    match interp.run(&program) {
        Ok(()) => {}
        Err(Signal::Raise(v)) => {
            eprintln!("استثناء غير مُعالَج: {}", interp.dad_str(&v));
            process::exit(1);
        }
        Err(_) => {
            eprintln!("خطأ داخلي: استخدام غير صحيح لـ 'أرجع/توقف/استمر' خارج سياقها المسموح");
            process::exit(1);
        }
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() > 1 {
        run_file(&args[1]);
    } else {
        eprintln!("الاستخدام: dad برنامجك.a");
        eprintln!("(بيئة REPL التفاعلية غير متوفرة بعد في نسخة Rust — استخدم نسخة Python لذلك حاليًا)");
        process::exit(1);
    }
}
