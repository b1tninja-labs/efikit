# efikit

Read-only, sans-I/O reader for UEFI data: variable stores, signature lists (Secure Boot db and dbx), boot options and the EFI system partition's well-known paths

Status: scaffold. Nothing here is implemented beyond `name()`.

## Use

    cargo add efikit    # after the first publish; the name is not yet reserved
    cargo run

## Develop

    cargo fmt --check
    cargo clippy --all-targets -- -D warnings
    cargo test
    cargo doc --no-deps

Minimum supported Rust version: 1.85 (see `docs/msrv.md`). Contributing: `CONTRIBUTING.md`.
