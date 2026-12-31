//! hotplot: the compiler on the command line. The same commands and words as `python -m hotplot`, without what needs Python:
//! the playground, "hooks" and "builds".
use hotplot_compiler::build::{Refused, compile, once, roomy};
use hotplot_compiler::bytes::{base64, from_base64};
use hotplot_compiler::differ::differences;
use hotplot_compiler::graphs::{items, load, normal_state, save};
use hotplot_compiler::importer::{rows_of, take_over};
use hotplot_compiler::json::Object;
use hotplot_compiler::project::{Files, Project, data_address};
use hotplot_compiler::python::plain_line_ends;
use hotplot_compiler::tidy::{retold, types_into};
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;
use std::{env, fs, io, thread};

const USAGE: &str = r#"hotplot import <graph.json> <project>    a graph becomes source files (--draft: also when names are missing)
hotplot check   [project]                 only read and check the source (--strict: every name has to say its type; for LLMs)
hotplot build   [project]                 the graph (project.json: "output")
        --out DIR       into DIR instead
        --old-names     everything with the names the graph had before (memory.json), for tools that know those
        --only-graph    without the other versions ("builds" of project.json)
hotplot explain <name> [project]          the Desmos formula of a name
hotplot tidy    <file.plot> ...           puts files into the standard layout
                [--types | --no-types]    also writes the type in front of every name (point P = ...), or takes them away.
                                          --types with a folder: only the types, in every file of the project
hotplot types   [project]                 every name with what it is and where it stands
hotplot differ  <a.json> <b.json>         what differs between two graphs (--normal: in what they say, not how it is spelled)
"#;

/// the flags of each command
const COMMANDS: [(&str, &[&str]); 7] = [
    ("import", &["--draft"]),
    ("check", &["--strict"]),
    ("build", &["--old-names", "--only-graph"]),
    ("explain", &[]),
    ("differ", &["--normal"]),
    ("tidy", &["--types", "--no-types"]),
    ("types", &[]),
];

/// why the program ends early
enum End {
    /// with these words
    Said(String),
    /// everything is said: only the number it ends with
    Code(u8),
}

impl From<Refused> for End {
    fn from(Refused(said): Refused) -> Self {
        End::Said(said)
    }
}

type Done = Result<(), End>;

fn main() -> ExitCode {
    // formulas can be deep; only what is used of this is taken from the memory
    let work = thread::Builder::new().stack_size(1 << 30).spawn(|| run(env::args().skip(1).collect()));
    match work.map(|thread| thread.join()) {
        Ok(Ok(Ok(()))) => ExitCode::SUCCESS,
        Ok(Ok(Err(End::Code(code)))) => code.into(),
        Ok(Ok(Err(End::Said(said)))) => {
            eprintln!("{said}");
            ExitCode::FAILURE
        }
        Ok(Err(_)) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("no thread to work in: {e}");
            ExitCode::FAILURE
        }
    }
}

/// a line of the answer; who stops reading (`hotplot types | head`) has seen enough
fn say(line: &str) {
    if writeln!(io::stdout(), "{line}").is_err() {
        std::process::exit(0);
    }
}

fn run(mut words: Vec<String>) -> Done {
    let usage = || Err(End::Said(USAGE.into()));
    let mut out = None;
    if let Some(at) = words.iter().position(|w| w == "--out").filter(|at| at + 1 < words.len()) {
        out = words.drain(at..at + 2).nth(1);
    }
    let (flags, words): (Vec<String>, Vec<String>) = words.into_iter().partition(|w| w.starts_with("--"));
    let words: Vec<&str> = words.iter().map(|w| w.as_str()).collect();
    let [command, args @ ..] = &words[..] else { return usage() };
    if *command == "play" {
        return Err(End::Said("the playground needs Python: python -m hotplot play".into()));
    }
    let known = COMMANDS.iter().find(|(name, _)| name == command).map(|(_, flags)| *flags);
    if known.is_none_or(|known| flags.iter().any(|f| !known.contains(&f.as_str()))) {
        return usage();
    }
    let has = |flag: &str| flags.iter().any(|f| f == flag);
    match (*command, args) {
        ("import", [graph, folder]) => import(graph, folder, has("--draft")),
        ("check", [] | [_]) => check(&project_in(args), has("--strict")),
        ("build", [] | [_]) => build(&project_in(args), out.as_deref(), has("--old-names"), has("--only-graph")),
        ("explain", [name, folder @ ..]) if folder.len() < 2 => {
            let folder = project_in(folder);
            let project = Project::new(&folder)?;
            say(&compile(&project)?.explain(&project, name)?);
            Ok(())
        }
        ("types", [] | [_]) => types(&project_in(args)),
        ("tidy", [_, ..]) => args.iter().try_for_each(|file| tidied(file, (!flags.is_empty()).then(|| has("--types")))),
        ("differ", [a, b]) => differ(a, b, has("--normal")),
        _ => usage(),
    }
}

