//! Two grammar folders compared as parsed JSON, command by command, with the help tables beside
//! them: a recompile checked against the committed grammars whatever wrote their bytes.

use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;

/// A grammar or help file, gzip or plain JSON.
fn read(path: &Path) -> Result<Value, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let text = if bytes.starts_with(&[0x1f, 0x8b]) {
        let mut s = String::new();
        std::io::Read::read_to_string(&mut flate2::read::GzDecoder::new(&bytes[..]), &mut s)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        s
    } else {
        String::from_utf8(bytes).map_err(|e| format!("{}: {e}", path.display()))?
    };
    serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}

/// Commands keyed by name and the occurrence of that name, in the grammar's order.
fn commands(g: &Value) -> Vec<((String, usize), &Value)> {
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    g["commands"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| {
            let name = c["name"].as_str().unwrap_or_default().to_string();
            let n = seen.entry(name.clone()).or_default();
            *n += 1;
            ((name, *n - 1), c)
        })
        .collect()
}

fn label((name, n): &(String, usize)) -> String {
    if *n == 0 {
        name.clone()
    } else {
        format!("{name} #{}", n + 1)
    }
}

/// One grammar's differences from another: each command only in one, each command whose fields
/// differ (naming the fields), the commands' order, the transitions and the other top-level fields.
pub fn grammar(a: &Value, b: &Value) -> Vec<String> {
    let mut out = Vec::new();
    let keys = |v: &Value| -> Vec<String> {
        v.as_object()
            .map(|o| o.keys().cloned().collect())
            .unwrap_or_default()
    };
    let mut top: Vec<String> = keys(a);
    top.extend(keys(b));
    top.sort();
    top.dedup();
    for k in top
        .iter()
        .filter(|k| *k != "commands" && *k != "transitions")
    {
        if a.get(k) != b.get(k) {
            out.push(format!("top-level {k} differs"));
        }
    }
    let (ca, cb) = (commands(a), commands(b));
    let (ma, mb): (BTreeMap<_, _>, BTreeMap<_, _>) = (
        ca.iter().map(|(k, c)| (k, *c)).collect(),
        cb.iter().map(|(k, c)| (k, *c)).collect(),
    );
    for (k, c) in &ma {
        match mb.get(k) {
            None => out.push(format!("{}: only in the first", label(k))),
            Some(d) if c != d => {
                let mut fields: Vec<&String> = c
                    .as_object()
                    .into_iter()
                    .chain(d.as_object())
                    .flat_map(|o| o.keys())
                    .filter(|f| c.get(f.as_str()) != d.get(f.as_str()))
                    .collect();
                fields.sort();
                fields.dedup();
                let fields: Vec<&str> = fields.into_iter().map(String::as_str).collect();
                out.push(format!("{}: {} differ", label(k), fields.join(", ")));
            }
            Some(_) => {}
        }
    }
    for k in mb.keys().filter(|k| !ma.contains_key(*k)) {
        out.push(format!("{}: only in the second", label(k)));
    }
    let order = |c: &[((String, usize), &Value)], other: &BTreeMap<&(String, usize), &Value>| {
        c.iter()
            .map(|(k, _)| k)
            .filter(|k| other.contains_key(k))
            .cloned()
            .collect::<Vec<_>>()
    };
    if order(&ca, &mb) != order(&cb, &ma) {
        out.push("command order differs".into());
    }
    let (t1, t2) = (&a["transitions"], &b["transitions"]);
    if t1 != t2 {
        let sorted = |t: &Value| {
            let mut v: Vec<String> = t
                .as_array()
                .into_iter()
                .flatten()
                .map(Value::to_string)
                .collect();
            v.sort();
            v
        };
        let (s1, s2) = (sorted(t1), sorted(t2));
        if s1 == s2 {
            out.push("transitions: the same, in another order".into());
        } else {
            let only = |x: &[String], y: &[String]| x.iter().filter(|t| !y.contains(t)).count();
            out.push(format!(
                "transitions: {} only in the first, {} only in the second",
                only(&s1, &s2),
                only(&s2, &s1)
            ));
        }
    }
    out
}

/// One help table's differences from another: each command whose help is only in one or differs.
pub fn help(a: &Value, b: &Value) -> Vec<String> {
    let empty = serde_json::Map::new();
    let (ma, mb) = (
        a.as_object().unwrap_or(&empty),
        b.as_object().unwrap_or(&empty),
    );
    let mut out = Vec::new();
    for (k, v) in ma {
        match mb.get(k) {
            None => out.push(format!("help {k}: only in the first")),
            Some(w) if v != w => out.push(format!("help {k}: differs")),
            Some(_) => {}
        }
    }
    for k in mb.keys().filter(|k| !ma.contains_key(*k)) {
        out.push(format!("help {k}: only in the second"));
    }
    out
}

