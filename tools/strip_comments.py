import argparse, ast, bisect, os, pathlib, re, shutil, sys, tempfile, tokenize

ROOT = pathlib.Path(__file__).resolve().parent.parent
SKIP = [ROOT / p for p in (".git", "data", "docs", "target", "tools/bin", "client/.godot", "saves", "runs", "models")]
SUFFIX = {
    ".rs": "rust", ".gd": "gdscript", ".py": "python", ".gdshader": "shader", ".gdshaderinc": "shader",
    ".toml": "toml", ".godot": "godot", ".cfg": "godot", ".tscn": "godot", ".tres": "godot",
}
NAMES = {".gitignore": "ignore", ".gdignore": "ignore", ".gitattributes": "ignore"}
CUT = "\0"
OPERATORS = set("+-*/%^!&|=<>@.:#$?~'")
STRING_LISTS = ("body", "orelse", "finalbody")


class StripError(Exception):
    pass


def find_quote(text, start, quote, escapes=True):
    i = start
    while i < len(text):
        if escapes and text[i] == "\\":
            i += 2
        elif text.startswith(quote, i):
            return i + len(quote)
        else:
            i += 1
    raise StripError(f"unterminated string at position {start}")


def line_end(text, i):
    end = text.find("\n", i)
    end = len(text) if end < 0 else end
    return end - 1 if end > i and text[end - 1] == "\r" else end


def block_end(text, start, nested):
    depth, i = 1, start + 2
    while i < len(text):
        if text.startswith("*/", i):
            depth, i = depth - 1, i + 2
            if depth == 0:
                return i
        elif nested and text.startswith("/*", i):
            depth, i = depth + 1, i + 2
        else:
            i += 1
    raise StripError(f"unterminated comment at position {start}")


def word_end(text, i):
    while i < len(text) and (text[i].isalnum() or text[i] == "_"):
        i += 1
    return i


RAW_STRING = re.compile(r'(?:b|c)?r(#*)"')
RAW_WORD = re.compile(r"r#(?=\w)")
PLAIN_STRING = re.compile(r'[bc]?"')


def rust_token(text, i):
    if text.startswith("//", i):
        return "comment", line_end(text, i)
    if text.startswith("/*", i):
        return "comment", block_end(text, i, True)
    if m := RAW_STRING.match(text, i):
        return "text", find_quote(text, m.end(), '"' + m[1], False)
    if m := PLAIN_STRING.match(text, i):
        return "text", find_quote(text, m.end(), '"')
    if text.startswith("b'", i):
        return "text", find_quote(text, i + 2, "'")
    if text[i] == "'":
        if text[i + 1:i + 2] == "\\" or text[i + 2:i + 3] == "'":
            return "text", find_quote(text, i + 1, "'")
        return "text", word_end(text, i + 1)
    if m := RAW_WORD.match(text, i):
        return "text", word_end(text, m.end())
    return None


def shader_token(text, i):
    if text.startswith("//", i):
        return "comment", line_end(text, i)
    if text.startswith("/*", i):
        return "comment", block_end(text, i, False)
    if text[i] == '"':
        return "text", find_quote(text, i + 1, '"')
    return None


def gdscript_token(text, i):
    if text[i] == "#":
        return "comment", line_end(text, i)
    for quote in ('"""', "'''", '"', "'"):
        if text.startswith(quote, i):
            return "text", find_quote(text, i + len(quote), quote)
    return None


def toml_token(text, i):
    if text[i] == "#":
        return "comment", line_end(text, i)
    for quote in ('"""', "'''", '"', "'"):
        if text.startswith(quote, i):
            end = find_quote(text, i + len(quote), quote, quote[0] == '"')
            while len(quote) == 3 and text[end:end + 1] == quote[0]:
                end += 1
            return "text", end
    return None


def godot_token(text, i):
    if text[i] == ";":
        return "comment", line_end(text, i)
    if text[i] == '"':
        return "text", find_quote(text, i + 1, '"')
    return None


def ignore_token(text, i):
    line_start = i == 0 or text[i - 1] == "\n"
    return ("comment" if line_start and text[i] == "#" else "text"), max(line_end(text, i), i + 1)


LEXERS = {
    "rust": rust_token, "shader": shader_token, "gdscript": gdscript_token,
    "toml": toml_token, "godot": godot_token, "ignore": ignore_token,
}


