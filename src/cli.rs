use std::{env, io, path::PathBuf};
#[derive(Default)]
pub struct Args {
    pub paths: Vec<PathBuf>,
    pub line: usize,
}
pub fn parse() -> io::Result<Option<Args>> {
    let mut args = Args::default();
    let mut literal = false;
    for arg in env::args_os().skip(1) {
        if !literal {
            match arg.to_str().unwrap_or("") {
                "--" => {
                    literal = true;
                    continue;
                }
                "--help" | "-h" => {
                    println!(
                        "Giga — terminal text editor\nUsage: giga [+LINE] [FILE ... | DIRECTORY]\n  -h, --help     Show this help\n  -V, --version  Show version\n  --             End options\nPress Ctrl+G inside Giga for shortcuts."
                    );
                    return Ok(None);
                }
                "--version" | "-V" => {
                    println!("giga {}", env!("CARGO_PKG_VERSION"));
                    return Ok(None);
                }
                s if s.starts_with('+') && s[1..].parse::<usize>().is_ok() => {
                    args.line = s[1..].parse().unwrap();
                    continue;
                }
                s if s.starts_with('-') => {
                    return Err(io::Error::other(format!("Unknown option {s}, try --help")));
                }
                _ => (),
            }
        }
        args.paths.push(arg.into())
    }
    Ok(Some(args))
}
