//! AST-05, AST-06: what an assistant client never sends. Standalone: `cmdmx-mcp` includes this file
//! by path, so no `crate::` imports.

/// AST-05: `assistant.allow` from an assistant client.
pub const OPERATOR_ONLY: &str = "Only the operator can allow the assistant";

/// AST-06: a command of a family an assistant never uses.
pub const CANNOT: &str = "The assistant cannot do that: do it in CMDMX";

/// AST-06: whether an assistant client may not send this command at all, by family so a command
/// added later is refused too. Checked before parsing.
pub fn assistant_refusal(cmd: &str) -> Option<&'static str> {
    let family = |p: &str| cmd.starts_with(p);
    if cmd == "assistant.allow" {
        Some(OPERATOR_ONLY)
    } else if (family("show.") && !matches!(cmd, "show.list" | "show.report" | "show.save_copy"))
        || (family("output.") && cmd != "output.ports")
        || family("rdm.")
        || family("remote.")
        || family("link.")
        || family("lock.")
        || family("timecode.")
        || cmd == "easy.code"
    {
        Some(CANNOT)
    } else {
        None
    }
}