/// Every difference between two grammar folders and the `help` folders beside them, one line each,
/// prefixed with the file it is in.
pub fn folders(a: &Path, b: &Path) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    let help_dir = |d: &Path| d.parent().unwrap_or(Path::new(".")).join("help");
    for (d1, d2, is_help) in [
        (a.to_path_buf(), b.to_path_buf(), false),
        (help_dir(a), help_dir(b), true),
    ] {
        let names = |d: &Path| -> Result<Vec<String>, String> {
            let mut v: Vec<String> = std::fs::read_dir(d)
                .map_err(|e| format!("{}: {e}", d.display()))?
                .filter_map(|e| e.ok()?.file_name().into_string().ok())
                .filter(|n| n.ends_with(".json.gz") || n.ends_with(".json"))
                .collect();
            v.sort();
            Ok(v)
        };
        let (n1, n2) = (names(&d1)?, names(&d2)?);
        for n in n1.iter().filter(|n| !n2.contains(n)) {
            out.push(format!("{n}: only in the first"));
        }
        for n in n2.iter().filter(|n| !n1.contains(n)) {
            out.push(format!("{n}: only in the second"));
        }
        for n in n1.iter().filter(|n| n2.contains(n)) {
            let (va, vb) = (read(&d1.join(n))?, read(&d2.join(n))?);
            let lines = if is_help {
                help(&va, &vb)
            } else {
                grammar(&va, &vb)
            };
            out.extend(lines.into_iter().map(|l| format!("{n}: {l}")));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::io::Write;

    fn g(commands: Value, transitions: Value) -> Value {
        json!({"release": "17.15", "platform": "Catalyst 9300", "commands": commands, "transitions": transitions})
    }

    #[test]
    fn equal_grammars_have_no_differences() {
        let a = g(
            json!([{"name": "vtp", "args": {}}]),
            json!([["config", "x"]]),
        );
        assert!(grammar(&a, &a.clone()).is_empty());
    }

    #[test]
    fn a_changed_command_names_its_fields() {
        let a = g(
            json!([{"name": "snmp-server community", "args": {"n": "Word"}, "lines": []}]),
            json!([]),
        );
        let b = g(
            json!([{"name": "snmp-server community", "args": {"n": "Number"}, "lines": []}]),
            json!([]),
        );
        assert_eq!(grammar(&a, &b), vec!["snmp-server community: args differ"]);
    }

    #[test]
    fn commands_in_one_grammar_only_are_named() {
        let a = g(json!([{"name": "vtp"}, {"name": "vtp"}]), json!([]));
        let b = g(
            json!([{"name": "vtp"}, {"name": "service unsupported-transceiver"}]),
            json!([]),
        );
        assert_eq!(
            grammar(&a, &b),
            vec![
                "vtp #2: only in the first",
                "service unsupported-transceiver: only in the second"
            ]
        );
    }

    #[test]
    fn order_and_top_level_fields_are_differences() {
        let a = g(json!([{"name": "a"}, {"name": "b"}]), json!([[1], [2]]));
        let mut b = g(json!([{"name": "b"}, {"name": "a"}]), json!([[2], [1]]));
        b["release"] = json!("17.12");
        assert_eq!(
            grammar(&a, &b),
            vec![
                "top-level release differs",
                "command order differs",
                "transitions: the same, in another order"
            ]
        );
        let c = g(json!([{"name": "a"}, {"name": "b"}]), json!([[1], [3]]));
        assert_eq!(
            grammar(&a, &c),
            vec!["transitions: 1 only in the first, 1 only in the second"]
        );
    }

    #[test]
    fn help_tables_compare_by_command() {
        let a = json!({"vtp": {"mode": "Set the mode"}, "hostname": {}});
        let b = json!({"vtp": {"mode": "Configure the mode"}, "banner": {}});
        assert_eq!(
            help(&a, &b),
            vec![
                "help hostname: only in the first",
                "help vtp: differs",
                "help banner: only in the second"
            ]
        );
    }

    #[test]
    fn folders_compare_parsed_json_whatever_the_gzip_header() {
        let root =
            std::env::temp_dir().join(format!("vswitch-grammar-diff-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let text = g(json!([{"name": "vtp"}]), json!([])).to_string();
        let help_text = json!({"vtp": {"mode": "m"}}).to_string();
        for (side, name) in [("a", Some("c9300-17.15.json")), ("b", None)] {
            for (dir, body) in [("grammars", &text), ("help", &help_text)] {
                let d = root.join(side).join(dir);
                std::fs::create_dir_all(&d).unwrap();
                let file = d.join(if dir == "help" {
                    "c9300.json.gz"
                } else {
                    "c9300-17.15.json.gz"
                });
                let mut builder = flate2::GzBuilder::new().mtime(0);
                if let Some(n) = name {
                    // the header Python's gzip writes, with the file name
                    builder = builder.filename(n);
                }
                let mut z = builder.write(Vec::new(), flate2::Compression::best());
                z.write_all(body.as_bytes()).unwrap();
                std::fs::write(file, z.finish().unwrap()).unwrap();
            }
        }
        let (a, b) = (root.join("a/grammars"), root.join("b/grammars"));
        assert_eq!(folders(&a, &b).unwrap(), Vec::<String>::new());
        let changed = g(json!([{"name": "vtp", "args": {"x": 1}}]), json!([])).to_string();
        std::fs::write(root.join("b/grammars/c9300-17.15.json.gz"), changed).unwrap();
        std::fs::write(root.join("b/grammars/c9300-17.18.json.gz"), "{}").unwrap();
        assert_eq!(
            folders(&a, &b).unwrap(),
            vec![
                "c9300-17.18.json.gz: only in the second",
                "c9300-17.15.json.gz: vtp: args differ"
            ]
        );
        std::fs::remove_dir_all(&root).unwrap();
    }
}
