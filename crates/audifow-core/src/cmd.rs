use anyhow::{bail, Context, Result};
use std::process::{Command, Output};

#[derive(Debug, Clone, Copy)]
pub struct CmdResult<'a> {
    pub program: &'a str,
    pub status_ok: bool,
    pub stdout: &'a str,
    pub stderr: &'a str,
}

/// 外部コマンドを実行し、stdout/stderrをUTF-8として返す（失敗時も内容を保持）
/// - リアルタイム用途ではないので、まずは単純実装でOK
pub fn run_command(program: &str, args: &[&str]) -> Result<(i32, String, String)> {
    let output: Output = Command::new(program)
        .args(args)
        .output()
        .with_context(|| format!("failed to spawn command: {} {:?}", program, args))?;

    let code = output.status.code().unwrap_or(-1);
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    Ok((code, stdout, stderr))
}

/// コマンドの存在をざっくりチェック（`command -v` を使う）
/// - Ubuntu環境前提。将来的にRust内でPATH探索に置き換えてもよい
pub fn ensure_exists(program: &str) -> Result<()> {
    let (code, _out, _err) = run_command("sh", &["-lc", &format!("command -v {}", program)])?;
    if code != 0 {
        bail!("required command not found in PATH: {}", program);
    }
    Ok(())
}