def lex(text, lang):
    lexer, i = LEXERS[lang], 0
    if text.startswith("#!") and lang in ("rust", "gdscript") and not re.match(r"#!\s*\[", text):
        i = line_end(text, 0)
        yield "text", 0, i
    while i < len(text):
        if text[i].isspace():
            j = i + 1
            while j < len(text) and text[j].isspace():
                j += 1
            yield "space", i, j
        elif found := lexer(text, i):
            j = found[1]
            yield found[0], i, j
        elif (j := word_end(text, i)) > i:
            yield "text", i, j
        else:
            j = i + 1
            yield "punct", i, j
        i = j


def signature(text, lang):
    layout = lang != "rust"
    out, fresh, indent = [], True, ""
    for kind, start, end in lex(text, lang):
        part = text[start:end]
        if kind == "space":
            if "\n" in part:
                fresh, indent = True, part.rsplit("\n", 1)[1]
            elif start == 0:
                indent = part
        elif kind != "comment":
            if layout and fresh:
                out.append(("line", indent if lang == "gdscript" else ""))
            fresh = False
            joint = kind == "punct" and part in OPERATORS and text[end:end + 1] in OPERATORS
            joint = joint and not (lang in ("rust", "shader") and text.startswith(("//", "/*"), end))
            out.append((part, joint))
    return out


def is_text_statement(node):
    return isinstance(node, ast.Expr) and isinstance(node.value, ast.Constant) and isinstance(node.value.value, str)


def uses_module_doc(tree):
    for node in ast.walk(tree):
        if isinstance(node, ast.Attribute) and node.attr in ("__doc__", "getdoc"):
            raise StripError("the file reads docstrings (__doc__), it has to be changed by hand")
    return any(isinstance(n, ast.Name) and n.id == "__doc__" and isinstance(n.ctx, ast.Load) for n in ast.walk(tree))


def python_signature(text):
    compile(text, "<strip>", "exec", dont_inherit=True)
    tree = ast.parse(text)
    if uses_module_doc(tree) and ast.get_docstring(tree, clean=False) is not None:
        doc = tree.body[0]
        tree.body[0] = ast.Assign(targets=[ast.Name(id="__doc__", ctx=ast.Store())], value=doc.value)
    for node in ast.walk(tree):
        for field in STRING_LISTS:
            block = getattr(node, field, None)
            if isinstance(block, list) and block:
                kept = [s for s in block if not is_text_statement(s)]
                setattr(node, field, kept or ([] if isinstance(node, ast.Module) else [ast.Pass()]))
    return ast.dump(tree)


def python_edits(text):
    lines = text.split("\n")
    starts = [0]
    for line in lines:
        starts.append(starts[-1] + len(line) + 1)
    source = iter([line + "\n" for line in lines[:-1]] + ([lines[-1]] if lines[-1] else []))
    tokens = list(tokenize.generate_tokens(lambda: next(source, "")))
    edits = []
    for t in tokens:
        if t.type == tokenize.COMMENT and not (t.start == (1, 0) and t.string.startswith("#!")):
            start = starts[t.start[0] - 1] + t.start[1]
            edits.append((start, start + len(t.string.rstrip("\r")), ""))
    tree = ast.parse(text)

    def offset(row, col):
        return starts[row - 1] + len(lines[row - 1].encode()[:col].decode())

    semicolons = [starts[t.start[0] - 1] + t.start[1] for t in tokens if t.type == tokenize.OP and t.string == ";"]
    module_doc = tree.body[0] if uses_module_doc(tree) and ast.get_docstring(tree, clean=False) is not None else None
    for node in ast.walk(tree):
        for field in STRING_LISTS:
            block = getattr(node, field, None)
            if not isinstance(block, list):
                continue
            found = [s for s in block if is_text_statement(s)]
            hollow = len(found) == len(block) and not isinstance(node, ast.Module)
            for k, s in enumerate(found):
                start, end = offset(s.lineno, s.col_offset), offset(s.end_lineno, s.end_col_offset)
                if s is module_doc:
                    edits.append((start, start, "__doc__ = "))
                elif hollow and k == 0:
                    edits.append((start, end, "pass"))
                else:
                    at = bisect.bisect_left(semicolons, end)
                    if at < len(semicolons) and not text[end:semicolons[at]].strip(" \t"):
                        end = semicolons[at] + 1
                    edits.append((start, end, ""))
    return sorted(edits)


