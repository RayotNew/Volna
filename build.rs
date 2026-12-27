use std::env;
use std::fs;
use std::path::{Path, PathBuf};

/// Копирует libmpv-2.dll рядом с исполняемым файлом, чтобы `cargo run`
/// и готовый бинарник находили библиотеку без ручной настройки PATH.
fn main() {
    println!("cargo:rerun-if-changed=runtime/libmpv-2.dll");
    println!("cargo:rerun-if-changed=build.rs");

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let source = manifest_dir.join("runtime").join("libmpv-2.dll");
    if !source.exists() {
        println!(
            "cargo:warning=runtime/libmpv-2.dll не найден — приложение сможет запуститься, но не сможет воспроизводить файлы"
        );
        return;
    }

    let Ok(out_dir) = env::var("OUT_DIR").map(PathBuf::from) else {
        return;
    };
    // OUT_DIR = <target>/<profile>/build/<pkg>-<hash>/out — поднимаемся до <target>/<profile>.
    let Some(profile_dir) = out_dir
        .ancestors()
        .find(|dir| dir.file_name().map(|n| n == "build").unwrap_or(false))
        .and_then(Path::parent)
    else {
        println!("cargo:warning=не удалось определить каталог профиля из OUT_DIR={}", out_dir.display());
        return;
    };

    let destination = profile_dir.join("libmpv-2.dll");
    copy_if_needed(&source, &destination);

    // Дублируем в runtime/ рядом с target/, если cargo запускают из IDE.
    if let Some(target_dir) = profile_dir.parent() {
        let runtime_dir = target_dir.join("runtime");
        if fs::create_dir_all(&runtime_dir).is_ok() {
            copy_if_needed(&source, &runtime_dir.join("libmpv-2.dll"));
        }
    }
}

fn copy_if_needed(source: &Path, destination: &Path) {
    let same = match (fs::metadata(source), fs::metadata(destination)) {
        (Ok(src), Ok(dst)) if src.len() == dst.len() => {
            match (fs::read(source), fs::read(destination)) {
                (Ok(a), Ok(b)) => a == b,
                _ => false,
            }
        }
        _ => false,
    };
    if same {
        return;
    }
    if let Err(err) = fs::copy(source, destination) {
        println!(
            "cargo:warning=не удалось скопировать libmpv-2.dll в {}: {err}",
            destination.display()
        );
    }
}
