# AudiFow Phase 0: 観測ツール

## 前提（Ubuntu側）
以下のコマンドが入っていること：
- wpctl（WirePlumberのCLI）
- pw-dump（PipeWireのダンプ）

通常は PipeWire / WirePlumber が入っていれば揃います。

## ビルド
```bash
cd audifow
cargo build
```
## 使い方
```bash
cargo run -- <コマンド> [オプション]
```