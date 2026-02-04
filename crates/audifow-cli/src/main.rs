use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use serde_json::Value;
use std::collections::BTreeMap;

use audifow_core::cmd::{ensure_exists, run_command};

#[derive(Parser, Debug)]
#[command(name = "audifow", version, about = "AudiFow Phase 0: Observe PipeWire world")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// PipeWireが動いているかを確認し、wpctl statusを表示
    Status,
    /// pw-dump を解析して Node / Port を一覧表示
    Nodes {
        /// ノード名やクラスで絞り込み（部分一致）
        #[arg(long)]
        filter: Option<String>,
        /// Portも表示する（多くなるので必要なときだけ）
        #[arg(long)]
        show_ports: bool,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Status => cmd_status(),
        Commands::Nodes { filter, show_ports } => cmd_nodes(filter.as_deref(), show_ports),
    }
}

fn cmd_status() -> Result<()> {
    // 必要コマンドの存在チェック
    ensure_exists("wpctl")?;

    // wpctl status が通れば、とりあえず「PipeWire/WirePlumber系が動いてる」判定にする
    let (code, out, err) = run_command("wpctl", &["status"])
        .context("failed to run: wpctl status")?;

    println!("== audifow status ==");
    println!("wpctl status exit code: {}", code);
    if code == 0 {
        println!("PipeWire/WirePlumber: OK (at least wpctl responds)\n");
    } else {
        println!("PipeWire/WirePlumber: NG (wpctl returned non-zero)\n");
    }

    if !out.trim().is_empty() {
        println!("--- wpctl status (stdout) ---");
        print!("{}", out);
        if !out.ends_with('\n') {
            println!();
        }
    }

    if !err.trim().is_empty() {
        eprintln!("--- wpctl status (stderr) ---");
        eprint!("{}", err);
        if !err.ends_with('\n') {
            eprintln!();
        }
    }

    Ok(())
}

#[derive(Debug, Clone)]
struct NodeInfo {
    id: i64,
    name: String,
    media_class: String,
    description: String,
}

#[derive(Debug, Clone)]
struct PortInfo {
    id: i64,
    node_id: i64,
    direction: String,
    name: String,
    alias: String,
}

fn cmd_nodes(filter: Option<&str>, show_ports: bool) -> Result<()> {
    ensure_exists("pw-dump")?;

    let (code, out, err) = run_command("pw-dump", &[])
        .context("failed to run: pw-dump")?;

    if code != 0 {
        anyhow::bail!("pw-dump failed (code={}). stderr:\n{}", code, err);
    }

    let v: Value = serde_json::from_str(&out).context("failed to parse pw-dump JSON")?;
    let arr = v.as_array().context("pw-dump JSON is not an array")?;

    let mut nodes: Vec<NodeInfo> = Vec::new();
    let mut ports: Vec<PortInfo> = Vec::new();

    for obj in arr {
        if let Some(t) = obj.get("type").and_then(|x| x.as_str()) {
            if t.contains("Node") {
                if let Some(n) = parse_node(obj) {
                    nodes.push(n);
                }
            } else if t.contains("Port") {
                if let Some(p) = parse_port(obj) {
                    ports.push(p);
                }
            }
        } else {
            // typeが無い要素もあるので無視
        }
    }

    // filter（部分一致）
    if let Some(f) = filter {
        let f = f.to_lowercase();
        nodes.retain(|n| {
            n.name.to_lowercase().contains(&f)
                || n.media_class.to_lowercase().contains(&f)
                || n.description.to_lowercase().contains(&f)
        });
    }

    // ノードID -> ports
    let mut ports_by_node: BTreeMap<i64, Vec<PortInfo>> = BTreeMap::new();
    for p in ports {
        ports_by_node.entry(p.node_id).or_default().push(p);
    }

    // 表示
    println!("== audifow nodes ==");
    println!("nodes: {}", nodes.len());
    println!();

    // 列幅の簡易調整
    let id_w = 6usize;
    let name_w = 34usize;
    let class_w = 22usize;

    println!(
        "{:>id_w$}  {:name_w$}  {:class_w$}  {}",
        "ID",
        "NAME",
        "CLASS",
        "DESCRIPTION",
        id_w = id_w,
        name_w = name_w,
        class_w = class_w
    );
    println!("{}", "-".repeat(id_w + 2 + name_w + 2 + class_w + 2 + 24));

    for n in &nodes {
        println!(
            "{:>id_w$}  {:name_w$}  {:class_w$}  {}",
            n.id,
            truncate(&n.name, name_w),
            truncate(&n.media_class, class_w),
            n.description,
            id_w = id_w,
            name_w = name_w,
            class_w = class_w
        );

        if show_ports {
            if let Some(ps) = ports_by_node.get(&n.id) {
                for p in ps {
                    println!(
                        "  - port {:>6}: {:<5}  {:<18}  {}",
                        p.id,
                        p.direction,
                        truncate(&p.name, 18),
                        p.alias
                    );
                }
            }
        }
    }

    if nodes.is_empty() {
        println!("\n(no nodes matched)");
        if filter.is_some() {
            println!("hint: try without --filter");
        }
    }

    Ok(())
}

/// pw-dump要素からNode情報を抜き出す（欠けてても落ちない）
fn parse_node(obj: &Value) -> Option<NodeInfo> {
    let id = obj.get("id")?.as_i64()?;

    // propsは "info" -> "props" で来ることが多い
    let props = obj
        .get("info")
        .and_then(|x| x.get("props"))
        .and_then(|x| x.as_object());

    let name = props
        .and_then(|p| p.get("node.name"))
        .and_then(|x| x.as_str())
        .unwrap_or("(unknown)")
        .to_string();

    let media_class = props
        .and_then(|p| p.get("media.class"))
        .and_then(|x| x.as_str())
        .unwrap_or("(unknown)")
        .to_string();

    let description = props
        .and_then(|p| p.get("node.description"))
        .and_then(|x| x.as_str())
        .or_else(|| props.and_then(|p| p.get("application.name")).and_then(|x| x.as_str()))
        .unwrap_or("")
        .to_string();

    Some(NodeInfo {
        id,
        name,
        media_class,
        description,
    })
}

/// pw-dump要素からPort情報を抜き出す（欠けてても落ちない）
/// Portは props に node.id / port.direction 等が入ることが多い
fn parse_port(obj: &Value) -> Option<PortInfo> {
    let id = obj.get("id")?.as_i64()?;

    let props = obj
        .get("info")
        .and_then(|x| x.get("props"))
        .and_then(|x| x.as_object())?;

    // node.id が数値/文字列のどちらでも来る可能性があるので両対応
    let node_id = props
        .get("node.id")
        .and_then(|x| x.as_i64().or_else(|| x.as_str().and_then(|s| s.parse::<i64>().ok())))?;

    let direction = props
        .get("port.direction")
        .and_then(|x| x.as_str())
        .unwrap_or("?")
        .to_string();

    let name = props
        .get("port.name")
        .and_then(|x| x.as_str())
        .unwrap_or("(unknown)")
        .to_string();

    let alias = props
        .get("port.alias")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();

    Some(PortInfo {
        id,
        node_id,
        direction,
        name,
        alias,
    })
}

fn truncate(s: &str, max: usize) -> String {
    // ざっくり。日本語幅は考慮しない（Phase0なので割り切り）
    if s.chars().count() <= max {
        return s.to_string();
    }
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i + 1 >= max {
            break;
        }
        out.push(ch);
    }
    out.push('…');
    out
}
