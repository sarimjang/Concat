#!/usr/bin/env python3
"""The interface's string inventory, and the check that every locale keeps up.

    scripts/locales.py            # bring locales/en.json up to date with the
                                  # source, and drop lines no source asks for
    scripts/locales.py --check    # report what each locale lacks; exit 1 on
                                  # anything out of step, and on a language
                                  # the app and the READMEs do not both have
    scripts/locales.py --check --same
                                  # also list each line still in English
    scripts/locales.py --check --strict
                                  # ... and exit 1 on any of them

A locale is a JSON file of keys to words: `"export.tenBitColour": "10-bit
colour"`. A key is dotted lowerCamelCase - the area of the interface the
string belongs to (`common` for one used all over), then a name for it.

Every string a person reads passes through `I18n.t("key")` (or `t1`, `t2`,
`upper`) in the .slint tree, or `t("key")` / `tf("key", ...)` in the window's
Rust. Those keys' English is written in en.json by whoever adds the string.
Effects, filters, transitions and text presets are data, not interface:
their words are always the English their manifests write, and have no
lines here.

en.json is the inventory a translator starts from; see TRANSLATING.md.

The app speaks the languages the READMEs are written in, one for one:
every `locales/<code>.json` is compiled in through `BUILT_IN` in
src/crates/concat/src/i18n.rs and has a `docs/README.<code>.md` (English's
is README.md), and every README has its locale. `--check` fails on a
language one side has and the other does not.
"""
import json
import pathlib
import re
import sys

# A Windows console prints in its code page - cp1252, most often - which
# has no Bengali, no Persian and no CJK, and the first locale name printed
# was an UnicodeEncodeError. The words are written as UTF-8 wherever this
# runs; a stream that cannot be reconfigured (one replaced by a test
# harness) is left as it is.
for _stream in (sys.stdout, sys.stderr):
    try:
        _stream.reconfigure(encoding="utf-8")
    except (AttributeError, ValueError):
        pass

ROOT = pathlib.Path(__file__).resolve().parent.parent
CRATE = ROOT / "src" / "crates" / "concat"
LOCALES = CRATE / "locales"
I18N = CRATE / "src" / "i18n.rs"
DOCS = ROOT / "docs"

# A Rust or Slint string literal, with its escapes.
LITERAL = r'"((?:[^"\\]|\\.)*)"'
SLINT_CALL = re.compile(r"I18n\.(?:t[12]?|upper)\(\s*" + LITERAL)
RUST_CALL = re.compile(r"(?<![A-Za-z_])(?:i18n::)?tf?\(\s*" + LITERAL)
KEY = re.compile(r"^[a-z][A-Za-z0-9]*(\.[a-z][A-Za-z0-9]*)+$")
# One entry of i18n.rs's BUILT_IN: `("pt-BR", include_str!("../locales/pt-BR.json")),`.
BUILT_IN_ENTRY = re.compile(r'\(\s*"([^"]+)",\s*include_str!\("\.\./locales/([^"]+)\.json"\)\s*\)')


# Lines that read the same in every language and are not a translation
# someone forgot: the app's name, units, and the names of formats and
# things.
SAME_KEYS = {
    "settings.concat",
    "controls.hertz",
    "controls.kelvin",
    "export.cbr",
    "export.vbr",
    "studio.lut",
}
# A value made of nothing but places, numbers, units and acronyms is the
# same in every language too: "{0} Hz", "LUT", "4K".
UNITS = {"Hz", "kHz", "K", "dB", "px", "fps", "ms", "s", "x", "%"}
ACRONYM = re.compile(r"^[A-Z0-9][A-Z0-9.:/+-]*$")


def same_is_fine(key: str, english: str) -> bool:
    """Whether a line identical to the English is meant to be."""
    if key in SAME_KEYS:
        return True
    words = re.sub(r"\{\d+\}", " ", english).split()
    return all(word in UNITS or ACRONYM.match(word) or not re.search(r"[A-Za-z]", word)
               for word in words)


def unescape(text: str) -> str:
    return text.replace('\\"', '"').replace("\\\\", "\\")


