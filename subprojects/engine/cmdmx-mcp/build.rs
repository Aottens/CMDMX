//! AST-03: the `commands` list, generated from `specs/modules/ipc.md` (and the module specs it names) so
//! it never drifts from the contract. A backticked `name` or `name {args}` counts when the daemon parses
//! `name` (`Some("name")` in `cmdmx-daemon/src/ipc.rs`): that drops reply types and file names.
#![allow(clippy::indexing_slicing)]

use std::collections::HashSet;
use std::path::PathBuf;
use std::{env, fs};

fn is_name(s: &str) -> bool {
    !s.is_empty()
        && s.split('.')
            .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_lowercase() || b == b'_'))
}

/// AST-06 families and the commands that are not the assistant's.
fn refused(n: &str) -> bool {
    let fam = n.split('.').next().unwrap_or("");
    n == "hello"
        || ["keep", "sacn", "serial"].contains(&n)
        || n == "assistant.allow"
        || (fam == "show" && !["show.list", "show.report", "show.save_copy"].contains(&n))
        || (fam == "output" && n != "output.ports")
        || ["rdm", "remote", "lock"].contains(&fam)
}

fn main() {
    let root = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap_or_default()).join("../../..");
    let specs = root.join("specs/modules");
    let ipc_rs = root.join("subprojects/engine/cmdmx-daemon/src/ipc.rs");
    println!("cargo:rerun-if-changed={}", ipc_rs.display());
    let src = fs::read_to_string(&ipc_rs).unwrap_or_default();
    let known: HashSet<&str> = src
        .split("Some(\"")
        .skip(1)
        .filter_map(|r| r.split_once("\")").map(|(n, _)| n))
        .collect();

    let ipc_path = specs.join("ipc.md");
    let ipc = fs::read_to_string(&ipc_path).unwrap_or_default();
    println!("cargo:rerun-if-changed={}", ipc_path.display());
    let mut files = vec![ipc.clone()];
    for tok in ipc.split('`').skip(1).step_by(2) {
        if let Some(stem) = tok.strip_suffix(".md") {
            let p = specs.join(tok);
            if is_name(&stem.replace('-', "_")) && p.exists() && tok != "ipc.md" {
                println!("cargo:rerun-if-changed={}", p.display());
                files.push(fs::read_to_string(&p).unwrap_or_default());
            }
        }
    }

    let out = extract(&files, |n| known.contains(n) && !refused(n));
    let viz_path = specs.join("visualiser.md");
    println!("cargo:rerun-if-changed={}", viz_path.display());
    let viz = fs::read_to_string(&viz_path).unwrap_or_default();
    let scene = extract(&[viz], |n| {
        n.starts_with("scene.") || n.starts_with("camera.")
    });
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap_or_default());
    let _ = fs::write(
        out_dir.join("scene_commands.json"),
        serde_json::Value::Array(scene).to_string(),
    );
    let dest = out_dir.join("commands.json");
    let _ = fs::write(dest, serde_json::Value::Array(out).to_string());
}

/// The commands the backticked names in `files` make, those `accept` takes (AST-03, AST-10).
fn extract(files: &[String], accept: impl Fn(&str) -> bool) -> Vec<serde_json::Value> {
    let mut out: Vec<serde_json::Value> = Vec::new();
    for text in files {
        // One block per bullet or paragraph, so an example wrapped over two lines stays whole.
        let mut blocks: Vec<String> = Vec::new();
        for l in text.lines() {
            let t = l.trim();
            match blocks.last_mut() {
                Some(b) if !t.is_empty() && !t.starts_with("- ") && !t.starts_with('#') => {
                    b.push(' ');
                    b.push_str(t);
                }
                _ => blocks.push(t.to_string()),
            }
        }
        let mut id = String::new();
        for line in &blocks {
            // The criterion id: the last `**XXX-nn**` seen.
            if let Some(r) = line.split("**").nth(1) {
                if r.contains('-')
                    && r.bytes().next().is_some_and(|b| b.is_ascii_uppercase())
                    && !r.contains(' ')
                {
                    id = r.to_string();
                }
            }
            let plain: String = line.replace(['`', '*'], "");
            for tok in line.split('`').skip(1).step_by(2) {
                let (name, args) = match tok.split_once(' ') {
                    Some((n, a)) if a.starts_with('{') && a.ends_with('}') => (n, Some(a)),
                    Some(_) => continue,
                    None => (tok, None),
                };
                if !is_name(name) || !accept(name) {
                    continue;
                }
                // The first mention wins, unless a later one gives the arguments and it did not.
                let at = out.iter().position(|c| c["cmd"] == name);
                if at.is_some_and(|i| !out[i]["args"].is_null() || args.is_none()) {
                    continue;
                }
                // From the command on, so the line says what it does.
                let pos = plain.find(name).unwrap_or(0);
                let snippet: String = plain[pos..].trim().chars().take(140).collect();
                let does = if id.is_empty() {
                    snippet
                } else {
                    format!("{id}: {snippet}")
                };
                let entry = serde_json::json!({"cmd": name, "args": args, "does": does});
                match at {
                    Some(i) => out[i] = entry,
                    None => out.push(entry),
                }
            }
        }
    }
    out
}