def close_gap(m):
    left, right = m.string[m.start() - 1], m.string[m.end()]
    if left in "([{" or right in ")]},;":
        return ""
    return " "


def splice(text, edits):
    if CUT in text:
        raise StripError("the file contains a NUL character")
    parts, at = [], 0
    for start, end, new in edits:
        parts += [text[at:start], new or CUT]
        at = end
    marked = "".join(parts) + text[at:]
    out, removed = [], False
    for line in re.findall(r"[^\n]*\n|[^\n]+", marked):
        if CUT in line:
            if not line.replace(CUT, "").strip():
                removed = True
                continue
            line = re.sub(r"[ \t]*\0[ \t\0]*(?=\r?\n?\Z)", "", line)
            line = re.sub(r"\A([ \t]*)\0[ \t\0]*", r"\1", line)
            line = re.sub(r"[ \t]*\0[ \t\0]*", close_gap, line)
        if removed and not line.strip():
            if not out or not out[-1].strip() or out[-1].rstrip().endswith(("{", "(", "[", ":")):
                while len(out) > 1 and not out[-1].strip() and not out[-2].strip():
                    out.pop()
                continue
        removed = removed and not line.strip()
        out.append(line)
    while removed and out and not out[-1].strip():
        out.pop()
    return "".join(out)


def strip_text(text, lang):
    if lang == "python":
        edits, sign = python_edits(text), python_signature
    else:
        edits = [(a, b, "") for kind, a, b in lex(text, lang) if kind == "comment"]
        sign = lambda s: signature(s, lang)
    if not edits:
        return text, 0
    result = splice(text, edits)
    if sign(text) != sign(result):
        raise StripError("the code without comments differs from the previous one, the file is left unchanged")
    left = python_edits(result) if lang == "python" else [k for k, _, _ in lex(result, lang) if k == "comment"]
    if left:
        raise StripError("comments are still present after removal, the file is left unchanged")
    return result, sum(text.count("\n", a, b) + 1 for a, b, _ in edits if b > a)


def language(path):
    return NAMES.get(path.name) or SUFFIX.get(path.suffix)


def skipped(path):
    full = path.absolute()
    return path.is_symlink() or "__pycache__" in full.parts or any(full == s or s in full.parents for s in SKIP)


def collect(paths):
    seen = {}
    for raw in paths:
        path = pathlib.Path(raw)
        if path.is_dir():
            for folder, dirs, files in os.walk(path):
                here = pathlib.Path(folder)
                dirs[:] = sorted(d for d in dirs if not skipped(here / d))
                for name in sorted(files):
                    if language(here / name) and not skipped(here / name):
                        seen[here / name] = None
        elif not path.exists():
            raise SystemExit(f"there is no such path: {path}")
        elif language(path) is None or skipped(path):
            print(f"skipped: {path}", file=sys.stderr)
        else:
            seen[path] = None
    return list(seen)


def replace(path, before, after):
    handle, name = tempfile.mkstemp(dir=path.parent, prefix=f".{path.name}.")
    try:
        with os.fdopen(handle, "wb") as f:
            f.write(after)
        shutil.copymode(path, name)
        if path.read_bytes() != before:
            raise StripError("the file changed while it was being processed")
        os.replace(name, path)
    except BaseException:
        os.unlink(name)
        raise


def main():
    parser = argparse.ArgumentParser(description="Removes comments from code without changing its behaviour.")
    parser.add_argument("--check", action="store_true", help="only list files with comments; exit code 1 if there are any")
    parser.add_argument("paths", nargs="+")
    args = parser.parse_args()
    files = lines = failed = 0
    for path in collect(args.paths):
        try:
            before = path.read_bytes()
            text = before.decode("utf-8")
            result, count = strip_text(text, language(path))
            if result == text:
                continue
            if not args.check:
                replace(path, before, result.encode("utf-8"))
        except (StripError, SyntaxError, UnicodeDecodeError, tokenize.TokenError, OSError) as e:
            print(f"error: {path}: {e}", file=sys.stderr)
            failed += 1
            continue
        files, lines = files + 1, lines + count
        print(f"{path}: {count}")
    print(f"{'to remove' if args.check else 'removed'}: {lines} comment lines in {files} files", file=sys.stderr)
    sys.exit(2 if failed else 1 if args.check and files else 0)


if __name__ == "__main__":
    main()
