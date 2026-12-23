//! AST-03, AST-10: the `commands` and `scene_commands` lists. A command is one the server's match
//! parses; its line comes from `specs/modules/`: a backticked `name` or `name {args}` in ipc.md or a
//! module spec it names. `build.rs` and the tests include this file by path.
#![allow(clippy::indexing_slicing)]

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

/// The daemon's commands.
pub fn known(root: &Path) -> Vec<String> {
    let ipc = root.join("subprojects/engine/cmdmx-daemon/src/ipc.rs");
    let mut out = arms(&ipc, "parse_unconfirmed");
    let control = arms(&ipc, "parse_control");
    out.extend(control.iter().map(|n| format!("control.{n}")));
    out
}

/// The scene server's commands.
pub fn scene_known(root: &Path) -> Vec<String> {
    let server = root.join("subprojects/visualiser/cmdmx-viz/src/server.rs");
    let mut out = arms(&server, "handle");
    out.retain(|n| n != "hello");
    out
}

/// AST-03: the lines of the daemon's commands an assistant may send.
pub fn commands(root: &Path, refused: impl Fn(&str) -> bool) -> Vec<Value> {
    let specs: PathBuf = root.join("specs/modules");
    let ipc = fs::read_to_string(specs.join("ipc.md")).unwrap_or_default();
    let mut files = vec![ipc.clone()];
    for tok in ipc.split('`').skip(1).step_by(2) {
        if let Some(stem) = tok.strip_suffix(".md") {
            if is_name(&stem.replace('-', "_")) && tok != "ipc.md" {
                files.extend(fs::read_to_string(specs.join(tok)));
            }
        }
    }
    let known = known(root);
    extract(&files, |n| {
        n != "hello" && known.iter().any(|k| k == n) && !refused(n)
    })
}

/// AST-10: the lines of the scene server's commands.
pub fn scene_commands(root: &Path) -> Vec<Value> {
    let viz = fs::read_to_string(root.join("specs/modules/visualiser.md")).unwrap_or_default();
    let known = scene_known(root);
    extract(&[viz], |n| known.iter().any(|k| k == n))
}

/// The string literals in the patterns of the match arms of `fn <function>`. An arm's pattern
/// starts at 8 spaces of indent (rustfmt, checked by CI) and ends at `=>`; a guard is left out.
fn arms(file: &Path, function: &str) -> Vec<String> {
    let src = fs::read_to_string(file).unwrap_or_default();
    let body = src
        .split_once(&format!("fn {function}("))
        .and_then(|(_, rest)| rest.split("\n}\n").next())
        .unwrap_or_default();
    let mut out = Vec::new();
    let mut pattern: Option<String> = None;
    for line in body.lines() {
        let starts = line
            .strip_prefix("        ")
            .is_some_and(|l| l.starts_with("Some(") || l.starts_with('"'));
        if pattern.is_none() && starts {
            pattern = Some(String::new());
        }
        let Some(p) = &mut pattern else { continue };
        p.push_str(line);
        p.push(' ');
        if let Some((head, _)) = p.split_once("=>") {
            let head = head.split(" if ").next().unwrap_or_default();
            out.extend(head.split('"').skip(1).step_by(2).map(str::to_string));
            pattern = None;
        }
    }
    out
}

fn is_name(s: &str) -> bool {
    !s.is_empty()
        && s.split('.')
            .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_lowercase() || b == b'_'))
}

/// The commands the backticked names in `files` make, those `accept` takes (AST-03, AST-10).
fn extract(files: &[String], accept: impl Fn(&str) -> bool) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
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
                // From the command on, so the line says what it does; its arguments are in `args`.
                let pos = plain.find(name).unwrap_or(0);
                let mut snippet = plain[pos..].trim().to_string();
                if let Some(a) = args {
                    let own = format!("{name} {}", a.replace('*', ""));
                    if let Some(rest) = snippet.strip_prefix(&own) {
                        snippet = format!("{name}{rest}");
                    }
                }
                let snippet: String = snippet.chars().take(140).collect();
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
