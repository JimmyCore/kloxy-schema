//! A fresh compiler context sees only the entry, declarations and bundled standard library.
const COMPILER: &str = include_str!("../../../../desktop/node_modules/typescript/lib/typescript.js");
const LIB: &str = include_str!("../../../../desktop/node_modules/typescript/lib/lib.es5.d.ts");

#[derive(Debug, serde::Deserialize)]
pub(super) struct Checked {
    pub code: Option<String>,
    pub history: serde_json::Value,
    error: Option<String>,
}
pub(super) fn strict(body: &str, sdk: &str, modules: bool) -> Result<Checked, String> {
    if body.len() > 65536 || sdk.len() > 1048576 {
        return Err("inputLimit".into());
    }
    std::thread::scope(|scope| {
        std::thread::Builder::new().stack_size(8 << 20).spawn_scoped(scope, || compile(body, sdk, modules)).map_err(|e| e.to_string())?.join().map_err(|_| "compilerError".to_owned())?
    })
}

fn compile(body: &str, sdk: &str, modules: bool) -> Result<Checked, String> {
    let rt = rquickjs::Runtime::new().map_err(|e| e.to_string())?;
    rt.set_memory_limit(256 << 20);
    rt.set_max_stack_size(4 << 20);
    let start = std::time::Instant::now();
    rt.set_interrupt_handler(Some(Box::new(move || start.elapsed().as_secs() >= 20)));
    let ctx = rquickjs::Context::full(&rt).map_err(|e| e.to_string())?;
    ctx.with(|cx| {
        use rquickjs::CatchResultExt;
        let set = |name: &str, value: &str| cx.globals().set(name, value).map_err(|e| e.to_string());
        set("body", body)?;
        set("sdk", &sdk.replace("export ", ""))?;
        set("library", LIB)?;
        cx.eval::<(), _>(COMPILER).catch(&cx).map_err(|e| e.to_string())?;
        if modules {
            let result = cx.eval::<String, _>(include_str!("modules.js")).catch(&cx).map_err(|e| e.to_string())?;
            let checked: Checked = serde_json::from_str(&result).map_err(|e| e.to_string())?;
            if let Some(e) = checked.error {
                return Err(e);
            }
            if checked.code.is_none() {
                return Err("missingOutput".into());
            }
            return Ok(checked);
        }
        let error = cx.eval::<String, _>(include_str!("check.js")).catch(&cx).map_err(|e| e.to_string())?;
        if error.is_empty() {
            Ok(Checked { code: None, history: serde_json::json!([]), error: None })
        } else {
            Err(error)
        }
    })
}

#[test]
fn offline_compiler_checks_units_before_execution() {
    let sdk = r#"declare const kx: {power(args: {unit:"W"}): number};"#;
    strict(r#"return kx.power({unit:"W"});"#, sdk, false).unwrap();
    assert!(strict(r#"return kx.power({unit:"V"});"#, sdk, false).unwrap_err().contains("TS2322"));
    assert!(strict("// @ts-nocheck\nreturn kx.invalid()", sdk, false).is_err());
}
