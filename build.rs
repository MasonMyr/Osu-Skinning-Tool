// Embeds the template PNGs: the folder layout doubles as the element catalog.
use std::{env, fs, path::Path};

fn walk(dir: &Path, root: &Path, out: &mut String) {
    let mut entries: Vec<_> = fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            walk(&p, root, out);
        } else if p.extension().is_some_and(|e| e == "png") {
            let rel = p.strip_prefix(root).unwrap().to_str().unwrap().replace('\\', "/");
            out.push_str(&format!("({rel:?}, include_bytes!({:?})),\n", p.to_str().unwrap()));
        }
    }
}

fn main() {
    // The icon Explorer and the taskbar show for the .exe.
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if env::var_os("CARGO_CFG_WINDOWS").is_some() {
        winresource::WindowsResource::new().set_icon("assets/icon.ico").compile().unwrap();
    }
    let root = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("beatmap skin templates");
    println!("cargo:rerun-if-changed={}", root.display());
    let mut out = String::from("pub static TEMPLATE: &[(&str, &[u8])] = &[\n");
    walk(&root, &root, &mut out);
    out.push_str("];\n");
    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join("template.rs"), out).unwrap();
}
