# AGENTS.md

`rust` 分支已精简为纯 Rust CLI 工作区（原 Flutter/Dart/Node/移动端代码保留在 `main` 分支）。

## 仓库布局

```
rust/Cargo.toml                 Rust Cargo 工作区配置
rust/crates/dsh-client/         纯 Rust DSH HTTP/RPC、/api/remote.mux WebSocket 客户端与 Mock 集成测试
rust/crates/dsh-cli/            `dsh-cli` 命令行入口（基于 clap）
rust/README.md                  构建、认证与完整子命令说明
rust/DECISIONS.md               架构决策记录（ADR-001 ~ ADR-007）
rust/MAP.md                     迁移清单与模块状态
```

## 验证命令

```bash
cd rust
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## Git 纪律

- 提交前只显式暂存目标文件（避免无差别 `git add .` 混入未预期产物）。
- 使用规范提交格式：`type(scope): short imperative line`。
