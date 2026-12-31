"""hotplot import <graph.json> <project>    a graph becomes source files (--draft: also when names are missing)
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
hotplot play    [folder]                  the playground: write on the left, see the graph on the right (--port N; 8143)
hotplot differ  <a.json> <b.json>         what differs between two graphs (--normal: in what they say, not how it is spelled)
"""
import os
import sys


def main(argv=None):
    argv = list(sys.argv[1:] if argv is None else argv)
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")
    out = argv[argv.index("--out") + 1] if "--out" in argv[:-1] else None
    if out:
        del argv[argv.index("--out"):argv.index("--out") + 2]
    port = 8143
    if "--port" in argv[:-1]:
        port = int(argv[argv.index("--port") + 1])
        del argv[argv.index("--port"):argv.index("--port") + 2]
    flags = {a for a in argv if a.startswith("--")}
    words = [a for a in argv if not a.startswith("--")]
    known = {"import": {"--draft"}, "check": {"--strict"}, "build": {"--old-names", "--only-graph"}, "explain": set(), "differ": {"--normal"}, "play": set(), "tidy": {"--types", "--no-types"}, "types": set()}
    if not words or words[0] not in known or flags - known[words[0]]:
        raise SystemExit(__doc__)
    from .project import Project
    word, args = words[0], words[1:]
    if word == "play" and len(args) < 2:
        from .playground import serve
        return serve(*args, port=port)
    if word == "tidy" and args:
        from .syntax import SourceError
        from .tidy import tell_types, tidy, types_into
        for f in args:
            if os.path.isdir(f):
                if "--types" not in flags:
                    raise SystemExit("a whole project: only with --types; else name the files")
                for name, many in types_into(f):
                    print(f"{name}: {many} lines")
                continue
            with open(f, encoding="utf-8") as file:
                text = file.read()
            try:
                new = tell_types(text, "--types" in flags, f) if flags else tidy(text, f)
            except SourceError as e:
                raise SystemExit(str(e))
            if new != text:
                with open(f, "w", encoding="utf-8", newline="\n") as file:
                    file.write(new)
                print("tidied", f)
        return None
    if word == "import" and len(args) == 2:
        from .importer import take_over
        from .syntax import SourceError
        from .tidy import types_into
        take_over(args[0], args[1], "--draft" in flags)
        try:
            types_into(args[1])
        except (SystemExit, SourceError):                     # it works without them, too
            pass
        return None
    if word == "differ" and len(args) == 2:
        from .differ import compare
        return compare(*args, "--normal" in flags)
    if word == "explain" and len(args) in (1, 2):
        from .build import explain
        return print(explain(Project(args[1] if len(args) > 1 else "."), args[0]))
    if word == "types" and len(args) < 2:
        from .build import compile_project
        project = Project(args[0] if args else ".")
        for d, w in compile_project(project)[3].type_words():
            if w:
                print(f"{d['file']}:{d['line']}: {w} {d['name']}" + (f"({', '.join(d['params'])})" if d.get("params") else ""))
        return None
    if word in ("check", "build") and len(args) < 2:
        from .build import build, compile_project
        project = Project(args[0] if args else ".")
        if word == "build":
            build(project, out, "--old-names" in flags, "--only-graph" in flags)
            return None
        b = compile_project(project)[3]
        if "--strict" in flags and (missing := b.missing_types()):
            raise SystemExit("\n".join(missing) + f"\n{len(missing)} mistakes (hotplot tidy --types FILE or FOLDER writes the missing types)")
        for m in dict.fromkeys(map(str, b.slow + b.notes)):
            print("note:", m)
        return print(f"{len(b.names)} names, {len(b.decls)} items: no mistakes")
    raise SystemExit(__doc__)


if __name__ == "__main__":
    main()
