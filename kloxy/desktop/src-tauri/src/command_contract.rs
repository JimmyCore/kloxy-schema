//! Generate the desktop command map from the signatures registered with Tauri.
//! Clients must map named inputs before sending them. Unmapped results remain opaque.
use quote::ToTokens;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use syn::{FnArg, GenericArgument, Item, Pat, PathArguments, ReturnType, Type};

fn camel(name: &str) -> String {
    let mut upper = false;
    let mut key = String::new();
    for c in name.trim_start_matches('_').chars() {
        if c == '_' {
            upper = true;
        } else if upper {
            key.push(c.to_ascii_uppercase());
            upper = false;
        } else {
            key.push(c);
        }
    }
    key
}

fn wire(ty: &Type, named: &str) -> String {
    match ty {
        Type::Path(p) => {
            let segment = p.path.segments.last().unwrap();
            let name = segment.ident.to_string();
            let args = match &segment.arguments {
                PathArguments::AngleBracketed(args) => args
                    .args
                    .iter()
                    .filter_map(|a| match a {
                        GenericArgument::Type(t) => Some(wire(t, named)),
                        _ => None,
                    })
                    .collect::<Vec<_>>(),
                _ => vec![],
            };
            match name.as_str() {
                "String" | "str" | "PathBuf" => "string".into(),
                "bool" => "boolean".into(),
                "i8" | "i16" | "i32" | "i64" | "u8" | "u16" | "u32" | "u64" | "f32" | "f64" | "usize" | "isize" => "number".into(),
                "Option" => format!("{} | null", args[0]),
                "Vec" => format!("Array<{}>", args[0]),
                "Result" | "Box" | "Arc" => args[0].clone(),
                "HashMap" | "BTreeMap" => format!("Record<string, {}>", args[1]),
                _ => format!("{named}<T, {:?}>", ty.to_token_stream().to_string()),
            }
        }
        Type::Tuple(t) if t.elems.is_empty() => "void".into(),
        Type::Tuple(t) => format!("[{}]", t.elems.iter().map(|t| wire(t, named)).collect::<Vec<_>>().join(", ")),
        Type::Array(a) => {
            let n = a.len.to_token_stream().to_string().parse::<usize>().unwrap();
            format!("[{}]", vec![wire(&a.elem, named); n].join(", "))
        }
        Type::Reference(r) => wire(&r.elem, named),
        _ => panic!("Unsupported command type {}", ty.to_token_stream()),
    }
}

fn command(sig: &syn::Signature) -> String {
    let mut args = Vec::new();
    let mut raw = false;
    for arg in &sig.inputs {
        let FnArg::Typed(a) = arg else { panic!("command receiver") };
        let Pat::Ident(p) = a.pat.as_ref() else { panic!("named argument required") };
        if let Type::Path(t) = a.ty.as_ref() {
            let last = &t.path.segments.last().unwrap().ident;
            if last == "State" || last == "AppHandle" || last == "Window" || last == "WebviewWindow" {
                continue;
            }
            if last == "Request" {
                raw = true;
                continue;
            }
        }
        let optional = matches!(a.ty.as_ref(), Type::Path(t) if t.path.segments.last().is_some_and(|s|s.ident=="Option"));
        let suffix = if optional { "?" } else { "" };
        args.push(format!("{}{suffix}: {}", camel(&p.ident.to_string()), wire(&a.ty, "Input")));
    }
    let params = if raw {
        assert!(args.is_empty(), "raw request mixed with JSON arguments in {}", sig.ident);
        "Uint8Array | ArrayBuffer".into()
    } else if args.is_empty() {
        "undefined".into()
    } else {
        format!("{{ {} }}", args.join(", "))
    };
    let result = match &sig.output {
        ReturnType::Default => "void".into(),
        ReturnType::Type(_, ty) => wire(ty, "Named"),
    };
    format!("  {}: [args: {params}, result: {result}];", sig.ident)
}

