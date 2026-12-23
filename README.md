# SigmaOS-dpkg-vendor

`dpkg-vendor`-compatible Debian vendor identification: `--is`,
`--derives-from` (Parent-chain walk), `--query <field>`, `--vendor`
override, `DEB_VENDOR` and `DPKG_ORIGINS_DIR` environment support,
origins-file name resolution including deprecated compatibility names.

## Usage

```
dpkg-vendor [<option>…] [<command>]
  --is <vendor>           true if current vendor is <vendor>
  --derives-from <vendor> true if current vendor derives from <vendor>
  --query <field>         print vendor-specific field
  --vendor <vendor>       assume <vendor> is the current vendor
  --help / --version
```

## Fidelity

Differential-verified against the reference `dpkg-vendor` 1.22.6:
37/37 scenarios byte-identical, including perl `lc(undef)` warnings,
deprecated filename warnings, `die`-semantics exit 25, and usageerr
exit 2.

## Build & Test

```sh
cargo build && cargo test
cargo clippy -- -D warnings && cargo fmt --check
```

## Packaging

`scripts/build-deb.sh` builds the binary with cargo and packs it as
`sigmaos-dpkg-vendor_<ver>_<arch>.deb` via `dpkg-deb` for the SigmaOS Debian overlay
(`SigmaOS-pkgs-deb`, suite `trixie-sigmaos`). The binary
installs as `/usr/bin/sigmaos-dpkg-vendor` — never the upstream archive name — so
it cannot collide with the corresponding Debian package.
`tests/build-deb.sh` verifies the package. Flags: `--debug`,
`--output=DIR`, `--version=VER` (default `0.1.0-1` from `Cargo.toml`).

## What's next

- Declared next milestone: Dpkg::Vendor::* object hooks parity
- Harden edge cases, extend differential tests against the reference behavior, and wire the component into the ISO image / dependent suites.
- Agent entry points: `AGENTS.md` (rules), `STATUS.md` (current state + fleet connections), `COMPONENT.toml` (contract), `wiki/` (full docs).

## See Also

## Depends on

- [SigmaOS-dpkg-scan](https://github.com/AaryanSinghChauhan09/SigmaOS-dpkg-scan) — .deb control extraction and deb822 parsing; delegates Packages/Sources index generation to dpkg-scanpackages/dpkg-scansources
