use super::*;
use serde_json::json;

fn quick() -> Limits {
    Limits { time: Duration::from_secs(1), memory: 16 << 20, calls: 20, log_lines: 5 }
}

#[test]
fn a_script_calls_tools_and_returns_its_result() {
    let code = r#"
interface Link { from: string; to: string }
const links: Link[] = [{ from: "-K1:A1", to: "L+" }, { from: "-K1:A2", to: "M" }];
let n = 0;
for (const l of links) {
  const r = kx.connect({ links: [l] }) as { drawn: number };
  n += r.drawn;
}
console.log("fertig", { n });
return { n, pages: kx.list_pages() };
"#;
    let mut seen = Vec::new();
    let r = run(code, &["connect", "list_pages"], &quick(), |name, args| {
        seen.push((name.to_string(), args.clone()));
        Ok(match name {
            "connect" => json!({ "drawn": 2 }),
            _ => json!([101, 102]),
        })
    })
    .unwrap();
    assert_eq!(r.value, json!({ "n": 4, "pages": [101, 102] }));
    assert_eq!(r.calls, 3);
    assert_eq!(r.log, vec![r#"fertig {"n":4}"#.to_string()]);
    assert_eq!(seen[1], ("connect".to_string(), json!({ "links": [{ "from": "-K1:A2", "to": "M" }] })));
    assert_eq!(seen[2], ("list_pages".to_string(), json!({})));
}

#[test]
fn a_tool_error_names_the_line_of_the_script() {
    let code = "const a = 1;\nconst b: number = 2;\nkx.connect({ links: [] });\nreturn a + b;";
    let e = run(code, &["connect"], &quick(), |_, _| Err("Kein Gerät '-K9' auf Blatt 101".into())).unwrap_err();
    assert_eq!(e.message, "Error: connect: Kein Gerät '-K9' auf Blatt 101".trim_start_matches("Error: "));
    assert_eq!(e.line, Some(3), "{e:?}");
    assert_eq!(e.to_string(), "Zeile 3: connect: Kein Gerät '-K9' auf Blatt 101");
    // gefangen geht es weiter
    let code = "let m = '';\ntry { kx.connect({}); } catch (e) { m = String(e.message); }\nreturn m;";
    let r = run(code, &["connect"], &quick(), |_, _| Err("nein".into())).unwrap();
    assert_eq!(r.value, json!("connect: nein"));
}

#[test]
fn mistakes_in_the_script_name_their_line() {
    let e = run("const a = 1;\n\nnull.x;", &[], &quick(), |_, _| Ok(Value::Null)).unwrap_err();
    assert_eq!(e.line, Some(3), "{e:?}");
    assert!(e.message.contains("null"), "{e:?}");
    let e = run("const a = 1;\nconst b: = 2;", &[], &quick(), |_, _| Ok(Value::Null)).unwrap_err();
    assert!(e.message.starts_with("Syntaxfehler"), "{e:?}");
    assert_eq!(e.line, Some(2));
    let e = run("kx.gibts_nicht({});", &["connect"], &quick(), |_, _| Ok(Value::Null)).unwrap_err();
    assert!(e.message.contains("not a function"), "{e:?}");
}

#[test]
fn limits_stop_a_script() {
    let e = run("while (true) {}", &[], &quick(), |_, _| Ok(Value::Null)).unwrap_err();
    assert!(e.message.starts_with("Zeitgrenze von 1 s"), "{e:?}");
    let e = run("const a = []; while (true) a.push('x'.repeat(10000));", &[], &quick(), |_, _| Ok(Value::Null)).unwrap_err();
    assert!(e.message.starts_with("Speichergrenze"), "{e:?}");
    let e = run("for (let i = 0; i < 100; i++) kx.t({});", &["t"], &quick(), |_, _| Ok(Value::Null)).unwrap_err();
    assert!(e.message.contains("mehr als 20 Aufrufe"), "{e:?}");
    assert_eq!(e.calls, 21);
    let r = run("for (let i = 0; i < 10; i++) console.log(i);", &[], &quick(), |_, _| Ok(Value::Null)).unwrap();
    assert_eq!(r.log.len(), 6);
    assert!(r.log[5].contains("abgeschnitten"));
}

#[test]
fn a_script_sees_no_files_no_net_and_cannot_change_kx() {
    let r = run("return [typeof require, typeof fetch, typeof std, typeof os, typeof __call];", &["t"], &quick(), |_, _| Ok(Value::Null)).unwrap();
    assert_eq!(r.value, json!(["undefined", "undefined", "undefined", "undefined", "undefined"]));
    let r = run("'use strict'; try { kx.t = 1; } catch (e) { return 'fest'; } return 'offen';", &["t"], &quick(), |_, _| Ok(Value::Null)).unwrap();
    assert_eq!(r.value, json!("fest"));
}

#[test]
fn a_script_cannot_catch_resource_exhaustion_or_cancellation() {
    let mut limit = quick();
    limit.calls = 1;
    let code = "try { kx.t(); kx.t(); } catch (_) {} return true;";
    let mut attempts = 0;
    assert!(run(code, &["t"], &limit, |_, _| {
        attempts += 1;
        Ok(Value::Null)
    })
    .is_err());
    assert_eq!(attempts, 1);
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    attempts = 0;
    assert!(run_until(code, &["t"], &quick(), stop.clone(), |_, _| {
        attempts += 1;
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
        Ok(Value::Null)
    })
    .is_err());
    assert_eq!(attempts, 1);
}

#[test]
fn undeclared_modules_are_rejected_before_dispatch() {
    let mut calls = 0;
    for suffix in ["if(false) import('./other.ts');", "void import(name);", "return import.meta.url;"] {
        let result = run(&format!("kx.t(); {suffix}"), &["t"], &quick(), |_, _| {
            calls += 1;
            Ok(Value::Null)
        });
        assert!(result.is_err(), "{suffix}");
    }
    assert_eq!(calls, 0);
    let literal = run("return \"import('sample')\";", &[], &quick(), |_, _| unreachable!()).unwrap();
    assert_eq!(literal.value, "import('sample')");
}