/// Source names and module paths also pin the command signatures. Unknown field types
/// require a deliberate wire representation.
fn engineering_types(root: &Path) -> String {
    let mut out = String::new();
    let mut known = BTreeSet::new();
    let mut mapping = String::new();
    let sources = [
        ("engineering_tables", &["TableKind", "TableColumn", "TableRow", "TableOut", "CellIn", "SheetRead", "ImportRead", "SheetSpec"][..]),
        ("engineering_plants", &["PlantOption", "PlantTypeOut", "NewPlantIn", "MissingOut"][..]),
    ];
    let kinds = std::fs::read_to_string(root.join("../../crates/kxproject/src/derive.rs")).unwrap();
    let variants = syn::parse_file(&kinds)
        .unwrap()
        .items
        .into_iter()
        .find_map(|item| match item {
            Item::Enum(e) if e.ident == "MissingKind" => Some(e),
            _ => None,
        })
        .unwrap();
    assert!(variants.attrs.iter().any(|a| a.to_token_stream().to_string().contains("snake_case")));
    let values = variants
        .variants
        .iter()
        .map(|v| {
            assert!(v.fields.is_empty() && v.attrs.iter().all(|a| !a.path().is_ident("serde")));
            let name = v.ident.to_string();
            assert!(name.chars().skip(1).all(|c| c.is_ascii_lowercase()));
            format!("{:?}", name.to_ascii_lowercase())
        })
        .collect::<Vec<_>>()
        .join(" | ");
    out.push_str(&format!("export type MissingKind = {values};\n"));
    for (module, names) in sources {
        let source = std::fs::read_to_string(root.join(format!("../../crates/kxcore/src/docs/{module}.rs"))).unwrap();
        let file = syn::parse_file(&source).unwrap();
        for &name in names {
            let dto = file
                .items
                .iter()
                .find_map(|item| match item {
                    Item::Struct(s) if s.ident == name => Some(s),
                    _ => None,
                })
                .unwrap();
            assert!(dto.attrs.iter().all(|a| !a.path().is_ident("serde")));
            out.push_str(&format!("export interface {name} {{\n"));
            for field in &dto.fields {
                let key = field.ident.as_ref().unwrap();
                for attr in field.attrs.iter().filter(|a| a.path().is_ident("serde")) {
                    assert_eq!(attr.meta.to_token_stream().to_string(), "serde (default)", "unsupported serde attribute on {name}.{key}");
                }
                let mut value = wire(&field.ty, "Domain");
                for (rust, ts) in [("ObjectId", "string"), ("kxproject :: derive :: MissingKind", "MissingKind")].into_iter().chain(known.iter().map(|&k| (k, k))) {
                    value = value.replace(&format!("Domain<T, {rust:?}>"), ts);
                }
                assert!(!value.contains("Domain<"), "unknown {name}.{key}: {value}");
                out.push_str(&format!("  {key}: {value};\n"));
            }
            out.push_str("}\n");
            known.insert(name);
            mapping.push_str(&format!("  \"kxcore :: {module} :: {name}\": {name};\n"));
        }
    }
    format!("{out}interface Shared {{\n{mapping}}}\n")
}

#[test]
fn command_map_matches_the_desktop() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut rows = BTreeMap::new();
    let main = std::fs::read_to_string(root.join("src/main.rs")).unwrap();
    let handler = main.split_once("generate_handler![").unwrap().1.split_once(']').unwrap().0;
    let handlers: syn::ExprArray = syn::parse_str(&format!("[{handler}]")).unwrap();
    let mut registered = BTreeSet::new();
    for entry in handlers.elems {
        let syn::Expr::Path(path) = entry else { panic!("expected a command path") };
        let name = path.path.segments.last().unwrap().ident.to_string();
        assert!(registered.insert(name.clone()), "duplicate command {name}");
    }
    for file in std::fs::read_dir(root.join("src")).unwrap() {
        let path = file.unwrap().path();
        if path.extension().is_none_or(|x| x != "rs") {
            continue;
        }
        let code = std::fs::read_to_string(path).unwrap();
        if !code.contains("#[tauri::command") {
            continue;
        }
        for item in syn::parse_file(&code).unwrap().items {
            let Item::Fn(f) = item else { continue };
            if !f.attrs.iter().any(|a| a.path().segments.last().is_some_and(|s| s.ident == "command")) {
                continue;
            }
            let name = f.sig.ident.to_string();
            assert!(registered.remove(&name), "Unregistered command {name}");
            assert!(rows.insert(name, command(&f.sig)).is_none());
        }
    }
    assert!(registered.is_empty(), "Missing command signatures: {registered:?}");
    assert!(!rows.is_empty());
    let file = root.join("../src/commands.generated.ts");
    let lines = rows.into_values().collect::<Vec<_>>().join("\n");
    let shared = engineering_types(root);
    let output = format!(
        r#"// Generated by command_map_matches_the_desktop.
{shared}type Input<T, K extends string> = K extends keyof Shared ? Shared[K] : K extends keyof T ? T[K] : never;
type Named<T, K extends string> = K extends keyof Shared ? Shared[K] : K extends keyof T ? T[K] : unknown;
export interface Commands<T> {{
{lines}
}}
"#
    );
    if std::env::var_os("KX_WRITE_COMMANDS").is_some() {
        std::fs::write(&file, &output).unwrap();
    }
    assert!(std::fs::read_to_string(file).unwrap_or_default().replace("\r\n", "\n") == output, "Regenerate with KX_WRITE_COMMANDS=1 cargo test -p kxdesk command_map_matches_the_desktop");
}

#[test]
fn only_outer_options_allow_omitted_arguments() {
    let sig: syn::Signature = syn::parse_quote!(fn sample(app:AppHandle, draft: Draft, prev_id: Option<Id>, rows: Vec<Option<Row>>) -> Result<Option<Draft>,String>);
    assert_eq!(command(&sig), r#"  sample: [args: { draft: Input<T, "Draft">, prevId?: Input<T, "Id"> | null, rows: Array<Input<T, "Row"> | null> }, result: Named<T, "Draft"> | null];"#);
}
