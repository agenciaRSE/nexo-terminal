//! Puente for Nexo: the MCP server and the session hooks of the shared mailbox.
//! It speaks the same protocol and uses the same database as the Python edition
//! in https://github.com/agenciaRSE/agent-bridge, which remains the reference.
mod hook;
mod idle;
mod mail;
mod mcp;
mod text;
mod win;

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args[..] {
        ["mcp", "--client", client] => {
            mcp::serve(client);
            ExitCode::SUCCESS
        }
        ["hook", "--client", client] => {
            hook::run(client);
            ExitCode::SUCCESS
        }
        // Claude Code reads status 2 as a reason to wake up the conversation.
        ["hook", "--client", "claude", "--idle"] => {
            ExitCode::from(if hook::idle() { 2 } else { 0 })
        }
        ["--version"] => {
            println!("Puente {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("Uso: puente mcp|hook --client <cliente>");
            ExitCode::from(1)
        }
    }
}
