//! The pack keeps one copy of every shader and spell file for each engine. They must stay the
//! same file: a shader is written once and both engines run it.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

fn pack() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap()
}

/// Every file under `root` with this extension, by its path inside `root`.
fn files(root: &Path, extension: &str) -> BTreeMap<String, Vec<u8>> {
    let mut found = BTreeMap::new();
    let mut folders = vec![root.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(&folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else if path.to_string_lossy().ends_with(extension) {
                let name = path.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
                found.insert(name, fs::read(&path).unwrap());
            }
        }
    }
    found
}

fn same(native: &Path, web: &Path, extension: &str) {
    let a = files(native, extension);
    let b = files(web, extension);
    let mut wrong = Vec::new();
    for (name, text) in &a {
        match b.get(name) {
            None => wrong.push(format!("{name}: missing from the three.js half")),
            Some(other) if other != text => wrong.push(format!("{name}: the two copies differ")),
            _ => {}
        }
    }
    for name in b.keys() {
        if !a.contains_key(name) {
            wrong.push(format!("{name}: missing from the native half"));
        }
    }
    assert!(!a.is_empty(), "no {extension} files under {}", native.display());
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn both_engines_run_the_same_shaders() {
    same(&pack().join("z3d/crate/src"), &pack().join("threejs/src"), ".wesl");
}

#[test]
fn both_engines_read_the_same_spell_files() {
    same(&pack().join("z3d/assets/spells"), &pack().join("threejs/public/spells"), ".spell.toml");
}
