"""Generate the v1 management CLI, SDK wrappers and references from spec/commands.json."""
import argparse
import json
from pathlib import Path
import re
import subprocess
import runpy

responses = runpy.run_path(str(Path(__file__).with_name("response_bindings.py")))

root = Path(__file__).resolve().parents[1]
check = False


def unique_fields(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError(f"Duplicate JSON field: {key}")
        result[key] = value
    return result


def load(name):
    return json.loads((root / name).read_text(encoding="utf-8"), object_pairs_hook=unique_fields)


def emit(name, text, indent=None):
    path = root / name
    previous = path.read_text(encoding="utf-8") if path.exists() else ""
    if indent is not None:
        begin = indent + "// BEGIN GENERATED COMMANDS\n"
        end = indent + "// END GENERATED COMMANDS"
        prefix, middle = previous.split(begin)
        _, suffix = middle.split(end)
        text = prefix + begin + text.strip("\n") + "\n" + end + suffix
    if text != previous:
        if check:
            raise SystemExit("Generated file is stale: " + name)
        path.write_text(text, encoding="utf-8", newline="\n")

def rustfmt(source):
    return subprocess.check_output(["rustfmt", "--edition", "2021", "--emit", "stdout"],
                                   input=source, cwd=root, text=True, encoding="utf-8")

# CLI wire type -> public Rust and Kotlin parameter types.
TYPES = {
    "text": ("&str", "String"), "raw": ("&str", "String"),
    "document": ("&Value", "JSONObject"), "object": ("&Value", "JSONObject"),
    "value": ("&Value", "Any?"), "rest": ("&[String]", "String"),
    "u32": ("u32", "Long"), "u64": ("u64", "Long"), "size": ("usize", "Int"),
}


def optional(arg):
    return arg.get("optional", False) or "default" in arg or arg["type"] == "rest"


def validate(commands):
    required = {"command", "args", "handler", "rust", "kotlin", "description", "registry"}
    seen = {key: set() for key in ("command", "rust", "kotlin")}
    for row in commands:
        if not required <= row.keys() or row.keys() - required - {"timeout", "governance", "legacyExtra", "aliases", "sdkGuard", "legacyArityError"}:
            raise ValueError(f"Incorrect fields in {row}")
        key = row["command"]
        if not isinstance(row["args"], list) or not isinstance(row["description"], str) or not row["description"].strip():
            raise ValueError(f"{key}: expected argument list and description")
        for field in seen:
            pattern = r"[a-z]+\.[a-z][a-zA-Z0-9]*" if field == "command" else r"[a-z][a-zA-Z0-9_]*"
            if not re.fullmatch(pattern, row[field]) or row[field] in seen[field]:
                raise ValueError(f"{key}: invalid or duplicate {field}")
            seen[field].add(row[field])
        aliases = row.get("aliases", [])
        if not isinstance(aliases, list):
            raise ValueError(f"{key}: expected alias list")
        for alias in aliases:
            if not isinstance(alias, str) or not re.fullmatch(r"[a-z]+\.[a-z][a-zA-Z0-9]*", alias) or alias in seen["command"]:
                raise ValueError(f"{key}: invalid or duplicate alias")
            seen["command"].add(alias)
        if "legacyExtra" in row and row["legacyExtra"] is not True:
            raise ValueError(f"{key}: invalid legacyExtra flag")
        if "legacyArityError" in row and (not isinstance(row["legacyArityError"], str)
                or not re.fullmatch(r"[a-zA-Z0-9][a-zA-Z0-9 ]{0,95}", row["legacyArityError"])):
            raise ValueError(f"{key}: invalid legacy arity message")
        if "sdkGuard" in row and (row["sdkGuard"] != "snapshot" or row["args"] != [
                {"name":"module","type":"text"}, {"name":"snapshot","type":"object"},
                {"name":"changes","type":"object"}]):
            raise ValueError(f"{key}: incompatible SDK guard or parameters")
        if not re.fullmatch(r"(?:management|chiribana_[a-z]+)(?:::[a-z][a-z0-9_]*)+", row["handler"]):
            raise ValueError(f"{key}: invalid handler")
        if type(row["registry"]) is not bool or type(row.get("governance", False)) is not bool:
            raise ValueError(f"{key}: expected boolean flags")
        timeout = row.get("timeout", 65)
        if type(timeout) is not int or not 1 <= timeout <= 3600:
            raise ValueError(f"{key}: invalid Kotlin timeout")
        names, kotlin = set(), set()
        trailing = False
        for index, a in enumerate(row["args"]):
            if a.keys() - {"type","name","optional","default","kotlin","nonempty"}:
                raise ValueError(f"{key}: unknown parameter option")
            name, t = a["name"], a["type"]
            kt = a.get("kotlin", name)
            if (t not in TYPES or name in names or kt in kotlin or
                    not all(re.fullmatch(r"[a-z][a-zA-Z0-9_]*", x) for x in (name, kt))):
                raise ValueError(f"{key}: invalid argument {a}")
            names.add(name)
            kotlin.add(kt)
            if trailing and not optional(a):
                raise ValueError(f"{key}: required argument after optional argument")
            if "nonempty" in a and (t != "document" or a["nonempty"] is not True):
                raise ValueError(f"{key}: nonempty is for document arguments")
            if t == "rest" and (row.get("legacyExtra") or index != len(row["args"]) - 1 or trailing):
                raise ValueError(f"{key}: variadic arguments must be last, after required arguments")
            if "optional" in a and (a["optional"] is not True or "default" in a
                    or t not in ("raw","u64","u32","size") or index != len(row["args"]) - 1):
                raise ValueError(f"{key}: nullable parameter must be last")
            if "default" in a:
                v = a["default"]
                if not ((t == "raw" and isinstance(v,str) and re.fullmatch(r"[a-zA-Z0-9_-]+|\*",v))
                        or (t == "object" and v == {})
                        or (t in ("size","u64","u32") and type(v) is int and 0 <= v < 2**31)):
                    raise ValueError(f"{key}: unsupported default {v}")
            trailing = optional(a)


def cli_argument(a, i):
    t = a["type"]
    if t == "rest":
        return f"&args[{i}..]"
    if t == "text" or a.get("nonempty"):
        return f"super::argument(args,{i})?"
    if t in ("size","u64","u32"):
        if not optional(a):
            return f"super::number(&args[{i}])?"
        parsed = f"args.get({i}).map(|s| super::number(s)).transpose()?"
        return parsed if "default" not in a else parsed + f'.unwrap_or({a["default"]})'
    if t == "raw" and optional(a):
        if "default" in a:
            return f'args.get({i}).map_or("{a["default"]}",String::as_str)'
        return f"args.get({i}).map(String::as_str)"
    if t in ("object","value"):
        if "default" in a:
            return f'super::parse_json(args.get({i}).map_or("{{}}",String::as_str))?'
        return f"super::parse_json(&args[{i}])?"
    return f"&args[{i}]"


def cli_entry(row):
    args = row["args"]
    minimum = sum(not optional(a) for a in args)
    maximum = "None" if row.get("legacyExtra") or (args and args[-1]["type"] == "rest") else f"Some({len(args)})"
    params = ["&super::load_registry()?"] if row["registry"] else []
    params.extend(cli_argument(a,i) for i,a in enumerate(args,1))
    binding = "args" if args else "_"
    names = "|".join(json.dumps(name) for name in [row["command"], *row.get("aliases", [])])
    message = f'Some("{row["legacyArityError"]}")' if "legacyArityError" in row else "None"
    return (f'{names}=> Command{{min:{minimum},max:{maximum},arity_error:{message},'
            f'handler:|{binding}|{row["handler"]}({",".join(params)})}},\n')


def parameters(row):
    rust, kotlin = [], []
    for arg in row["args"]:
        name, wire = arg["name"], arg["type"]
        kt_name = arg.get("kotlin", name)
        rs, kt = TYPES[wire]
        if arg.get("optional"):
            rs = f"Option<{rs}>"
            kt += "? = null"
        elif "default" in arg:
            kt += " = " + ("JSONObject()" if wire == "object" else json.dumps(arg["default"]))
        rust.append(f"{name}:{rs}")
        kotlin.append(("vararg " if wire == "rest" else "") + f"{kt_name}: {kt}")
    return ",".join(rust), ", ".join(kotlin)


def rust_method(row):
    params, _ = parameters(row)
    cmd = f'api_command().arg("{row["command"]}")'
    for a in row["args"]:
        name, t = a["name"], a["type"]
        if a.get("optional"):
            cmd += f".args({name})" if t == "raw" else f".args({name}.map(|v|v.to_string()))"
        elif t == "rest":
            cmd += f".args({name})"
        elif t in ("text","raw"):
            cmd += f".arg({name})"
        else:
            cmd += f".arg({name}.to_string())"
    guard = "validate_snapshot(module,snapshot,changes)?;" if row.get("sdkGuard") else ""
    return f'pub fn {row["rust"]}({params})->Result<Value,ProviderError>{{{guard}execute({cmd})}}\n\n'


def kotlin_method(row):
    _, params = parameters(row)
    cmd = [f'"{row["command"]}"']
    nullable = False
    for a in row["args"]:
        name, t = a.get("kotlin",a["name"]), a["type"]
        if a.get("optional"):
            nullable = True
            cmd.append(name if t == "raw" else name + "?.toString()")
        elif t == "rest":
            cmd.append("*" + name)
            continue
        else:
            if t == "value":
                cmd.append(f"encodeJsonValue({name})")
            else:
                cmd.append(name if t in ("text","raw") else name + ".toString()")
    call = ", ".join(cmd)
    if nullable:
        call = f"*listOfNotNull({call}).toTypedArray()"
    if "timeout" in row:
        call += f', timeoutSeconds = {row["timeout"]}'
    signature = f'    @JvmStatic\n    fun {row["kotlin"]}({params}): JSONObject'
    if row.get("sdkGuard"):
        return signature + f' {{\n        validateSnapshot(module, snapshot)\n        return call({call})\n    }}\n\n'
    return signature + f' =\n        call({call})\n\n'


def reference(commands, governance=False):
    heading = "治理命令速查" if governance else "公共管理命令速查"
    doc = f"# {heading}\n\n由 scripts/generate-governance.py 根据 spec/commands.json 生成。以下命令要求 root。"
    if governance:
        doc += "治理命令只检查声明，不执行提供方。"
    else:
        doc += ("此表仅覆盖已迁入注册表的命令。部分命令会修改状态或调用提供方。"
                "方括号表示可选参数，省略号表示可重复的字符串。默认值对应 CLI 与 Kotlin，Rust 需显式传入默认值。"
                "参数类型与兼容策略见[命令注册](COMMANDS.md)。")
    doc += "\n\n| CLI | Rust | Kotlin | 用途 |\n| --- | --- | --- | --- |\n"
    for row in commands:
        fields = [row["command"]]
        for a in row["args"]:
            field = a["name"]
            if not governance:
                field += ":" + a["type"]
                if "default" in a:
                    field += "=" + json.dumps(a["default"])
                if a["type"] == "rest":
                    field += "..."
                if optional(a):
                    field = "[" + field + "]"
            fields.append(field)
        description = row["description"]
        if row.get("aliases"):
            description += "（别名 " + "、".join(row["aliases"]) + "）"
        if row.get("legacyExtra"):
            description += "（兼容旧调用，忽略末尾多余参数）"
        doc += " | ".join(["| " + " ".join(fields),row["rust"],row["kotlin"],description+" |\n"])
    return doc


def fallback_commands():
    source = (root / "crates/cli/src/main.rs").read_text(encoding="utf-8")
    fallback = source.split("fn run(args:", 1)[1].split("fn main()", 1)[0].split("match method {", 1)[1]
    # Match the outer arms only, including Rust's multi-line alternative patterns.
    arms = re.findall(r'(?m)^        ("[^"\n]+"(?:\s*\|\s*"[^"\n]+")*)\s*=>', fallback)
    return [name for arm in arms for name in re.findall(r'"([^"]+)"', arm)]


def check_collisions(commands):
    # The generated dispatch runs first. It must not swallow a legacy command.
    collisions = set(fallback_commands()).intersection(
        name for row in commands for name in [row["command"], *row.get("aliases", [])])
    if collisions:
        raise ValueError(f"Command also present in legacy dispatch: {sorted(collisions)}")
    # Account for hand-written SDK entry points before updating any generated file.
    android = "android-sdk/src/main/java/org/chiribana/api/native/"
    for language, paths, pattern in (
        ("rust", ("crates/native-sdk/src/lib.rs", "crates/native-sdk/src/typed.rs"),
         r"(?m)^(?:pub(?:\(crate\))? )?fn (\w+)"),
        ("kotlin", (android + "ChiribanaNative.kt", android + "ChiribanaTyped.kt"),
         r"(?m)^    (?:(?:public|private|internal) )?fun (\w+)"),
    ):
        for path in paths:
            source = (root / path).read_text(encoding="utf-8")
            before, generated = source.split("// BEGIN GENERATED COMMANDS")
            _, after = generated.split("// END GENERATED COMMANDS")
            manual = set(re.findall(pattern, before + after))
            conflicts = manual.intersection(row[language] for row in commands)
            if conflicts:
                raise ValueError(f"Hand-written SDK symbol in {path}: {sorted(conflicts)}")


SCOPES = {
    "access": "权限条件不同的基础查询",
    "internal": "内部任务进程与进度上报",
    "service": "实时服务探测与生命周期操作",
    "component": "沿用原有参数或返回约定的组件接口",
    "events": "事件生产、轮询与分发",
    "routing": "动态路由、查询与调用",
    "extension": "扩展点与外置运行时诊断",
}


def scope_reference(scopes):
    if set(scopes) != set(SCOPES) or any(not isinstance(names, list) for names in scopes.values()):
        raise ValueError("Invalid CLI scope groups")
    names = [name for group in scopes.values() for name in group]
    if len(set(names)) != len(names) or sorted(names) != sorted(fallback_commands()):
        raise ValueError("CLI scopes must cover every remaining dispatch arm exactly once")
    lines = ["", "## 保留原分派的命令", "",
             "下列名称仅用于核对分派范围。它们不加入 commands.list，不由此表生成 SDK。", "",
             "| 分组 | 数量 | 命令 |", "| --- | ---: | --- |"]
    for key, title in SCOPES.items():
        lines.append(f"| {title} | {len(scopes[key])} | {'、'.join(scopes[key])} |")
    return "\n".join(lines) + "\n"


def generate():
    commands = load("spec/commands.json")
    validate(commands)
    check_collisions(commands)
    scopes = scope_reference(load("spec/cli-scopes.json"))
    governance = [row for row in commands if row.get("governance")]
    legacy = [{"command":r["command"], "args":[a["name"] for a in r["args"]],
               "description":r["description"]} for r in governance]
    cli = """// Generated by scripts/generate-governance.py from spec/commands.json.
use super::management::{self,Command};
pub fn find(key:&str)->Option<Command>{
    Some(match key{
"""
    cli += "".join(cli_entry(row) for row in commands)
    cli += "_=>return None,})}\n"
    rust = "".join(rust_method(row) for row in commands)
    kotlin = "".join(kotlin_method(row) for row in commands)
    response_spec = load("spec/responses.json")
    typed_rs, typed_kt, reference_doc = responses["bindings"](response_spec,commands,parameters)
    # Use only the bundled definitions. Never interpolate JSON received from the CLI into script.
    def web_map(key):
        rows = [json.dumps([name,value],ensure_ascii=False) for name,value in response_spec[key].items()]
        data = ",\n        ".join(rows).replace("<",r"\u003c")
        return f"      const {key}ByName = new Map([\n        {data}\n      ]);\n"
    emit("webroot/index.html","".join(web_map(key) for key in ("returns","models","errors")),"      ")
    emit("crates/native-sdk/src/typed.rs",rustfmt(typed_rs),"")
    emit("android-sdk/src/main/java/org/chiribana/api/native/ChiribanaTyped.kt",typed_kt,"    ")
    emit("docs/RESPONSES-REFERENCE.md",reference_doc)
    emit("crates/cli/src/command_table.rs",rustfmt(cli))
    emit("crates/native-sdk/src/lib.rs",rustfmt(rust),"")
    emit("android-sdk/src/main/java/org/chiribana/api/native/ChiribanaNative.kt",kotlin,"    ")
    emit("docs/GOVERNANCE-REFERENCE.md",reference(governance,True))
    emit("docs/COMMANDS-REFERENCE.md",reference(commands) + scopes)
    emit("spec/governance.json","[\n"+",\n".join("  "+json.dumps(row,ensure_ascii=False,separators=(",",":")) for row in legacy)+"\n]\n")
    schema = load("spec/manifest.schema.json")
    schema["$defs"]["provider"]["properties"]["contracts"]["additionalProperties"]["oneOf"][0]["enum"] = sorted(load("spec/contracts.json"))
    emit("spec/manifest.schema.json",json.dumps(schema,indent=2,ensure_ascii=False)+"\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    check = parser.parse_args().check
    generate()
