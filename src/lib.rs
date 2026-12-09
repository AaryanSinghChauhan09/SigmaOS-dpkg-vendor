#![forbid(unsafe_code)]
//! dpkg-vendor library — Debian vendor identification, mirroring
//! Dpkg::Vendor + the dpkg-vendor front-end: origins directory lookup
//! (`DPKG_ORIGINS_DIR` or `/etc/dpkg/origins`), multi-candidate vendor
//! filename resolution with deprecation warnings, `is`/`derives-from`/
//! `query` commands, DEB_VENDOR/`--vendor` overrides, and the perl
//! `die`/`usageerr` exit-code taxonomy.

use std::fs;
use std::path::{Path, PathBuf};

use sigmaos_dpkg_scan::{get_field, parse_deb822, Deb822};

/// Program name used in diagnostics.
pub const PROG: &str = "dpkg-vendor";

/// Origins directory: `DPKG_ORIGINS_DIR` overrides the default.
pub fn origins_dir() -> PathBuf {
    if let Ok(d) = std::env::var("DPKG_ORIGINS_DIR") {
        if !d.is_empty() {
            return PathBuf::from(d);
        }
    }
    PathBuf::from("/etc/dpkg/origins")
}

/// Perl `s{[^A-Za-z0-9]+}{-}g`: every run of non-alphanumerics
/// (including leading/trailing) collapses to a single '-'.
fn sep_to_dash(s: &str) -> String {
    let mut out = String::new();
    let mut in_sep = false;
    for c in s.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
            in_sep = false;
        } else if !in_sep {
            out.push('-');
            in_sep = true;
        }
    }
    out
}

/// Perl `s{\s+}{-}g`: whitespace runs collapse to '-'.
fn ws_to_dash(s: &str) -> String {
    let mut out = String::new();
    let mut in_ws = false;
    for c in s.chars() {
        if c.is_whitespace() {
            if !in_ws {
                out.push('-');
                in_ws = true;
            }
        } else {
            out.push(c);
            in_ws = false;
        }
    }
    out
}

/// The four case variants Perl tries for a base name:
/// lc, as-is, ucfirst-lc, ucfirst.
fn case_variants(base: &str) -> [String; 4] {
    let lc = base.to_lowercase();
    [
        lc.clone(),
        base.to_string(),
        capitalize(&lc),
        capitalize(base),
    ]
}

/// Vendor filename candidates, replicating `get_vendor_file()`:
/// non-alnum runs → `-`, four case variants, then the obsolete
/// no-remap and space→`-` compatibility names (flagged deprecated).
/// Returns (name, deprecated) pairs in lookup order.
pub fn vendor_name_candidates(vendor: &str) -> Vec<(String, bool)> {
    let mut names: Vec<(String, bool)> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut push = |n: String, dep: bool| {
        if seen.insert(n.clone()) {
            names.push((n, dep));
        }
    };

    for n in case_variants(&sep_to_dash(vendor)) {
        push(n, false);
    }

    // Obsolete compatibility names (deprecated upstream but still
    // live in the reference implementation).
    for n in case_variants(vendor) {
        push(n, true);
    }
    if vendor.chars().any(|c| c.is_whitespace()) {
        for n in case_variants(&ws_to_dash(vendor)) {
            push(n, true);
        }
    }
    names
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// A parsed vendor origins file.
#[derive(Debug, Default)]
pub struct VendorInfo {
    pub fields: Deb822,
}

impl VendorInfo {
    pub fn get(&self, key: &str) -> Option<&str> {
        get_field(&self.fields, key)
    }
}

/// Find the origins file for `vendor` (or "default"), returning
/// (path, deprecated-name-used). Mirrors get_vendor_file + the
/// deprecation warning emitted for obsolete names.
pub fn vendor_file(origins: &Path, vendor: &str) -> Option<(PathBuf, bool)> {
    for (name, dep) in vendor_name_candidates(vendor) {
        let p = origins.join(&name);
        if p.exists() {
            return Some((p, dep));
        }
    }
    None
}

/// Load and parse a vendor origins file. An empty vendor name falls
/// back to "default" (`shift || 'default'` in the reference).
pub fn vendor_info(origins: &Path, vendor: &str) -> Option<(VendorInfo, bool)> {
    let vendor = if vendor.is_empty() { "default" } else { vendor };
    let (path, dep) = vendor_file(origins, vendor)?;
    let text = fs::read_to_string(&path).ok()?;
    Some((
        VendorInfo {
            fields: parse_deb822(&text),
        },
        dep,
    ))
}

/// Name of the current vendor: `DEB_VENDOR` env first (its file's
/// `Vendor` field), else the `default` origins file's `Vendor` field.
pub fn current_vendor(origins: &Path) -> Option<String> {
    if let Ok(deb) = std::env::var("DEB_VENDOR") {
        if !deb.is_empty() {
            if let Some((info, _)) = vendor_info(origins, &deb) {
                if let Some(v) = info.get("Vendor") {
                    return Some(v.to_string());
                }
            }
        }
    }
    let (info, _) = vendor_info(origins, "default")?;
    info.get("Vendor").map(|s| s.to_string())
}

/// Diagnostics emitted during a run (in order).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Diagnostic {
    /// `warning:` on stderr.
    Warning(String),
    /// usageerr: `error:` + blank + help hint, exit 2.
    UsageError(String),
    /// error(): `error:` only; exit follows perl `die` semantics.
    Fatal(String),
}

