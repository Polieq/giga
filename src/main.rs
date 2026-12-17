use giga::{app::App, cli, terminal::Terminal, ui};
use std::io::{self, IsTerminal, Write};
fn run() -> io::Result<()> {
    let Some(args) = cli::parse()? else {
        return Ok(());
    };
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return Err(io::Error::other("An interactive terminal is required"));
    }
    let mut app = App::new(args)?;
    let mut term = Terminal::enter()?;
    while !app.quit {
        let size = term.size();
        let frame = ui::render(&mut app, size);
        let mut out = io::stdout().lock();
        out.write_all(frame.as_bytes())?;
        out.flush()?;
        drop(out);
        loop {
            if let Some(k) = term.key(150)? {
                app.handle(k);
                break;
            }
            if size != term.size() {
                break;
            }
        }
    }
    Ok(())
}
fn main() {
    if let Err(e) = run() {
        eprintln!("giga: {e}");
        std::process::exit(1)
    }
}