def rust_tokens(text: str, literals: bool = False):
    """Yield structural tokens and offsets, ignoring Rust lexical contents.

    This is only for finding item boundaries, not parsing Rust expressions.
    In particular, a lifetime is not a quoted character.
    """
    token = re.compile(
        r'(?P<raw>(?:br|r)(?P<hashes>\#)*)"'
        r'|(?P<string>b?\")'
        r"|(?P<char>b?'(?:[^'\\\n]|\\(?:[nrt0\\'\"]|x[0-9a-fA-F]{2}|u\{[0-9a-fA-F_]+\}))')"
        r'|(?P<word>[A-Za-z_][A-Za-z_0-9]*)'
        r'|(?P<space>\s+)',
    )
    i = 0
    while i < len(text):
        if text.startswith('//', i):
            end = text.find('\n', i + 2)
            i = len(text) if end < 0 else end
            continue
        if text.startswith('/*', i):
            depth = 1
            i += 2
            while i < len(text) and depth:
                if text.startswith('/*', i):
                    depth += 1
                    i += 2
                elif text.startswith('*/', i):
                    depth -= 1
                    i += 2
                else:
                    i += 1
            continue
        match = token.match(text, i)
        if match:
            start = i
            i = match.end()
            if match.group('raw') is not None:
                # The repeated capture holds only one hash: use the prefix.
                hashes = match.group('raw').count('#')
                end = text.find('"' + '#' * hashes, i)
                i = len(text) if end < 0 else end + 1 + hashes
            elif match.group('string') is not None:
                while i < len(text):
                    if text[i] == '\\':
                        i += 2
                    elif text[i] == '"':
                        i += 1
                        break
                    else:
                        i += 1
            elif match.group('word') is not None:
                yield text[start:i], start, i
            if literals and (match.group('raw') is not None or match.group('string') is not None):
                yield text[start:i], start, i
            continue
        yield text[i], i, i + 1
        i += 1


def without_rust_tests(text: str) -> str:
    """Remove direct cfg(test) items, retaining everything after each item.

    Handles block-bodied items and semicolon-ended declarations; does not
    evaluate cfg expressions, expand macros, or support inner cfg attributes.
    """
    tokens = list(rust_tokens(text))
    gate = ['#', '[', 'cfg', '(', 'test', ')', ']']
    spans = []
    i = 0
    while i < len(tokens):
        if [t[0] for t in tokens[i:i + len(gate)]] != gate:
            i += 1
            continue
        start = tokens[i][1]
        i += len(gate)
        # Other outer attributes belong to the same item, not its body.
        while i + 1 < len(tokens) and tokens[i][0] == '#' and tokens[i + 1][0] == '[':
            i += 2
            depth = 1
            while i < len(tokens) and depth:
                depth += (tokens[i][0] == '[') - (tokens[i][0] == ']')
                i += 1
        stack = []
        declaration = False
        end = len(text)
        pairs = {')': '(', ']': '[', '}': '{'}
        while i < len(tokens):
            value, _, end = tokens[i]
            i += 1
            if not stack and value in {'const', 'static', 'type', 'use', 'let'}:
                declaration = True
            # `const fn` is block-bodied, unlike a const initializer.
            if not stack and value == 'fn':
                declaration = False
            if value in {'(', '[', '{'}:
                stack.append(value)
            elif value in pairs:
                if stack and stack[-1] == pairs[value]:
                    stack.pop()
                    if value == '}' and not stack and not declaration:
                        break
            elif value == ';' and not stack:
                break
        spans.append((start, end))
    # Keep newlines and separation so adjacent code cannot form a new call.
    for start, end in reversed(spans):
        text = text[:start] + re.sub(r'[^\n]', ' ', text[start:end]) + text[end:]
    return text


def live(text: str, rust: bool):
    """Code only: not the comments that describe a call, and not the tests,
    whose keys are made up."""
    if rust:
        text = without_rust_tests(text)
    return "\n".join("" if line.lstrip().startswith("//") else line for line in text.split("\n"))


