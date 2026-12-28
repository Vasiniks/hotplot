//! Answers requests of service.rs: one JSON a line in, one a line out (tests/same.py asks both compilers this way).
use std::io::{BufRead, Write, stdin, stdout};

fn main() {
    let answers = || {
        let mut out = stdout().lock();
        for request in stdin().lock().lines().map_while(Result::ok) {
            if writeln!(out, "{}", hotplot_compiler::service::call(&request)).and_then(|()| out.flush()).is_err() {
                break;
            }
        }
    };
    let roomy = std::thread::Builder::new().stack_size(1 << 30).spawn(answers);
    if roomy.map(|t| t.join()).is_err() {
        std::process::exit(1);
    }
}
