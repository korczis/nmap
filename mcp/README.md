# Source metadata over MCP

The standalone `nmap-metadata` binary answers three questions over
[MCP stdio](https://modelcontextprotocol.io/specification/2025-11-25/basic/transports).
It embeds the source inputs when compiled. Rebuild after a source change. An installed copy
of Nmap may have a different version or configuration.

| Tool | Source | Answer |
| --- | --- | --- |
| `nmap_system_version` | [nmap.h](../nmap.h) | Default version and build number |
| `nmap_documentation` | [README.md](../README.md) | Documentation, license and contribution links |
| `nmap_build_configuration` | [configure.ac](../configure.ac) | Autoconf minimum and output names |

The binary has no dependency on a built scanner. It reads no files at runtime, makes no
network requests and launches no processes. Missing or ambiguous declarations stop startup.
The reader matches complete version field names. Tabs and spaces between tokens are
interchangeable, so changing the spacing cannot hide a duplicate definition.
The Autoconf minimum version, header list and output file list must each contain a value.
Calls take an empty object `{}` and return structured JSON plus a text copy. All other tool
names and extra arguments are rejected.

## Connect a client

Build the package from the root of this checkout using Rust and Cargo.

```sh
(cd mcp && cargo build --release --locked)
./mcp/target/release/nmap-metadata --catalog
```

Use [the client example](../examples/clients/mcp.json) from the repository root.
For clients that start in a different directory, set `command` to the absolute path of
the binary. Keep `args` empty. The `--catalog` option prints the tool definitions and exits.

## Verify the metadata

To compare an installed binary with a clean checkout, run this from the checkout root.

```sh
nmap-metadata --source-checksums | shasum -a 256 -c -
```

The command prints SHA-256 checksums for the exact bytes of `nmap.h`, `README.md` and
`configure.ac` embedded at build time. On Linux you can also use `sha256sum -c -`.
Local edits or line ending changes will produce a mismatch even when the reported version
stays the same. These checks cover only the three inputs. They do not authenticate the binary
or identify a unique Git commit. Keep the flag out of the MCP client configuration.

To check a committed revision while keeping local edits, run the companion script from
the repository root. It needs Bash, Git, `shasum` and `cmp`. It defaults to `HEAD`.

```sh
nmap-metadata --source-checksums | mcp/verify-source
```

Pass a local commit or tag as the script's only argument to check another revision.
The script compares the full checksum list with the three Git blobs. It rejects missing,
extra or changed entries and leaves the index and working tree alone.

## Check an installed copy offline

Two reader builds can have identical source checksums even if the parser has changed.
Save a receipt from the tested build before installing it. Run these commands from a
clean checkout and keep the resulting directory with your release records.

```sh
binary=./mcp/target/release/nmap-metadata
verifier="$PWD/mcp/verify-install"
receipt=$(mktemp -d)
git rev-parse HEAD > "$receipt/commit"
shasum -a 256 -b < "$binary" | cut -d' ' -f1 > "$receipt/binary.sha256"
"$binary" --source-checksums > "$receipt/sources.sha256"
"$verifier" "$binary" "$receipt"
```

After installation, check the exact file on your path against the saved receipt.
You can run the verifier from any directory. It resolves Git revisions in the checkout
containing the script. Relative paths to the executable and receipt start in your current
directory.

```sh
"$verifier" "$(command -v nmap-metadata)" "$receipt"
```

The verifier reads the executable without running it. It checks the file digest, the
recorded commit and the three source checksums against local Git objects. The revision
defaults to `HEAD`. Pass a trusted commit or tag as a third argument to check an older
release. Keep the receipt separate from the installed file. Anyone able to change both
can replace both, so a matching receipt alone cannot establish who built the file.

## Development checks

The [Rust MCP SDK](https://docs.rs/rmcp/) derives each output schema from the Rust type
that supplies its answer. The tests start the binary, negotiate a session, call every tool
and compare discovery with the [generated catalog](../docs/generated/mcp-tools.json).
After a deliberate schema change, rebuild and regenerate the catalog from the repository root.

```sh
./mcp/target/release/nmap-metadata --catalog > docs/generated/mcp-tools.json
```

Before publishing a lockfile change, run the dependency check from the package directory.
It uses only the Rust standard library and checks the registry recorded for each dependency
without fetching crates or printing source URLs. CI runs it before the first Cargo command.

```sh
cd mcp
mkdir -p target
rustc --edition 2024 --test tests/registry.rs -o target/registry-tests
./target/registry-tests
```

Run the remaining checks from the same directory. The benchmark includes process startup.

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo install cargo-llvm-cov --version 0.9.1 --locked
cargo llvm-cov --locked --fail-under-lines 100 --fail-under-functions 100
cargo bench --locked --bench catalog
bash tests/verify-source.sh ./target/release/nmap-metadata
```