def code_keys() -> set[str]:
    out: set[str] = set()
    for path in (CRATE / "ui").rglob("*.slint"):
        if "demo" in path.parts:
            continue
        out.update(unescape(m.group(1)) for m in SLINT_CALL.finditer(live(path.read_text(encoding="utf-8"), False)))
    for path in (CRATE / "src").rglob("*.rs"):
        out.update(unescape(m.group(1)) for m in RUST_CALL.finditer(live(path.read_text(encoding="utf-8"), True)))
    # A literal that is only a place to fill - `I18n.t1("{0}", ...)` - is
    # passed through and is not a string to translate.
    return {key for key in out if key.strip("{}0123456789 ")}


def read(path: pathlib.Path) -> dict:
    return json.loads(path.read_text(encoding="utf-8"))


def write(path: pathlib.Path, data: dict) -> None:
    meta = {"_": data["_"]} if "_" in data else {}
    body = {**meta, **{key: data[key] for key in sorted(k for k in data if k != "_")}}
    path.write_text(json.dumps(body, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


# Explicit exceptions to literal t()/tf() discovery, not a general Some()
# recognizer. Producer: studio.rs::dismissed_notice returns these keys.
# Consumer: studio/edit.rs::confirm_dismissed passes its result to t(key).
INDIRECT_KEYS = {
    "settings.updateWaitsForQuit",
    "settings.updateWaitsForRestart",
}


def production_function(path: pathlib.Path, name: str) -> list[str]:
    """Significant tokens in one named production function (comments excluded)."""
    try:
        text = without_rust_tests(path.read_text(encoding="utf-8"))
    except OSError:
        return []
    tokens = [value for value, _, _ in rust_tokens(text, literals=True)]
    for i in range(len(tokens) - 1):
        if tokens[i:i + 2] != ['fn', name]:
            continue
        start = i + 2
        while start < len(tokens) and tokens[start] not in {'{', ';'}:
            start += 1
        if start == len(tokens) or tokens[start] != '{':
            return []
        depth = 1
        end = start + 1
        while end < len(tokens) and depth:
            depth += (tokens[end] == '{') - (tokens[end] == '}')
            end += 1
        return tokens[start:end] if not depth else []
    return []


def indirect_keys() -> tuple[set[str], list[str]]:
    producer = production_function(CRATE / 'src/studio.rs', 'dismissed_notice')
    consumer = production_function(CRATE / 'src/studio/edit.rs', 'confirm_dismissed')

    def contains(tokens, fragment):
        return any(tokens[i:i + len(fragment)] == fragment for i in range(len(tokens)))

    route = ['self', '.', 'confirm', '.', 'take', '(', ')', '.', 'as_ref',
             '(', ')', '.', 'and_then', '(', 'dismissed_notice', ')']
    consumes = (contains(consumer, ['if', 'let', 'Some', '(', 'key', ')', '='] + route)
                and contains(consumer, ['t', '(', 'key', ')']))
    found, problems = set(), []
    for key in sorted(INDIRECT_KEYS):
        produces = contains(producer, ['Some', '(', '"' + key + '"', ')'])
        if not produces or not consumes:
            missing = []
            if not produces:
                missing.append('producer studio.rs::dismissed_notice')
            if not consumes:
                missing.append('consumer studio/edit.rs::confirm_dismissed')
            problems.append(f"stale indirect key registration: {key!r} - missing production "
                            + ' and '.join(missing))
        else:
            found.add(key)
    return found, problems


def inventory() -> tuple[dict[str, str], list[str]]:
    """en.json as the source has it, and what cannot be made so: a key used
    in code whose English nobody has written, or a literal in a call that
    is not a key."""
    current = read(LOCALES / "en.json")
    indirect, problems = indirect_keys()
    wanted: dict[str, str] = {}
    for key in sorted(code_keys() | indirect):
        if not KEY.match(key):
            problems.append(f"not a key: {key!r} - calls take a key such as \"common.export\"")
        elif key in current:
            wanted[key] = current[key]
        else:
            problems.append(f"no English: {key!r} - add it to en.json")
    return wanted, problems


def parity() -> list[str]:
    """Where the app's languages and the READMEs' part: a locale file the
    app does not compile in, a code compiled in with no file, a locale
    with no README, a README with no locale."""
    files = {path.stem for path in LOCALES.glob("*.json")}
    built_in: set[str] = set()
    for code, file in BUILT_IN_ENTRY.findall(I18N.read_text(encoding="utf-8")):
        built_in.add(code)
        if code != file:
            files.add(f"{code} (BUILT_IN reads {file}.json)")
    readmes = {path.name.removeprefix("README.").removesuffix(".md")
               for path in DOCS.glob("README.*.md")}
    if (ROOT / "README.md").exists():
        readmes.add("en")
    out = []
    out += [f"locales/{code}.json is not in BUILT_IN in src/crates/concat/src/i18n.rs"
            for code in sorted(files - built_in)]
    out += [f"BUILT_IN lists {code}, which has no locales/{code}.json"
            for code in sorted(built_in - files)]
    out += [f"locales/{code}.json has no docs/README.{code}.md"
            for code in sorted((files | built_in) - readmes)]
    out += [f"docs/README.{code}.md has no locales/{code}.json"
            for code in sorted(readmes - files)]
    return out


def check(wanted: dict[str, str], list_same: bool = False, strict: bool = False) -> int:
    """Reports each locale's missing, stale and untranslated lines. Stale
    fails; a line still in English is counted, listed with `list_same`, and
    fails only with `strict` - there is a backlog of them, and it is to be
    seen before it is to be enforced."""
    failed = 0
    untranslated = 0
    for path in sorted(LOCALES.glob("*.json")):
        if path.name == "en.json":
            continue
        data = read(path)
        strings = {k: v for k, v in data.items() if k != "_"}
        stale = sorted(set(strings) - set(wanted))
        missing = sorted(set(wanted) - set(strings))
        same = sorted(key for key, value in strings.items()
                      if key in wanted and value == wanted[key]
                      and not same_is_fine(key, wanted[key]))
        untranslated += len(same)
        name = data.get("_", {}).get("name", "")
        print(f"{path.stem:8s} {name:20s} {len(strings):4d} lines, "
              f"{len(missing):3d} missing, {len(stale):3d} stale, "
              f"{len(same):3d} still English")
        for key in stale:
            print(f"    stale:   {key}")
            failed = 1
        for key in missing:
            print(f"    missing: {key}  ({wanted[key]!r})")
        if list_same or strict:
            for key in same:
                print(f"    english: {key}  ({wanted[key]!r})")
    if untranslated:
        print(f"warning: {untranslated} lines are the English word for word; "
              "--same lists them, --strict fails on them")
        if strict:
            failed = 1
    return failed


def main() -> int:
    wanted, problems = inventory()
    for problem in problems:
        print(problem)
    if "--check" in sys.argv:
        apart = parity()
        for problem in apart:
            print(f"languages: {problem}")
        current = read(LOCALES / "en.json")
        listed = {k: v for k, v in current.items() if k != "_"}
        if listed != wanted:
            print("en.json is out of date: run scripts/locales.py")
            for key in sorted(set(wanted) - set(listed)):
                print(f"    new:     {key}")
            for key in sorted(set(listed) - set(wanted)):
                print(f"    gone:    {key}")
            for key in sorted(k for k in set(wanted) & set(listed) if wanted[k] != listed[k]):
                print(f"    changed: {key}")
            return 1
        failed = 1 if problems else check(wanted, "--same" in sys.argv, "--strict" in sys.argv)
        if apart:
            print(f"languages: the app and the READMEs part on {len(apart)}; "
                  "every locale has a README and every README a locale")
        return 1 if apart else failed
    # Inventory errors must never turn an incomplete scan into destructive
    # locale pruning. Check mode above remains read-only and diagnostic.
    if problems:
        return 1
    write(LOCALES / "en.json", {"_": {"name": "English"}, **wanted})
    print(f"{len(wanted)} strings in {LOCALES / 'en.json'}")
    # A line for a string the interface no longer has is dropped: the
    # translation has nothing left to be of.
    for path in sorted(LOCALES.glob("*.json")):
        if path.name == "en.json":
            continue
        data = read(path)
        stale = [k for k in data if k != "_" and k not in wanted]
        for key in stale:
            del data[key]
        write(path, data)
        if stale:
            print(f"{path.stem:8s} dropped {len(stale)}: {', '.join(stale)}")
    check(wanted)
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
