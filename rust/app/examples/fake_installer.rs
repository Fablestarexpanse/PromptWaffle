//! A stand-in installer for scripts/compare-m6b.js: appends its arguments,
//! as one JSON line, to the file named by PW_FAKE_INSTALLER_LOG.

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(log) = std::env::var_os("PW_FAKE_INSTALLER_LOG") {
        let line = format!("{}\n", serde_json::to_string(&args).unwrap_or_default());
        let mut f = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(log)
            .expect("log");
        std::io::Write::write_all(&mut f, line.as_bytes()).expect("write");
    }
}
