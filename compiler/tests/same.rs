//! The answers of the Python compiler, which is the reference: some of them written down (tests/same.py --record), and, where there is
//! a Python and the rest of the repository, both compilers asked the same things.
use hotplot_compiler::bytes::sha1_hex;
use hotplot_compiler::json::{dump, parse};
use hotplot_compiler::service::call;
use serde_json::Value;
use std::path::Path;
use std::process::Command;

/// formulas can be deep, and the threads of tests have little room
fn with_room(work: fn()) {
    let done = std::thread::Builder::new().stack_size(1 << 30).spawn(work).map(|thread| thread.join());
    assert!(matches!(done, Ok(Ok(()))));
}

#[test]
fn recorded_answers() {
    with_room(|| {
        let all = parse(include_str!("answers.json")).unwrap_or_default();
        let rows = all.as_array().map_or(&[][..], |rows| rows);
        assert!(rows.len() > 1000, "tests/answers.json can't be read");
        let mut wrong = 0;
        for row in rows {
            let (request, answer) = (dump(&row[0]), call(&dump(&row[0])));
            let is_right = match &row[1] {
                Value::String(sum) => *sum == format!("sha1 {}", sha1_hex(&answer)),
                // `words` gives sets, in no order
                right => *right == parse(&answer).unwrap_or_default() && (dump(right) == answer || row[0]["do"] == "words"),
            };
            if !is_right {
                wrong += 1;
                if wrong < 10 {
                    println!("asked:    {request}\nPython:   {}\nanswered: {answer}\n", dump(&row[1]));
                }
            }
        }
        assert_eq!(wrong, 0, "of {} answers", rows.len());
    });
}

#[test]
fn same_as_python() {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let has_python = Command::new("python").arg("--version").output().is_ok_and(|done| done.status.success());
    if !has_python || !here.join("../hotplot/service.py").exists() {
        println!("no Python compiler to compare with");
        return;
    }
    // where cargo has put the programs
    let programs = Path::new(env!("CARGO_BIN_EXE_hotplot")).parent().unwrap_or(here);
    // three side by side, each asking every third request
    let parts = ["1/3", "2/3", "3/3"].map(|part| {
        Command::new("python").args(["tests/same.py", "examples", "docs", "tests", "graphs", "back", "renames", "settings", "commands", "--part", part]).current_dir(here).env("HOTPLOT_PROGRAMS", programs).spawn()
    });
    // (all are waited for, also when one fails)
    let done = parts.map(|part| part.and_then(|mut child| child.wait()).is_ok_and(|status| status.success()));
    assert!(done.iter().all(|fine| *fine), "the two compilers differ: python compiler/tests/same.py shows where");
}
