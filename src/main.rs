//! dpkg-vendor CLI — drop-in compatible with the reference tool.

use sigmaos_dpkg_vendor as dv;
use std::process::ExitCode;

const USAGE: &str = "Usage: dpkg-vendor [<option>…] [<command>]

Commands:
  --is <vendor>           returns true if current vendor is <vendor>.
  --derives-from <vendor> returns true if current vendor derives from <vendor>.
  --query <field>         print the content of the vendor-specific field.
  --help                  show this help message.
  --version               show the version.

Options:
  --vendor <vendor>       assume <vendor> is the current vendor.
";

const VERSION: &str = "Debian dpkg-vendor version 1.22.6.

This is free software; see the GNU General Public License version 2 or
later for copying conditions. There is NO warranty.
";

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().collect();
    let prog = argv
        .first()
        .cloned()
        .unwrap_or_else(|| dv::PROG.to_string());
    let args: Vec<String> = argv.iter().skip(1).cloned().collect();
    let mut vendor_opt: Option<String> = None;
    let mut action: Option<(String, String)> = None; // (name, param)

    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        if a == "--vendor" {
            i += 1;
            if i >= args.len() {
                return usage_err("--vendor needs a parameter");
            }
            vendor_opt = Some(args[i].clone());
        } else if a == "--is" || a == "--derives-from" || a == "--query" {
            let cmd = &a[2..];
            if let Some((prev, _)) = &action {
                return usage_err(&format!("two commands specified: --{cmd} and --{prev}"));
            }
            i += 1;
            if i >= args.len() {
                return usage_err(&format!("--{cmd} needs a parameter"));
            }
            action = Some((cmd.to_string(), args[i].clone()));
        } else if a == "-?" || a == "--help" {
            print!("{USAGE}");
            return ExitCode::SUCCESS;
        } else if a == "--version" {
            print!("{VERSION}");
            return ExitCode::SUCCESS;
        } else {
            return usage_err(&format!("unknown option '{a}'"));
        }
        i += 1;
    }

    let Some((cmd, param)) = action else {
        return usage_err("need an action option");
    };

    let origins = dv::origins_dir();
    // --vendor overrides; otherwise DEB_VENDOR/default resolution.
    let vendor = match &vendor_opt {
        Some(v) => Some(v.clone()),
        None => dv::current_vendor(&origins),
    };

    // Resolve the vendor's origins info. `$vendor || 'default'` in the
    // reference: an unidentified current vendor falls back to 'default'.
    let lookup = vendor.clone().unwrap_or_else(|| "default".to_string());
    let Some((info, deprecated)) = dv::vendor_info(&origins, &lookup) else {
        let mut out = dv::Outcome::default();
        out.diagnostics.push(dv::Diagnostic::Fatal(format!(
            "vendor {} doesn't exist in {}",
            vendor.as_deref().unwrap_or("default"),
            origins.display()
        )));
        dv::render(&out);
        return ExitCode::from(out.fatal_exit_code() as u8);
    };
    if deprecated {
        // The deprecation warning names the matched filename.
        if let Some((path, _)) = dv::vendor_file(&origins, &lookup) {
            let name = path.file_name().unwrap().to_string_lossy().to_string();
            eprintln!(
                "{0}: warning: {1} origin filename is deprecated; it should have only alphanumeric or dash characters",
                dv::PROG, name
            );
        }
    }

    let mut out = dv::Outcome::default();
    let mut perl_warnings: Vec<String> = Vec::new();
    match cmd.as_str() {
        "is" => {
            match info.get("Vendor") {
                Some(v) if v.eq_ignore_ascii_case(&param) => out.status = 0,
                Some(_) => out.status = 1,
                // lc(undef) warning at script line 92.
                None => {
                    perl_warnings.push(dv::lc_undef_warning(&prog, 92));
                    out.status = 1;
                }
            }
        }
        "derives-from" => {
            out.status = if dv::derives_from(&origins, &info, &param, &prog, &mut perl_warnings) {
                0
            } else {
                1
            };
        }
        "query" => {
            if let Some(v) = info.get(&param) {
                println!("{v}");
                out.status = 0;
            } else {
                out.status = 1;
            }
        }
        _ => unreachable!(),
    }
    for w in perl_warnings {
        eprintln!("{w}");
    }
    dv::render(&out);
    ExitCode::from(out.status as u8)
}

fn usage_err(msg: &str) -> ExitCode {
    eprintln!("{}: error: {msg}", dv::PROG);
    eprintln!();
    eprintln!("Use --help for program usage information.");
    ExitCode::from(2)
}
