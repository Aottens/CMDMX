//! AST-03, AST-10: writes the `commands` and `scene_commands` lists, built from the match arms that
//! parse them, the specs and the daemon's own guard (`list.rs`), so they never drift.

use std::path::PathBuf;
use std::{env, fs};

#[path = "../cmdmx-daemon/src/assistant.rs"]
mod assistant;
#[path = "list.rs"]
mod list;

fn main() {
    let root = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap_or_default()).join("../../..");
    for path in [
        "specs/modules",
        "subprojects/engine/cmdmx-daemon/src/ipc.rs",
        "subprojects/engine/cmdmx-daemon/src/assistant.rs",
        "subprojects/visualiser/cmdmx-viz/src/server.rs",
        "subprojects/engine/cmdmx-mcp/list.rs",
        "subprojects/engine/cmdmx-mcp/build.rs",
    ] {
        println!("cargo:rerun-if-changed={}", root.join(path).display());
    }
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap_or_default());
    let commands = list::commands(&root, |c| assistant::assistant_refusal(c).is_some());
    let _ = fs::write(
        out_dir.join("commands.json"),
        serde_json::Value::Array(commands).to_string(),
    );
    let _ = fs::write(
        out_dir.join("scene_commands.json"),
        serde_json::Value::Array(list::scene_commands(&root)).to_string(),
    );
}