/// Outcome of a dpkg-vendor invocation.
#[derive(Debug, Default)]
pub struct Outcome {
    pub diagnostics: Vec<Diagnostic>,
    /// Exit status for the is/derives-from/query result.
    pub status: i32,
}

impl Outcome {
    /// perl `die` exit status: 25 (ENOTTY from report()'s first
    /// terminal ioctl) when the fatal is the first diagnostic, else 2.
    pub fn fatal_exit_code(&self) -> i32 {
        let prior = self
            .diagnostics
            .iter()
            .filter(|d| !matches!(d, Diagnostic::Fatal(_)))
            .count();
        if prior == 0 {
            25
        } else {
            2
        }
    }
}

/// Perl `lc(undef)` diagnostic, emitted when a Vendor field is
/// missing at the given script line (is→92, self→95, parent→98).
pub fn lc_undef_warning(prog: &str, line: u32) -> String {
    format!("Use of uninitialized value in lc at {prog} line {line}.")
}

/// `derives-from` semantics: true when `param` equals (case-
/// insensitively) the Vendor field of `info` or of any ancestor
/// reachable through the `Parent` chain. Missing Vendor fields and
/// missing parent files produce the reference's `lc(undef)` warning
/// (recorded in `warnings`) and count as non-matches.
pub fn derives_from(
    origins: &Path,
    info: &VendorInfo,
    param: &str,
    prog: &str,
    warnings: &mut Vec<String>,
) -> bool {
    // Line 95: current vendor's own Vendor field.
    match info.get("Vendor") {
        Some(v) if v.eq_ignore_ascii_case(param) => return true,
        Some(_) => {}
        None => warnings.push(lc_undef_warning(prog, 95)),
    }
    let mut parent = info.get("Parent").map(|s| s.to_string());
    while let Some(p) = parent {
        match vendor_info(origins, &p) {
            Some((pi, _)) => {
                // Line 98: ancestor's Vendor field.
                match pi.get("Vendor") {
                    Some(v) if v.eq_ignore_ascii_case(param) => return true,
                    Some(_) => {}
                    None => warnings.push(lc_undef_warning(prog, 98)),
                }
                parent = pi.get("Parent").map(|s| s.to_string());
            }
            // undef->{'Vendor'} autovivifies → lc(undef) warning, then
            // `defined($info)` fails and the loop exits.
            None => {
                warnings.push(lc_undef_warning(prog, 98));
                return false;
            }
        }
    }
    false
}

/// Render all diagnostics to their streams (warnings/errors → stderr).
pub fn render(out: &Outcome) {
    for d in &out.diagnostics {
        match d {
            Diagnostic::Warning(m) => eprintln!("{PROG}: warning: {m}"),
            Diagnostic::UsageError(m) => {
                eprintln!("{PROG}: error: {m}");
                eprintln!();
                eprintln!("Use --help for program usage information.");
            }
            Diagnostic::Fatal(m) => eprintln!("{PROG}: error: {m}"),
        }
    }
}
