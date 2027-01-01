"""Generate typed, opt-in views without changing the existing CLI or JSON SDK."""
import re

# Rust type, Kotlin type, strict Kotlin reader
TYPES = {
    "string": ("String", "String", "text"),
    "bool": ("bool", "Boolean", "flag"),
    "uint": ("u64", "Long", "unsigned"),
    "int": ("i64", "Long", "integer"),
    "number": ("f64", "Double", "number"),
    "object": ("Object", "JSONObject", "obj"),
    "json": ("Value", "Any", "jsonValue"),
}


def camel(name):
    head, *tail = re.split("[._]", name)
    return head + "".join(part[0].upper() + part[1:] for part in tail)


def snake(name):
    field = re.sub("([A-Z])", r"_\1", camel(name)).lower()
    return "r#type" if field == "type" else field


def kotlin_field(name):
    # A JVM property named class would collide with Object.getClass().
    field = camel(name)
    return "className" if field == "class" else field


def validate(spec, commands):
    if set(spec) != {"models", "returns", "errors"}:
        raise ValueError("Invalid response specification")
    models, results = spec["models"], spec["returns"]
    if set(results) != {row["command"] for row in commands}:
        raise ValueError("Missing or unknown command response")
    if not spec["errors"]:
        raise ValueError("Empty error list")
    for code, description in spec["errors"].items():
        if not re.fullmatch("[a-z]+(?:_[a-z]+)*", code) or not isinstance(description,str) or not description:
            raise ValueError(f"Invalid error code or description: {code}")
    visited = set()

    def visit(name, path):
        if name in path or name not in models or not re.fullmatch("[A-Z][A-Za-z0-9]*", name):
            raise ValueError(f"Invalid, unknown or recursive model: {name}")
        if name in visited:
            return
        fields = models[name]
        if not isinstance(fields,dict) or not fields or any(
                len(set(map(rename, fields))) != len(fields) for rename in (snake, kotlin_field)):
            raise ValueError(f"Invalid fields in {name}")
        for key, wire in fields.items():
            if not re.fullmatch(r"[a-z][a-zA-Z0-9]*(?:[._][a-z][a-zA-Z0-9]*)*",key):
                raise ValueError(f"Invalid field: {key}")
            if not isinstance(wire,str) or not re.fullmatch(r"(?:[a-zA-Z0-9]+(?:\[\])*|section<[A-Z][A-Za-z0-9]*>)\??",wire):
                raise ValueError(f"Invalid response type: {wire}")
            base = wire.rstrip("?[]").removeprefix("section<").removesuffix(">")
            if base not in TYPES:
                visit(base, path | {name})
        visited.add(name)

    for target in results.values():
        visit(target, set())
    if set(models) != visited:
        raise ValueError("Unused response model")


def typename(wire, lang):
    if wire.endswith("?"):
        inner = typename(wire[:-1],lang)
        return inner + "?" if lang else f"Option<{inner}>"
    if wire.endswith("[]"):
        return ("List" if lang else "Vec") + "<" + typename(wire[:-2],lang) + ">"
    if wire.startswith("section<"):
        return "S" + wire[1:]
    return TYPES[wire][lang] if wire in TYPES else wire


def reader(wire, value, depth=0):
    arg = f"v{depth}"
    if wire.endswith("?"):
        return f"optional({value}) {{ {arg} -> {reader(wire[:-1],arg,depth+1)} }}"
    if wire.endswith("[]"):
        return f"items({value}) {{ {arg} -> {reader(wire[:-2],arg,depth+1)} }}"
    if wire.startswith("section<"):
        return f"section({value}, {wire[8:-1]}::fromJson)"
    if wire in TYPES:
        return f"{TYPES[wire][2]}({value})"
    return f"{wire}.fromJson(obj({value}))"


