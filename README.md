# dsh-Go (`rust` branch — Pure Rust CLI)

This branch contains the pure Rust CLI (`dsh-cli`) and client library (`dsh-client`) for DeepSeek Harness (`dsh web`), stripped of the legacy Flutter/Dart/Node GUI & mobile runtime code (which remains preserved on the `main` branch).

## Quick Start

```bash
cd rust
cargo test --workspace
cargo build --release -p dsh-cli
./target/release/dsh-cli --help
```

See [rust/README.md](rust/README.md) for authentication, command reference, and architecture notes, and [rust/DECISIONS.md](rust/DECISIONS.md) for ADRs.

## License

See [LICENSE](LICENSE) and [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
