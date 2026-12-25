//! Подготовка встроенных шаблонов для `webify-core`.
//!
//! CI кладёт готовые шаблоны в `core-rust/templates/` перед сборкой:
//!   * base_template.apk  — неподписанный APK Android-раннера;
//!   * runner-win.exe     — Windows-раннер (WebView2);
//!   * runner-linux       — Linux-раннер (WebKitGTK 4.1);
//!   * runner-macos       — macOS-раннер (WKWebView, universal);
//!   * default-icon.png   — иконка по умолчанию (необязательно, есть запасная).
//!
//! Если какого-то файла нет (например, при локальной `cargo check` без CI),
//! вместо него подставляется маленькая заглушка с сигнатурой
//! `WEBIFY_TEMPLATE_PLACEHOLDER`, чтобы сборка не падала, а `webify-core`
//! мог честно сообщить, что шаблон не встроен.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

const PLACEHOLDER_PREFIX: &str = "WEBIFY_TEMPLATE_PLACEHOLDER:";

struct TemplateSpec {
    name: &'static str,
    /// Может ли быть взят из репозитория, если в templates/ пусто.
    fallback: Option<&'static str>,
}

const SPECS: &[TemplateSpec] = &[
    TemplateSpec {
        name: "base_template.apk",
        fallback: None,
    },
    TemplateSpec {
        name: "runner-win.exe",
        fallback: None,
    },
    TemplateSpec {
        name: "runner-linux",
        fallback: None,
    },
    TemplateSpec {
        name: "runner-macos",
        fallback: None,
    },
    TemplateSpec {
        name: "default-icon.png",
        fallback: Some("assets/default-icon.png"),
    },
];

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let dest_dir = out_dir.join("templates");
    fs::create_dir_all(&dest_dir).expect("create OUT_DIR/templates");

    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=templates");
    println!("cargo:rerun-if-changed=assets/default-icon.png");

    let templates_dir = manifest_dir.join("templates");
    for spec in SPECS {
        let dest = dest_dir.join(spec.name);
        println!("cargo:rerun-if-changed=templates/{}", spec.name);

        let mut candidates: Vec<PathBuf> = vec![templates_dir.join(spec.name)];
        // CI (job build-rust-android-libs) может положить иконку и в
        // templates/, и отдельным именем default-icon.png.
        if spec.name == "default-icon.png" {
            candidates.push(templates_dir.join("icon.png"));
        }
        if let Some(fallback) = spec.fallback {
            candidates.push(manifest_dir.join(fallback));
        }

        let mut written = false;
        for candidate in &candidates {
            if let Ok(meta) = fs::metadata(candidate) {
                if meta.is_file() && meta.len() > 0 {
                    fs::copy(candidate, &dest).expect("copy template");
                    written = true;
                    break;
                }
            }
        }
        if !written {
            let placeholder = format!("{PLACEHOLDER_PREFIX}{}", spec.name);
            fs::write(&dest, placeholder.as_bytes()).expect("write placeholder template");
        }
    }
    println!("cargo:rustc-env=WEBIFY_TEMPLATES_DIR={}", dest_dir.display());
    let _ = Path::new(&manifest_dir);
}