/// a project in a folder
struct Folder(PathBuf);

fn project_in(args: &[&str]) -> Folder {
    Folder(full(args.first().unwrap_or(&".")))
}

/// a path from the root on, without . and ..
fn full(path: impl AsRef<Path>) -> PathBuf {
    let mut out = PathBuf::new();
    for part in std::path::absolute(&path).unwrap_or_else(|_| path.as_ref().into()).components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => _ = out.pop(),
            part => out.push(part),
        }
    }
    out
}

impl Files for Folder {
    fn text(&self, name: &str) -> Option<String> {
        fs::read(self.0.join(name)).ok().map(|raw| String::from_utf8_lossy(&raw).into_owned())
    }

    fn picture(&self, name: &str) -> Option<String> {
        fs::read(self.0.join(name)).ok().map(|raw| data_address(name, &base64(&raw)))
    }

    fn place(&self, name: &str) -> String {
        self.0.join(name).display().to_string()
    }
}

fn read(path: &str) -> Result<String, End> {
    fs::read_to_string(path).map(|text| plain_line_ends(&text)).map_err(|e| End::Said(format!("{path}: {e}")))
}

fn write(path: &Path, data: impl AsRef<[u8]>) -> Done {
    let folder = path.parent().map_or(Ok(()), fs::create_dir_all);
    folder.and_then(|()| fs::write(path, data)).map_err(|e| End::Said(format!("{}: {e}", path.display())))
}

fn graph(path: &str) -> Result<Object, End> {
    load(&read(path)?).map_err(|e| End::Said(format!("{path}: {e}")))
}

fn check(folder: &Folder, strict: bool) -> Done {
    let project = Project::new(folder)?;
    let done = compile(&project)?;
    let missing = if strict { done.missing_types() } else { vec![] };
    if !missing.is_empty() {
        return Err(End::Said(format!("{}\n{} mistakes (hotplot tidy --types FILE or FOLDER writes the missing types)", missing.join("\n"), missing.len())));
    }
    once(done.slow.iter().chain(&done.notes).cloned()).iter().for_each(|m| say(&format!("note: {m}")));
    say(&format!("{} names, {} items: no mistakes", done.b.names.len(), done.decls.len()));
    Ok(())
}

fn build(folder: &Folder, out: Option<&str>, old_names: bool, only_graph: bool) -> Done {
    let project = Project::new(folder)?;
    let mut done = compile(&project)?;
    if !project.set.builds.is_empty() && !only_graph {
        return Err(End::Said(format!("{}: \"builds\" are made by other programs, and only `python -m hotplot build` runs those (--only-graph: the graph without them)", folder.place("project.json"))));
    }
    done.slow.iter().chain(&done.notes).for_each(|m| say(m));
    if !done.hidden.is_empty() {
        say(&format!("uses hidden functions of Desmos ({}): the lines with them break if they are edited inside Desmos", done.hidden.join(", ")));
    }
    let many = items(&done.graph(&project, true)?).len(); // without the folders that are new
    say(&format!("{} names, {many} items, {} folders: no mistakes", done.b.names.len(), done.folders()));
    let mut path = full(folder.0.join(&project.set.root)).join(&project.set.output);
    if let Some(out) = out {
        path = full(out).join(path.file_name().unwrap_or_default());
    }
    let text = save(&done.graph(&project, old_names)?);
    write(&path, &text)?;
    say(&format!("{}: {} KB", path.display(), text.len() / 1024));
    Ok(())
}

