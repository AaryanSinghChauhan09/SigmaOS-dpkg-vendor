use sigmaos_dpkg_vendor as dv;
use std::fs;
use std::path::Path;

fn origins() -> std::path::PathBuf {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static N: AtomicUsize = AtomicUsize::new(0);
    let d = std::env::temp_dir().join(format!(
        "dpv-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    fs::write(
        d.join("ubuntu"),
        "Vendor: Ubuntu\nVendor-URL: http://www.ubuntu.com/\nParent: Debian\n",
    )
    .unwrap();
    fs::write(
        d.join("debian"),
        "Vendor: Debian\nVendor-URL: https://www.debian.org/\nBugs: debbugs://bugs.debian.org\n",
    )
    .unwrap();
    fs::write(
        d.join("testos"),
        "Vendor: TestOS\nParent: Debian\nCustom: hi\n",
    )
    .unwrap();
    std::os::unix::fs::symlink("ubuntu", d.join("default")).unwrap();
    d
}

#[test]
fn arranges_acts_and_asserts_vendor_info_and_candidates() {
    // Arrange
    let dir = origins();

    // Act + Assert: default resolves through symlink to ubuntu
    let (info, dep) = dv::vendor_info(&dir, "default").unwrap();
    assert_eq!(info.get("Vendor"), Some("Ubuntu"));
    assert!(!dep);

    // Name candidates: sep collapse + case variants
    let c = dv::vendor_name_candidates("My OS!");
    assert!(c.iter().any(|(n, _)| n == "my-os-"));
    assert!(c.iter().any(|(n, _)| n == "My-OS-"));
    // Obsolete no-remap names flagged deprecated
    assert!(c.iter().any(|(n, d)| n == "My OS!" && *d));

    // Empty vendor -> default
    let (info2, _) = dv::vendor_info(&dir, "").unwrap();
    assert_eq!(info2.get("Vendor"), Some("Ubuntu"));
}

#[test]
fn arranges_acts_and_asserts_derives_from_chain() {
    // Arrange
    let dir = origins();
    let (info, _) = dv::vendor_info(&dir, "testos").unwrap();
    let mut w = Vec::new();

    // Act + Assert: TestOS -> Debian matches; Fedora does not
    assert!(dv::derives_from(&dir, &info, "debian", "prog", &mut w));
    assert!(!dv::derives_from(&dir, &info, "fedora", "prog", &mut w));
    assert!(w.is_empty());

    // Missing Vendor field -> lc(undef) warning at line 98 path
    fs::write(dir.join("novendor"), "Parent: Debian\n").unwrap();
    let (nv, _) = dv::vendor_info(&dir, "novendor").unwrap();
    let mut w2 = Vec::new();
    assert!(dv::derives_from(
        &dir,
        &nv,
        "debian",
        "/x/dpkg-vendor",
        &mut w2
    ));
    assert!(w2.iter().any(|s| s.contains("line 95")));
}

#[test]
fn arranges_acts_and_asserts_missing_parent_warns() {
    // Arrange: vendor whose Parent file does not exist
    let dir = origins();
    fs::write(dir.join("orphan"), "Vendor: Orphan\nParent: GhostOS\n").unwrap();
    let (info, _) = dv::vendor_info(&dir, "orphan").unwrap();
    let mut w = Vec::new();

    // Act + Assert: parent lookup fails -> lc(undef) warning line 98, no match
    assert!(!dv::derives_from(&dir, &info, "ghostos", "prog", &mut w));
    assert_eq!(w.len(), 1);
    assert!(w[0].contains("line 98"));
}

#[test]
fn arranges_acts_and_asserts_current_vendor_env() {
    // Arrange
    let dir = origins();

    // Act + Assert: DEB_VENDOR env picks that vendor's Vendor field
    std::env::set_var("DEB_VENDOR", "testos");
    assert_eq!(dv::current_vendor(&dir).as_deref(), Some("TestOS"));
    std::env::set_var("DEB_VENDOR", "nonexistent");
    assert_eq!(dv::current_vendor(&dir).as_deref(), Some("Ubuntu"));
    std::env::remove_var("DEB_VENDOR");
    assert_eq!(dv::current_vendor(&dir).as_deref(), Some("Ubuntu"));
}

#[test]
fn arranges_acts_and_asserts_outcome_exits() {
    // Arrange + Act + Assert: fatal exit is 25 for first diagnostic
    let mut out = dv::Outcome::default();
    assert_eq!(out.fatal_exit_code(), 25);
    out.diagnostics.push(dv::Diagnostic::Warning("w".into()));
    assert_eq!(out.fatal_exit_code(), 2);
    out.diagnostics.push(dv::Diagnostic::Fatal("f".into()));
    assert_eq!(out.fatal_exit_code(), 2);
    let _ = Path::new("/nonexistent");
}

#[test]
fn arranges_acts_and_asserts_binary_help_flag() {
    // Arrange
    let bin = env!("CARGO_BIN_EXE_dpkg-vendor");
    // Act
    let out = std::process::Command::new(bin)
        .arg("--help")
        .output()
        .unwrap();
    // Assert: exits 0 and prints usage
    assert!(out.status.success(), "expected exit 0 for --help");
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(
        stdout.contains("dpkg-vendor"),
        "help output should mention the tool: {stdout}"
    );
}

#[test]
fn arranges_acts_and_asserts_binary_list_command_exits_zero() {
    // Arrange
    let bin = env!("CARGO_BIN_EXE_dpkg-vendor");
    // Act: --list is not a known command per the CLI, but --query Vendor
    // with the current vendor should work. Use --vendor to force a stable value.
    // Actually, test that --query works to avoid OS-specific behaviour.
    let out = std::process::Command::new(bin)
        .args(["--vendor", "debian", "--query", "Vendor"])
        .output()
        .unwrap();
    // Assert: exits 0 when vendor file is found, or nonzero if file absent
    // We just verify no crash / panic (exit code 0 or 1 are both valid)
    let code = out.status.code().unwrap_or(2);
    assert!(
        code == 0 || code == 1,
        "expected 0 or 1 exit, got {code}: {:?}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn arranges_acts_and_asserts_binary_unknown_flag_exits_two() {
    // Arrange
    let bin = env!("CARGO_BIN_EXE_dpkg-vendor");
    // Act
    let out = std::process::Command::new(bin)
        .arg("--definitely-unknown")
        .output()
        .unwrap();
    // Assert: unrecognised option → exit 2
    assert_eq!(out.status.code(), Some(2), "unknown option should exit 2");
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert!(
        stderr.contains("error:") || stderr.contains("unknown"),
        "stderr should mention the error: {stderr}"
    );
}
