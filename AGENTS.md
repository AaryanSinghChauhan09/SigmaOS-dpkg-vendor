# AGENTS.md — SigmaOS-dpkg-vendor

## Build & Test

```sh
cargo build
cargo test
cargo clippy -- -D warnings
cargo fmt --check
```

## Rules

- No unsafe code (`#![forbid(unsafe_code)]`).
- No hardcoded secrets — env vars or secret manager only.
- GPL-3.0-or-later. SigmaOS identity only; no upstream project references.
- Single `main` branch; feature branches only for work needing tests.
- Tests follow AAA pattern.
- Component manifest: `COMPONENT.toml`. Interconnect: `tools-sigmaos.sh`.
- NO DEMO & NO STUB — real working code only.

## Component notes

- `dpkg-vendor`-compatible: `--is`/`--derives-from`/`--query`,
  `--vendor` override, `DEB_VENDOR`/`DPKG_ORIGINS_DIR` env,
  origins-file candidate resolution incl. deprecated no-remap and
  space→dash names with the deprecation warning.
- Perl-fidelity details replicated: `lc(undef)` warnings at script
  lines 92/95/98 for missing Vendor fields or missing parent files;
  `error()` die-exit 25 (first diagnostic) vs usageerr exit 2;
  empty vendor name → `default` fallback.
- Differential-verified: 37/37 scenarios identical vs real
  dpkg-vendor 1.22.6.

## Repository Skill

- Read `.agents/skills/sigmaos-dpkg-vendor-maintenance/SKILL.md` before changing code, tests, manifests, or documentation.
- Also load `~/.agents/skills/sigmaos-universal-component-maintenance/SKILL.md` (universal rules for all SigmaOS repos).
- Also load `~/.agents/skills/sigmaos-engineering-principles-extended/SKILL.md` (domain-specific rules).
- Also load `.agents/skills/sigmaos-debian-mint-parity/SKILL.md`, `.agents/skills/sigmaos-testing-and-verification/SKILL.md`, and `.agents/skills/sigmaos-docs-wiki-and-security/SKILL.md`.