fn types(folder: &Folder) -> Done {
    let project = Project::new(folder)?;
    for (d, word) in compile(&project)?.type_words() {
        let Some(word) = word else { continue };
        let params = d.params.as_ref().filter(|params| !params.is_empty()).map_or(String::new(), |params| format!("({})", params.join(", ")));
        say(&format!("{}: {word} {}{params}", d.at, d.name()));
    }
    Ok(())
}

/// types: write them (true), take them away (false), or leave them as they are
fn tidied(file: &str, types: Option<bool>) -> Done {
    if Path::new(file).is_dir() {
        if types != Some(true) {
            return Err(End::Said("a whole project: only with --types; else name the files".into()));
        }
        for (name, text, many) in types_into(&project_in(&[file]), file)? {
            write(&Path::new(file).join(&*name), text)?;
            say(&format!("{name}: {many} lines"));
        }
        return Ok(());
    }
    let text = read(file)?;
    let new = roomy(|| Ok(retold(&text, types, file)))?.map_err(|m| End::Said(m.to_string()))?;
    if new != text {
        write(Path::new(file), new)?;
        say(&format!("tidied {file}"));
    }
    Ok(())
}

fn differ(a: &str, b: &str, normal: bool) -> Done {
    let (mut a, mut b) = (graph(a)?, graph(b)?);
    if normal {
        (a, b) = (normal_state(&a, None), normal_state(&b, None));
    }
    let found = differences(&a, &b);
    found.iter().take(40).for_each(|m| say(m));
    say(&format!("{} differences", found.len()));
    if found.is_empty() { Ok(()) } else { Err(End::Code(1)) }
}

/// every file in a folder and the folders in it
fn files_under(folder: &Path) -> Vec<PathBuf> {
    let mut entries: Vec<PathBuf> = fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path()).collect();
    entries.sort();
    let is_folder = |path: &PathBuf| path.is_dir() && !path.is_symlink();
    entries.into_iter().flat_map(|path| if is_folder(&path) { files_under(&path) } else { vec![path] }).collect()
}

fn import(from: &str, folder: &str, draft: bool) -> Done {
    let folder = project_in(&[folder]);
    let state = graph(from)?;
    let (pictures, there) = (folder.0.join("pictures"), files_under(&folder.0));
    let is_source = |path: &&PathBuf| path.extension().is_some_and(|end| end == "plot");
    let sources: Vec<(String, String)> = there.iter().filter(is_source).filter_map(|path| {
        Some((path.file_name()?.to_string_lossy().into_owned(), plain_line_ends(&fs::read_to_string(path).ok()?)))
    }).collect();
    let mut project = Project::new(&folder)?;
    let made = take_over(&mut project, state, draft, &rows_of(&sources))?;
    if made.wrong != 1 {
        for path in there.iter().filter(|path| is_source(path) || path.parent() == Some(&pictures)) {
            fs::remove_file(path).map_err(|e| End::Said(format!("{}: {e}", path.display())))?;
        }
        fs::create_dir_all(&pictures).map_err(|e| End::Said(format!("{}: {e}", pictures.display())))?;
        for (name, text) in made.files.iter().filter(|(name, _)| *name != "project.json" || !project.known) {
            match text.split_once(',').filter(|_| name.starts_with("pictures/")) {
                Some((_, data)) => write(&folder.0.join(name), from_base64(data).unwrap_or_default())?,
                None => write(&folder.0.join(name), text)?,
            }
        }
    }
    made.said.iter().for_each(|m| say(m));
    if made.wrong != 0 {
        return Err(End::Code(made.wrong));
    }
    // it works without the types, too
    if let Ok(typed) = types_into(&folder, "") {
        for (name, text, _) in typed {
            write(&folder.0.join(&*name), text)?;
        }
    }
    Ok(())
}