def rust_model(name, fields):
    params = "".join(f"pub {snake(k)}:{typename(t,0)},\n" for k,t in fields.items())
    members = "".join(f'{snake(k)}:Decode::field(&mut row,"{k}")?,\n' for k in fields)
    return f"""
#[derive(Debug,Clone)]
pub struct {name} {{
{params}}}

impl Decode for {name} {{
    fn decode(value:Value)->Option<Self>{{
        let mut row=Object::decode(value)?;
        Some(Self{{{members}}})
    }}
}}

impl TryFrom<Value> for {name} {{
    type Error=ProviderError;
    fn try_from(value:Value)->Result<Self,Self::Error>{{
        Self::decode(value).ok_or_else(||ProviderError::new("invalid_api_response","Expected {name}"))
    }}
}}
"""


def kotlin_model(name, fields):
    params = "".join(f"        val {kotlin_field(k)}: {typename(t,1)},\n" for k,t in fields.items())
    members = ""
    for k,t in fields.items():
        expression = reader(t, f'row.opt("{k}")')
        members += f"                {kotlin_field(k)} = {expression},\n"
    return f"""
    data class {name}(
{params}    ) {{
        companion object {{
            @JvmStatic
            fun fromJson(row: JSONObject): {name} = {name}(
{members}            )
        }}
    }}
"""


def bindings(spec, commands, param_types):
    validate(spec,commands)
    codes = spec["errors"]
    variants = {code: "".join(part.title() for part in code.split("_")) for code in codes}
    rs = "#[derive(Debug,Clone,Copy,PartialEq,Eq)]\n#[non_exhaustive]\npub enum ErrorCode {"
    rs += ",".join(variants.values()) + "}\n\npub fn error_code(code:&str)->Option<ErrorCode>{Some(match code{"
    rs += "".join(f'"{c}"=>ErrorCode::{v},' for c,v in variants.items()) + "_=>return None,})}\n"
    kt = "    enum class ErrorCode(val code: String) {\n"
    kt += "".join(f'        {code.upper()}("{code}"),\n' for code in codes)
    kt += """    }

    @JvmStatic
    fun errorCode(code: String): ErrorCode? = ErrorCode.values().firstOrNull { it.code == code }
"""
    doc = """# 管理命令返回类型与常见错误

由 spec/responses.json 和 spec/commands.json 自动生成。[使用说明](RESPONSES.md)

| CLI | Rust typed | Kotlin ChiribanaTyped | 返回类型 |
| --- | --- | --- | --- |
"""
    for name, fields in spec["models"].items():
        rs += rust_model(name, fields)
        kt += kotlin_model(name, fields)
    for row in commands:
        cmd, rust, kotlin = row["command"], row["rust"], row["kotlin"]
        model = spec["returns"][cmd]
        rust_params, kt_params = param_types(row)
        names = ",".join(a["name"] for a in row["args"])
        args = ", ".join(("*" if a["type"]=="rest" else "") + a.get("kotlin",a["name"]) for a in row["args"])
        rs += f"\npub fn {rust}({rust_params})->Result<{model},ProviderError>{{super::{rust}({names})?.try_into()}}\n"
        kt += f"\n    @JvmStatic\n    fun {kotlin}({kt_params}): {model} =\n        {model}.fromJson(ChiribanaNative.{kotlin}({args}))\n"
        doc += f"| {cmd} | {rust} | {kotlin} | [{model}](#{model.lower()}) |\n"
    doc += "\n## 常见错误\n\n| code | 含义 |\n| --- | --- |\n"
    for code,description in codes.items():
        doc += f"| {code} | {description} |\n"
    doc += "\n## 字段\n\n字段名沿用原始 JSON。问号表示可缺失或为 null，方括号表示数组。section 表示单项成功或失败。\n"
    for name,fields in spec["models"].items():
        doc += f"\n### {name}\n\n~~~text\n"
        doc += "".join(f"{key}  {value}\n" for key,value in fields.items()) + "~~~\n"
    return rs,kt,doc
