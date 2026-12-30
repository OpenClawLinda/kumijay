//! The panel's own files, carried by the binary: `ui/dist` is what its build writes, and an installed Kumi has
//! no folder beside it to read. Without that folder the table is empty, and the server serves its own page saying the
//! panel isn't built, so this checkout builds whether or not the panel has been.
fn main() {
    let dist = std::path::Path::new("ui/dist");
    println!("cargo:rerun-if-changed={}", dist.display());
    let mut rows = String::new();
    let mut listed: Vec<(String, std::path::PathBuf)> = Vec::new();
    let mut take = |name: String, path: std::path::PathBuf| {
        println!("cargo:rerun-if-changed={}", path.display());
        listed.push((name, path));
    };
    if dist.join("index.html").is_file() {
        take("index.html".into(), dist.join("index.html"));
        if dist.join("device.html").is_file() {
            take("device.html".into(), dist.join("device.html"));
        }
        if let Ok(entries) = std::fs::read_dir(dist.join("assets")) {
            let mut assets: Vec<_> = entries.filter_map(Result::ok).map(|entry| entry.path()).filter(|path| path.is_file()).collect();
            // In a settled order, so two builds of the same files make the same binary.
            assets.sort();
            for asset in assets {
                let Some(name) = asset.file_name().and_then(|name| name.to_str()) else { continue };
                take(format!("assets/{name}"), asset.clone());
            }
        }
    }
    for (name, path) in listed {
        let whole = std::fs::canonicalize(&path).unwrap_or(path);
        rows.push_str(&format!("    ({name:?}, include_bytes!({:?})),\n", whole.display().to_string()));
    }
    let table = format!("/// The panel's files, as its build wrote them.\npub static PANEL: &[(&str, &[u8])] = &[\n{rows}];\n");
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR")).join("panel.rs");
    std::fs::write(out, table).expect("the panel's table is written");
}
