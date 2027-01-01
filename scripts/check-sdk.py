"""Check the v1 management SDK against a frozen snapshot or an earlier SDK source ZIP."""
import argparse
import json
from pathlib import Path
import re
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[1]
BASELINE = ROOT / "spec/sdk-baseline.json"
ANDROID = "android-sdk/src/main/java/org/chiribana/api/native/"


def unique(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError(f"duplicate key: {key}")
        result[key] = value
    return result


def parse(text):
    return json.loads(text, object_pairs_hook=unique)


def compact(text):
    # Only declarations in the project's fixed generator format are read here.
    text = re.sub(r"(?m)^[ \t]*//[^\n]*", "", text)
    return re.sub(r'"(?:\\.|[^"\\])*"|\s+|,(?=\s*\))',
                  lambda m: m[0] if m[0].startswith('"') else "", text)


def signatures(source, kotlin):
    if kotlin:
        # All generated management wrappers have explicit return types.
        pattern = r"(?m)^(    @JvmStatic\n    fun (\w+)\([^\n]*\): [\w.<>?]+) (?:=|\{)"
    else:
        pattern = r"(?m)^(pub fn (\w+)\([^{]*?\) -> Result<[^{]+?) \{"
    result = {}
    for declaration, name in re.findall(pattern,source):
        if name in result:
            raise ValueError(f"ambiguous SDK declaration: {name}")
        result[name] = compact(declaration)
    return result


def request_declarations(rust, kotlin):
    # Compare public request declarations without treating implementation changes as API changes.
    declarations = {}
    for name, body in re.findall(r"(?ms)^pub (?:struct|enum) (\w+)([^{]*\{.*?^\})", rust):
        declarations["rust."+name] = compact(body)
    for name, body in re.findall(r"(?ms)^impl(?:<[^>]+>)? (?:typed::)?(\w+)[^{]*\{(.*?)^\}",rust):
        for signature, method in re.findall(r"(?m)^    (pub fn (\w+)[^{]+)\{",body):
            declarations[f"rust.{name}.{method}"] = compact(signature)
    for kind, name, body in re.findall(r"(?ms)^    (data|enum) class (\w+)(.*?)(?=^    \})",kotlin):
        declarations["kotlin."+name] = compact(body if kind=="enum" else body.split("{",1)[0])
        for method, signature in re.findall(r"(?m)^        fun (\w+)(\([^\n]*\): [^={\n]+)",body):
            declarations[f"kotlin.{name}.{method}"] = compact(signature)
    for signature, method in re.findall(r"(?m)^(    @JvmStatic\n    fun (\w+)\([^\n]*\): [^={\n]+)",kotlin):
        declarations[f"kotlin.{method}"] = compact(signature)
    if not declarations:
        raise ValueError("Missing request declarations")
    return declarations


def snapshot(read, exists):
    commands = parse(read("spec/commands.json"))
    responses = parse(read("spec/responses.json"))
    rust_sdk = read("crates/native-sdk/src/lib.rs")
    if not re.search(r"(?m)^pub mod typed;",rust_sdk):
        raise ValueError("Missing typed SDK export")
    rust_typed = read("crates/native-sdk/src/typed.rs")
    kt_typed = read(ANDROID+"ChiribanaTyped.kt")
    rust_models = dict(re.findall(r"(?ms)^pub struct (\w+) \{(.*?)^\}",rust_typed))
    kt_models = dict(re.findall(r"(?ms)^    data class (\w+)\((.*?)^    \) \{",kt_typed))
    models = {}
    for model, fields in responses["models"].items():
        if model not in rust_models or model not in kt_models:
            raise ValueError(f"Missing generated SDK model: {model}")
        models[model] = {"wire":[list(item) for item in fields.items()],
                         "rust":compact(rust_models[model]),"kotlin":compact(kt_models[model])}
    methods = {
        "rust": signatures(rust_sdk,False),
        "rustTyped": signatures(rust_typed,False),
        "kotlin": signatures(read(ANDROID+"ChiribanaNative.kt"),True),
        "kotlinTyped": signatures(kt_typed,True),
    }
    rows = {}
    for row in commands:
        name = row["command"]
        if name in rows:
            raise ValueError(f"duplicate command: {name}")
        for key, entries in methods.items():
            if row[key.removesuffix("Typed")] not in entries:
                raise ValueError(f"Missing {key} management declaration: {name}")
        rows[name] = {
            "args": row["args"], "aliases": sorted(row.get("aliases",[])),
            "legacyExtra": row.get("legacyExtra",False), "timeout": row.get("timeout",65),
            "guard": row.get("sdkGuard"), "returns": responses["returns"][name],
            **{key: methods[key][row[key.removesuffix("Typed")]] for key in methods},
        }
    requests = {}
    request_file = "crates/native-sdk/src/requests.rs"
    if exists(request_file) or exists(ANDROID+"ChiribanaRequests.kt"):
        if not re.search(r"(?m)^pub mod requests;",rust_sdk):
            raise ValueError("Missing request SDK export")
        requests = request_declarations(read(request_file), read(ANDROID+"ChiribanaRequests.kt"))
    return {"format":1,"commands":rows,
            "models":models,
            "errors":list(responses["errors"]),"requests":requests}


def current():
    return snapshot(lambda path:(ROOT/path).read_text(encoding="utf-8"),lambda path:(ROOT/path).is_file())


def load_baseline(path):
    if path.suffix.lower() == ".zip":
        with ZipFile(path) as archive:
            def read(name):
                if archive.namelist().count(name) != 1 or archive.getinfo(name).file_size > 4*1024*1024:
                    raise ValueError(f"missing, duplicate or oversized member: {name}")
                return archive.read(name).decode().replace("\r\n","\n")
            return snapshot(read,lambda name:name in archive.namelist())
    return parse(path.read_text(encoding="utf-8"))


def compare(before, after):
    changes = []

    def record(level, group, name, reason):
        changes.append(dict(level=level,group=group,name=name,reason=reason))

    if before.get("format") != 1 or after.get("format") != 1:
        raise ValueError("unsupported SDK snapshot")
    for group in ("commands","models","requests","errors"):
        old, new = before[group], after[group]
        if not old and group != "requests":
            raise ValueError(f"empty baseline: {group}")
        for key in sorted(set(old)-set(new)):
            record("breaking",group,key,"removed")
        for key in sorted(set(new)-set(old)):
            record("added",group,key,"new")
        if group == "errors":
            if [x for x in new if x in old] != [x for x in old if x in new]:
                record("review",group,"ErrorCode","order")
            continue
        for key in sorted(set(old)&set(new)):
            a,b = old[key],new[key]
            if group == "commands":
                for field in sorted(set(a)|set(b)):
                    if field == "aliases":
                        for alias in sorted(set(a[field])-set(b[field])):
                            record("breaking",group,key,"removed alias "+alias)
                        for alias in sorted(set(b[field])-set(a[field])):
                            record("added",group,key,"new alias "+alias)
                    elif json.dumps(a.get(field),sort_keys=True) != json.dumps(b.get(field),sort_keys=True):
                        level = "review" if field=="timeout" else "breaking"
                        record(level,group,key,field)
            elif a != b:
                # Model field additions also change Kotlin constructors and Rust struct literals.
                record("breaking",group,key,"declaration")
    return {"format":1,"counts":{k:len(after[k]) for k in ("commands","models","errors","requests")},
            **{level:sum(c["level"]==level for c in changes) for level in ("breaking","review","added")},
            "changes":changes}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--baseline",type=Path,default=BASELINE)
    parser.add_argument("--output",type=Path,help="Write the comparison as JSON")
    parser.add_argument("--snapshot",type=Path,help="Create a new baseline file without overwriting existing files")
    args = parser.parse_args()
    state = current()
    if args.output and args.output.resolve() == args.baseline.resolve():
        parser.error("Output must not replace the input baseline")
    if args.snapshot:
        with args.snapshot.open("x", encoding="utf-8", newline="\n") as out:
            def for_line(obj):
                return json.dumps(obj,ensure_ascii=False,separators=(",",":"))
            out.write('{\n  "format":1,\n')
            for group in ("commands","models","requests"):
                entries = [f'    {json.dumps(key)}:{for_line(val)}' for key,val in state[group].items()]
                out.write('  "'+group+'":{\n'+",\n".join(entries)+'\n  },\n')
            out.write('  "errors":'+for_line(state["errors"])+'\n}\n')
        return
    report = compare(load_baseline(args.baseline),state)
    if args.output:
        args.output.write_text(json.dumps(report,indent=2)+"\n",encoding="utf-8")
    print("Management SDK", {k:v for k,v in report.items() if k!="changes"})
    for change in report["changes"]:
        if change["level"] != "added":
            print(change)
    if report["breaking"]:
        raise SystemExit(3)


if __name__ == "__main__":
    main()
