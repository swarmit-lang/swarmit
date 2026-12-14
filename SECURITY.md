# Security Policy

## Security Model

SwarmIt compiles and runs untrusted code, including code written by AI models, inside a WebAssembly sandbox. Its safety depends on four things:

1. Static capability checks. Pure functions cannot invoke host capabilities without declaring `uses [...]`, and pure modules emit `.wasm` binaries with zero host I/O imports.
2. Runtime capability checks. Every `swarmit_rt` host import checks the runtime `--allow` capability set before executing any host action.
3. Bounded memory. Compiled modules execute inside a single WebAssembly linear memory capped at `256` pages (16 MiB) with bounds-checked host memory reads.
4. Fuel metering. Execution is bounded by `wasmi` instruction fuel (`--fuel`), preventing infinite loops from hanging the host process.

We treat any way around these as a security vulnerability. That includes escaping capability restrictions, causing host panics or out-of-bounds reads/writes from malicious `.swt` source, generating invalid WebAssembly that bypasses `wasmparser::validate`, or causing unbounded CPU/memory exhaustion in the compiler or runtime.

## Supported Versions

| Version | Supported |
| ------- | --------- |
| `0.2.x` | Yes       |
| `0.1.x` | No        |

## Reporting a Vulnerability

**Please do not report security vulnerabilities through public GitHub issues.**

Instead, report vulnerabilities privately via GitHub Security Advisories (the **Security -> Report a vulnerability** tab on this repository).

Please include:

- A minimal `.swt` source snippet or `.wasm` binary reproducing the issue
- The exact `swarmit` command and flags used
- Observed behavior vs. expected behavior
- Your `rustc --version` and operating system

We'll reply to confirm we got the report, look into it, and agree on a disclosure date once a fix is ready.
