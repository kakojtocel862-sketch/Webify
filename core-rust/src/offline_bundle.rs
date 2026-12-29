//! Офлайн-сборка исходных Vite / Google AI Studio проектов без Node.js.
//!
//! TypeScript/JSX компилируется на Rust через `oxc`, локальный граф модулей
//! обходится и переписывается на абсолютные локальные пути, а npm-пакеты
//! заранее скачиваются с esm.sh (вместе со всеми транзитивными модулями) в
//! `www/__webify/npm/`. Tailwind CDN-скрипт тоже скачивается локально.
//!
//! Скачанные тела модулей и Tailwind кешируются на диске (`cache_dir`), так
//! что повторная сборка того же проекта не требует сети.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write as _;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use oxc::allocator::Allocator;
use oxc::ast::ast::{
    ExportAllDeclaration, ExportFromDeclaration, Expression, ImportDeclaration, ImportExpression,
};
use oxc::ast_visit::walk::{
    walk_export_all_declaration, walk_export_from_declaration, walk_import_declaration,
    walk_import_expression,
};
use oxc::ast_visit::Visit;
use oxc::codegen::Codegen;
use oxc::parser::Parser;
use oxc::semantic::SemanticBuilder;
use oxc::span::{SourceType, Span};
use oxc::transformer::{JsxOptions, TransformOptions, Transformer, TypeScriptOptions};
use sha2::{Digest, Sha256};

use crate::error::{Result, WebifyError};

const MAX_REMOTE_BYTES: u64 = 16 * 1024 * 1024;
const MAX_REMOTE_MODULES: usize = 600;
const ESM_TARGET: &str = "es2022";
const MAX_HTML_BYTES: usize = 32 * 1024 * 1024;

const ENV_SCRIPT: &str = concat!(
    "<script>",
    "globalThis.__WEBIFY_ENV__={MODE:\"production\",DEV:false,PROD:true,BASE_URL:\"/\",SSR:false};",
    "globalThis.__WEBIFY_HOT__=globalThis.__WEBIFY_HOT__||{data:{},accept(){},acceptExports(){},dispose(){},prune(){},on(){},off(){},send(){},invalidate(){}};",
    "globalThis.process=globalThis.process||{};",
    "globalThis.process.env=Object.assign({NODE_ENV:\"production\"},globalThis.process.env||{},globalThis.__WEBIFY_ENV__);",
    "</script>"
);

/// Результат офлайн-сборки: готовые файлы для `www/` и предупреждения.
#[derive(Debug, Clone)]
pub struct OfflineBundle {
    pub files: BTreeMap<String, Vec<u8>>,
    pub warnings: Vec<String>,
}

/// Собирает исходный Vite / Google AI Studio проект в статические файлы без npm.
///
/// `entry` — путь к `index.html` внутри `project` (обычно `index.html`).
pub fn build_offline_bundle(
    project: &BTreeMap<String, Vec<u8>>,
    entry: &str,
    cache_dir: Option<&Path>,
) -> Result<OfflineBundle> {
    let entry_key = if project.contains_key(entry) {
        entry.to_string()
    } else if project.contains_key("index.html") {
        "index.html".to_string()
    } else {
        return Err(WebifyError::source(
            "не найден index.html для офлайн-сборки исходного проекта",
        ));
    };

    let html_bytes = project
        .get(&entry_key)
        .ok_or_else(|| WebifyError::source("не найден index.html для офлайн-сборки"))?;
    if html_bytes.len() > MAX_HTML_BYTES {
        return Err(WebifyError::source("index.html слишком большой"));
    }
    let html = String::from_utf8_lossy(html_bytes).to_string();

    let entry_module = find_entry_module(&html, project).ok_or_else(|| {
        WebifyError::source(
            "в index.html не найден модульный скрипт исходников для офлайн-сборки",
        )
    })?;

    let deps = collect_dependencies(project);
    let tailwind = detect_tailwind(project, &html);

    let cache = match cache_dir {
        Some(dir) if !dir.as_os_str().is_empty() => dir.to_path_buf(),
        _ => default_cache_dir(),
    };

    let mut bundler = OfflineBundler {
        project,
        deps,
        output: BTreeMap::new(),
        cache_dir: cache,
        agent: http_agent(),
        remote_paths: HashMap::new(),
        local_done: HashMap::new(),
        local_pending: HashSet::new(),
        warnings: Vec::new(),
        remote_count: 0,
    };

    bundler.prepare_output(&entry_key);

    if let Some(major) = tailwind {
        let bytes = bundler.download_tailwind(major)?;
        bundler
            .output
            .insert("__webify/tailwind.js".to_string(), bytes);
    }

    let entry_out = bundler.process_local(&entry_module)?;
    let rewritten_html = rewrite_html(&html, &entry_module, &entry_out, tailwind.is_some())?;
    bundler
        .output
        .insert(entry_key, rewritten_html.into_bytes());

    // Убираем Tailwind-директивы из всех CSS-файлов: их обрабатывает
    // локально скачанный browser-скрипт Tailwind.
    let css_keys: Vec<String> = bundler
        .output
        .keys()
        .filter(|k| k.to_ascii_lowercase().ends_with(".css"))
        .cloned()
        .collect();
    for key in css_keys {
        if let Some(bytes) = bundler.output.get(&key) {
            let text = String::from_utf8_lossy(bytes);
            let patched = strip_tailwind_css(&text);
            bundler.output.insert(key, patched.into_bytes());
        }
    }

    Ok(OfflineBundle {
        files: bundler.output,
        warnings: bundler.warnings,
    })
}

fn default_cache_dir() -> PathBuf {
    std::env::temp_dir().join("webify-cache")
}

fn http_agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(30))
        .timeout_write(Duration::from_secs(15))
        .user_agent("Webify/0.1 (offline bundler)")
        .build()
}

struct OfflineBundler<'a> {
    project: &'a BTreeMap<String, Vec<u8>>,
    deps: BTreeMap<String, String>,
    output: BTreeMap<String, Vec<u8>>,
    cache_dir: PathBuf,
    agent: ureq::Agent,
    /// canonical remote URL -> локальный путь в `output`.
    remote_paths: HashMap<String, String>,
    local_done: HashMap<String, String>,
    local_pending: HashSet<String>,
    warnings: Vec<String>,
    remote_count: usize,
}

impl<'a> OfflineBundler<'a> {
    fn prepare_output(&mut self, entry_key: &str) {
        for (path, data) in self.project {
            if path == entry_key {
                continue;
            }
            let lower = path.to_ascii_lowercase();
            if lower.ends_with(".ts")
                || lower.ends_with(".tsx")
                || lower.ends_with(".jsx")
                || lower.ends_with(".mts")
                || lower.ends_with(".cts")
            {
                continue;
            }
            if lower == "package.json"
                || lower.ends_with("package-lock.json")
                || lower.ends_with("yarn.lock")
                || lower.ends_with("pnpm-lock.yaml")
                || lower.ends_with("bun.lockb")
            {
                continue;
            }
            self.output.insert(path.clone(), data.clone());
            // Содержимое `public/` в Vite раздаётся из корня.
            if let Some(rel) = path.strip_prefix("public/") {
                if !rel.is_empty() {
                    self.output.entry(rel.to_string()).or_insert_with(|| data.clone());
                }
            }
        }
    }

    // ---------------------------------------------------------------------
    // Локальные модули
    // ---------------------------------------------------------------------

    fn process_local(&mut self, src: &str) -> Result<String> {
        if let Some(path) = self.local_done.get(src) {
            return Ok(path.clone());
        }

        if !is_module_source(src) {
            let out_path = format!("{}.js", src);
            let data = self
                .project
                .get(src)
                .ok_or_else(|| WebifyError::source(format!("не найден файл «{src}»")))?;
            let code = self.wrap_non_module(src, data)?;
            self.output.insert(out_path.clone(), code.into_bytes());
            self.local_done.insert(src.to_string(), out_path.clone());
            return Ok(out_path);
        }

        let out_path = local_module_output_path(src);
        if self.local_pending.contains(src) {
            return Ok(out_path);
        }
        self.local_pending.insert(src.to_string());
        // Заглушка на случай циклических импортов.
        self.output
            .entry(out_path.clone())
            .or_insert_with(|| b"export {};".to_vec());

        let result = self.process_local_module(src, &out_path);
        self.local_pending.remove(src);
        result?;
        self.local_done.insert(src.to_string(), out_path.clone());
        Ok(out_path)
    }

    fn process_local_module(&mut self, src: &str, out_path: &str) -> Result<()> {
        let bytes = self
            .project
            .get(src)
            .ok_or_else(|| WebifyError::source(format!("не найден модуль «{src}»")))?;
        let source = String::from_utf8_lossy(bytes);
        let transformed = transpile_module(&source, src)?;
        let rewritten = self.rewrite_local_imports(&transformed, src)?;
        self.output.insert(out_path.to_string(), rewritten.into_bytes());
        Ok(())
    }

    fn rewrite_local_imports(&mut self, code: &str, importer: &str) -> Result<String> {
        let spans = collect_specifier_spans(code, importer)?;
        let mut replacements = Vec::with_capacity(spans.len());
        for spec in spans {
            let new_spec = self.resolve_local_specifier(&spec.value, importer)?;
            replacements.push((spec.start, spec.end, json_string(&new_spec)));
        }
        Ok(apply_replacements(code, replacements))
    }

    fn resolve_local_specifier(&mut self, spec: &str, importer: &str) -> Result<String> {
        if is_external_untouched(spec) {
            return Ok(spec.to_string());
        }
        if spec.starts_with("http://") || spec.starts_with("https://") {
            let local = self.fetch_remote_url(spec)?;
            return Ok(format!("/{local}"));
        }

        let raw_lower = spec.to_ascii_lowercase();
        let is_raw = raw_lower.contains("?raw") || raw_lower.contains("&raw");

        // Vite-алиас `@` → `/src`, `~` → `/src`.
        let normalized_spec = if let Some(rest) = spec.strip_prefix("@/") {
            format!("/src/{rest}")
        } else if let Some(rest) = spec.strip_prefix("~/") {
            format!("/src/{rest}")
        } else {
            spec.to_string()
        };
        let (clean, _query) = split_spec_query(&normalized_spec);
        let is_local = clean.starts_with('/') || clean.starts_with('.') || clean.starts_with("@/");
        if !is_local {
            return self.resolve_package_specifier(spec);
        }

        let resolved = self
            .resolve_local_file(clean, importer)
            .ok_or_else(|| {
                WebifyError::source(format!(
                    "не найден модуль «{spec}» (импорт из /{importer})"
                ))
            })?;

        if is_raw {
            let out_path = format!("{}.raw.js", resolved);
            if !self.output.contains_key(&out_path) {
                let text = String::from_utf8_lossy(
                    self.project.get(&resolved).map(Vec::as_slice).unwrap_or(&[]),
                );
                let code = format!("export default {};", json_string(&text));
                self.output.insert(out_path.clone(), code.into_bytes());
            }
            return Ok(format!("/{out_path}"));
        }

        let out_path = self.process_local(&resolved)?;
        Ok(format!("/{out_path}"))
    }

    fn resolve_local_file(&self, clean: &str, importer: &str) -> Option<String> {
        let mut bases: Vec<String> = Vec::new();
        if clean.starts_with('/') {
            if let Some(base) = normalize_rel_path(clean.trim_start_matches('/')) {
                bases.push(base);
            } else {
                return None;
            }
        } else {
            let dir = importer.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
            let joined = if dir.is_empty() {
                clean.to_string()
            } else {
                format!("{dir}/{clean}")
            };
            if let Some(base) = normalize_rel_path(&joined) {
                bases.push(base);
            } else {
                return None;
            }
        }

        // Для абсолютных путей Vite также отдаёт файлы из `public/`.
        let mut extra_public = Vec::new();
        if clean.starts_with('/') {
            for base in &bases {
                if let Some(p) = normalize_rel_path(&format!("public/{base}")) {
                    extra_public.push(p);
                }
            }
        }

        for base in bases.into_iter().chain(extra_public) {
            if let Some(found) = self.try_resolve_base(&base) {
                return Some(found);
            }
        }
        None
    }

    fn try_resolve_base(&self, base: &str) -> Option<String> {
        if base.is_empty() {
            return None;
        }
        if self.project.contains_key(base) {
            return Some(base.to_string());
        }
        for ext in [".tsx", ".ts", ".jsx", ".js", ".mjs", ".cjs", ".json", ".css"] {
            let cand = format!("{base}{ext}");
            if self.project.contains_key(&cand) {
                return Some(cand);
            }
        }
        for name in [
            "index.tsx",
            "index.ts",
            "index.jsx",
            "index.js",
            "index.mjs",
            "index.cjs",
            "index.json",
        ] {
            let cand = format!("{base}/{name}");
            if self.project.contains_key(&cand) {
                return Some(cand);
            }
        }
        // TypeScript ESM: импорт `./App.js` может указывать на `App.ts(x)`.
        if base.ends_with(".js") {
            let stem = &base[..base.len() - 3];
            for ext in [".ts", ".tsx", ".jsx"] {
                let cand = format!("{stem}{ext}");
                if self.project.contains_key(&cand) {
                    return Some(cand);
                }
            }
        } else if base.ends_with(".mjs") {
            let stem = &base[..base.len() - 4];
            let cand = format!("{stem}.mts");
            if self.project.contains_key(&cand) {
                return Some(cand);
            }
        } else if base.ends_with(".cjs") {
            let stem = &base[..base.len() - 4];
            let cand = format!("{stem}.cts");
            if self.project.contains_key(&cand) {
                return Some(cand);
            }
        }
        None
    }

    fn wrap_non_module(&self, src: &str, data: &[u8]) -> Result<String> {
        let lower = src.to_ascii_lowercase();
        if lower.ends_with(".css") {
            let css = String::from_utf8_lossy(data);
            let cleaned = strip_tailwind_css(&css);
            self.output_css_needed(src, cleaned.as_bytes());
            let href = format!("/{}", src);
            let code = format!(
                "if(typeof document!=='undefined'){{var s=document.createElement('link');s.rel='stylesheet';s.href={};s.setAttribute('data-webify-source','1');document.head.appendChild(s);}}export default {{}};",
                json_string(&href)
            );
            return Ok(code);
        }
        if lower.ends_with(".json") {
            let value: serde_json::Value = serde_json::from_slice(data).map_err(|err| {
                WebifyError::source(format!("некорректный JSON в «{src}»: {err}"))
            })?;
            return Ok(format!("export default {};", value));
        }
        // Ассеты и прочие файлы: экспортируем URL на скопированный файл.
        let url = format!("/{}", src);
        Ok(format!("export default {};", json_string(&url)))
    }

    fn output_css_needed(&self, _src: &str, _data: &[u8]) {
        // CSS-файл уже скопирован в `prepare_output`; финальная очистка
        // Tailwind-директив выполняется для всех CSS в конце сборки.
    }

    // ---------------------------------------------------------------------
    // Пакеты и esm.sh
    // ---------------------------------------------------------------------

    fn resolve_package_specifier(&mut self, spec: &str) -> Result<String> {
        if spec.starts_with('\0') || spec.starts_with('#') || spec.starts_with("node:") {
            return Err(WebifyError::source(format!(
                "неподдерживаемый импорт «{spec}»"
            )));
        }
        let url = package_to_esm_url(spec, &self.deps)?;
        let local = self.fetch_remote_url(&url)?;
        Ok(format!("/{local}"))
    }

    fn canonicalize_remote_url(&self, raw: &str) -> String {
        let Ok(mut parsed) = url::Url::parse(raw) else {
            return raw.to_string();
        };
        parsed.set_fragment(None);
        if parsed.host_str() != Some("esm.sh") {
            return parsed.to_string();
        }
        let path = parsed.path().to_string();
        let segments: Vec<&str> = path
            .trim_start_matches('/')
            .split('/')
            .filter(|s| !s.is_empty())
            .collect();
        if segments.is_empty() {
            return parsed.to_string();
        }
        let (name, rest_idx) = match esm_package_from_segments(&segments) {
            Some(v) => v,
            None => return parsed.to_string(),
        };
        let rest = &segments[rest_idx..];
        let is_internal = rest.iter().any(|s| s.starts_with("es20"))
            || rest
                .last()
                .map(|s| {
                    let l = s.to_ascii_lowercase();
                    l.ends_with(".mjs") || l.ends_with(".js") || l.ends_with(".css")
                })
                .unwrap_or(false);
        if is_internal {
            return parsed.to_string();
        }
        let Some(pin) = self.deps.get(&name).and_then(|v| pin_version(v)) else {
            return parsed.to_string();
        };
        let sub = if rest.is_empty() {
            String::new()
        } else {
            format!("/{}", rest.join("/"))
        };
        let q = parsed.query().unwrap_or("");
        let query = if q.is_empty() {
            format!("target={ESM_TARGET}")
        } else if q.contains("target=") {
            q.to_string()
        } else {
            format!("{q}&target={ESM_TARGET}")
        };
        format!("https://esm.sh/{name}@{pin}{sub}?{query}")
    }

    fn fetch_remote_url(&mut self, url: &str) -> Result<String> {
        let canonical = self.canonicalize_remote_url(url);
        if let Some(path) = self.remote_paths.get(&canonical) {
            return Ok(path.clone());
        }
        if self.remote_count >= MAX_REMOTE_MODULES {
            return Err(WebifyError::source(format!(
                "слишком много npm-модулей для офлайн-сборки (лимит {MAX_REMOTE_MODULES}); последний: {canonical}"
            )));
        }
        self.remote_count += 1;
        let local_path = format!("__webify/npm/{}.js", short_hash(&canonical, 20));
        self.remote_paths
            .insert(canonical.clone(), local_path.clone());
        self.output
            .insert(local_path.clone(), b"export {};".to_vec());

        self.fetch_remote_inner(&canonical, &local_path)?;
        Ok(local_path)
    }

    fn fetch_remote_inner(&mut self, url: &str, local_path: &str) -> Result<()> {
        let (body, content_type) = self.load_remote_bytes(url)?;
        let ct = content_type.to_ascii_lowercase();
        let url_path = url::Url::parse(url)
            .map(|u| u.path().to_ascii_lowercase())
            .unwrap_or_default();

        let is_css = ct.contains("text/css")
            || (url_path.ends_with(".css")
                && !ct.contains("javascript")
                && !ct.contains("ecmascript"));
        if is_css {
            let css = strip_tailwind_css(&String::from_utf8_lossy(&body));
            let code = format!(
                "if(typeof document!=='undefined'){{var s=document.createElement('style');s.setAttribute('data-webify-source','1');s.textContent={};document.head.appendChild(s);}}export default {{}};",
                json_string(&css)
            );
            self.output.insert(local_path.to_string(), code.into_bytes());
            return Ok(());
        }

        if ct.contains("application/json") || ct.contains("+json") {
            let value: serde_json::Value = serde_json::from_slice(&body).map_err(|err| {
                WebifyError::source(format!("некорректный JSON от {url}: {err}"))
            })?;
            let code = format!("export default {};", value);
            self.output.insert(local_path.to_string(), code.into_bytes());
            return Ok(());
        }

        let text = String::from_utf8_lossy(&body);
        let rewritten = self.rewrite_remote_imports(&text, url)?;
        self.output
            .insert(local_path.to_string(), rewritten.into_bytes());
        Ok(())
    }

    fn rewrite_remote_imports(&mut self, code: &str, base_url: &str) -> Result<String> {
        let spans = collect_specifier_spans(code, "__webify_remote.mjs").map_err(|err| {
            WebifyError::source(format!(
                "не удалось разобрать модуль с esm.sh ({base_url}): {err}"
            ))
        })?;
        let mut replacements = Vec::with_capacity(spans.len());
        for spec in spans {
            let new_spec = self.resolve_remote_specifier(&spec.value, base_url)?;
            replacements.push((spec.start, spec.end, json_string(&new_spec)));
        }
        Ok(apply_replacements(code, replacements))
    }

    fn resolve_remote_specifier(&mut self, spec: &str, base_url: &str) -> Result<String> {
        if is_external_untouched(spec) {
            return Ok(spec.to_string());
        }
        if spec.starts_with("http://") || spec.starts_with("https://") {
            let local = self.fetch_remote_url(spec)?;
            return Ok(format!("/{local}"));
        }
        if spec.starts_with('/') || spec.starts_with("./") || spec.starts_with("../") {
            let base = url::Url::parse(base_url)
                .map_err(|err| WebifyError::source(format!("некорректный URL {base_url}: {err}")))?;
            let joined = base
                .join(spec)
                .map_err(|err| WebifyError::source(format!("некорректный импорт «{spec}»: {err}")))?;
            let local = self.fetch_remote_url(joined.as_str())?;
            return Ok(format!("/{local}"));
        }
        if spec.starts_with("node:") {
            return Err(WebifyError::source(format!(
                "модуль из esm.sh импортирует встроенный модуль Node.js «{spec}» — он не работает в WebView"
            )));
        }
        let url = package_to_esm_url(spec, &self.deps)?;
        let local = self.fetch_remote_url(&url)?;
        Ok(format!("/{local}"))
    }

    fn load_remote_bytes(&mut self, url: &str) -> Result<(Vec<u8>, String)> {
        let key = short_hash(url, 32);
        let body_name = format!("{key}.body");
        let type_name = format!("{key}.type");
        if let Some(body) = self.read_cache("npm", &body_name) {
            let ct = self
                .read_cache("npm", &type_name)
                .map(|b| String::from_utf8_lossy(&b).to_string())
                .unwrap_or_else(|| "application/javascript".to_string());
            return Ok((body, ct));
        }

        let (body, ct) = http_get_bytes(&self.agent, url)?;
        if self.write_cache("npm", &body_name, &body).is_err() {
            self.warnings.push(format!(
                "не удалось сохранить скачанный модуль в кеш: {url}"
            ));
        }
        let _ = self.write_cache("npm", &type_name, ct.as_bytes());
        Ok((body, ct))
    }

    // ---------------------------------------------------------------------
    // Tailwind и кеш
    // ---------------------------------------------------------------------

    fn download_tailwind(&mut self, major: u32) -> Result<Vec<u8>> {
        let (name, url) = if major >= 4 {
            (
                "tailwind-v4.js",
                "https://cdn.jsdelivr.net/npm/@tailwindcss/browser@4/dist/index.global.js",
            )
        } else {
            ("tailwind-v3.js", "https://cdn.tailwindcss.com/3.4.17")
        };
        if let Some(bytes) = self.read_cache("tailwind", name) {
            return Ok(bytes);
        }
        let (body, _ct) = http_get_bytes(&self.agent, url)?;
        if self.write_cache("tailwind", name, &body).is_err() {
            self.warnings
                .push("не удалось сохранить Tailwind в кеш".to_string());
        }
        Ok(body)
    }

    fn read_cache(&self, sub: &str, name: &str) -> Option<Vec<u8>> {
        let path = self.cache_dir.join(sub).join(name);
        let data = std::fs::read(path).ok()?;
        if data.is_empty() {
            None
        } else {
            Some(data)
        }
    }

    fn write_cache(&self, sub: &str, name: &str, data: &[u8]) -> std::io::Result<()> {
        let dir = self.cache_dir.join(sub);
        std::fs::create_dir_all(&dir)?;
        let target = dir.join(name);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let tmp = dir.join(format!(".{name}.{}-{nanos}.tmp", std::process::id()));
        std::fs::write(&tmp, data)?;
        match std::fs::rename(&tmp, &target) {
            Ok(()) => Ok(()),
            Err(err) => {
                let _ = std::fs::remove_file(&tmp);
                Err(err)
            }
        }
    }
}

// ---------------------------------------------------------------------------
// HTTP
// ---------------------------------------------------------------------------

fn http_get_bytes(agent: &ureq::Agent, url: &str) -> Result<(Vec<u8>, String)> {
    let parsed = url::Url::parse(url)
        .map_err(|_| WebifyError::source(format!("некорректная ссылка «{url}»")))?;
    match parsed.scheme() {
        "http" | "https" => {}
        _ => {
            return Err(WebifyError::source(format!(
                "поддерживаются только http(s)-ссылки: {url}"
            )))
        }
    }
    let response = agent.get(url).call().map_err(|err| match err {
        ureq::Error::Status(code, _) => {
            WebifyError::source(format!("сервер ответил HTTP {code} для {url}"))
        }
        ureq::Error::Transport(transport) => {
            WebifyError::source(format!("ошибка сети при загрузке {url}: {transport}"))
        }
    })?;
    let content_type = response
        .header("Content-Type")
        .unwrap_or("application/octet-stream")
        .to_string();
    let mut body = Vec::new();
    response
        .into_reader()
        .take(MAX_REMOTE_BYTES + 1)
        .read_to_end(&mut body)
        .map_err(|err| WebifyError::source(format!("не удалось прочитать ответ {url}: {err}")))?;
    if body.len() as u64 > MAX_REMOTE_BYTES {
        return Err(WebifyError::source(format!(
            "ответ {url} больше {} МБ",
            MAX_REMOTE_BYTES / 1024 / 1024
        )));
    }
    Ok((body, content_type))
}

// ---------------------------------------------------------------------------
// Компиляция TypeScript / JSX через oxc
// ---------------------------------------------------------------------------

fn transpile_module(source: &str, path: &str) -> Result<String> {
    let allocator = Allocator::default();
    let mut source_type = SourceType::from_path(path).unwrap_or_else(|_| SourceType::tsx());
    if matches!(file_ext(path).as_str(), "js" | "jsx") {
        source_type = source_type.with_jsx(true);
    }
    let parsed = Parser::new(&allocator, source, source_type).parse();
    if parsed.fatal_error || parsed.diagnostics.has_errors() {
        return Err(WebifyError::source(format!(
            "ошибка компиляции /{path}: {}",
            format_diagnostics(&parsed.diagnostics)
        )));
    }
    let mut program = parsed.program;

    let semantic_return = SemanticBuilder::new_compiler()
        .with_excess_capacity(2.0)
        .with_enum_eval(true)
        .build(&program);
    if semantic_return.diagnostics.has_errors() {
        return Err(WebifyError::source(format!(
            "ошибка разбора /{path}: {}",
            format_diagnostics(&semantic_return.diagnostics)
        )));
    }
    let scoping = semantic_return.semantic.into_scoping();

    let options = TransformOptions {
        jsx: JsxOptions::enable(),
        typescript: TypeScriptOptions::default(),
        ..TransformOptions::default()
    };
    let transformed = Transformer::new(&allocator, Path::new(path), &options)
        .build_with_scoping(scoping, &mut program);
    if transformed.diagnostics.has_errors() {
        return Err(WebifyError::source(format!(
            "ошибка трансформации /{path}: {}",
            format_diagnostics(&transformed.diagnostics)
        )));
    }
    let code = Codegen::new()
        .with_scoping(Some(transformed.scoping))
        .build(&program)
        .code;

    Ok(rewrite_runtime_meta(&code))
}

fn rewrite_runtime_meta(code: &str) -> String {
    code.replace("import.meta.env", "globalThis.__WEBIFY_ENV__")
        .replace("import.meta.hot", "globalThis.__WEBIFY_HOT__")
}

fn format_diagnostics(diagnostics: &oxc::diagnostics::Diagnostics) -> String {
    let messages: Vec<String> = diagnostics
        .errors()
        .map(|d| d.message.to_string())
        .collect();
    if messages.is_empty() {
        "неизвестная ошибка".to_string()
    } else {
        messages.join("; ")
    }
}

// ---------------------------------------------------------------------------
// Поиск import/export-спецификаторов в AST
// ---------------------------------------------------------------------------

struct SpecifierSpan {
    start: u32,
    end: u32,
    value: String,
}

struct SpecCollector {
    items: Vec<SpecifierSpan>,
}

impl SpecCollector {
    fn push(&mut self, span: Span, value: &str) {
        self.items.push(SpecifierSpan {
            start: span.start,
            end: span.end,
            value: value.to_string(),
        });
    }
}

impl<'a> Visit<'a> for SpecCollector {
    fn visit_import_declaration(&mut self, it: &ImportDeclaration<'a>) {
        if let Some(value) = it.source.value.as_str() {
            self.push(it.source.span, value);
        }
        walk_import_declaration(self, it);
    }

    fn visit_export_from_declaration(&mut self, it: &ExportFromDeclaration<'a>) {
        if let Some(value) = it.source.value.as_str() {
            self.push(it.source.span, value);
        }
        walk_export_from_declaration(self, it);
    }

    fn visit_export_all_declaration(&mut self, it: &ExportAllDeclaration<'a>) {
        if let Some(value) = it.source.value.as_str() {
            self.push(it.source.span, value);
        }
        walk_export_all_declaration(self, it);
    }

    fn visit_import_expression(&mut self, it: &ImportExpression<'a>) {
        if let Expression::StringLiteral(lit) = &it.source {
            if let Some(value) = lit.value.as_str() {
                self.push(lit.span, value);
            }
        }
        walk_import_expression(self, it);
    }
}

fn collect_specifier_spans(code: &str, path_hint: &str) -> Result<Vec<SpecifierSpan>> {
    let allocator = Allocator::default();
    let _ = path_hint;
    let parsed = Parser::new(&allocator, code, SourceType::mjs()).parse();
    if parsed.fatal_error || parsed.diagnostics.has_errors() {
        return Err(WebifyError::source(format!(
            "не удалось разобрать JavaScript: {}",
            format_diagnostics(&parsed.diagnostics)
        )));
    }
    let mut collector = SpecCollector { items: Vec::new() };
    collector.visit_program(&parsed.program);
    let mut items = collector.items;
    items.sort_by_key(|item| item.start);
    items.dedup_by_key(|item| (item.start, item.end));
    Ok(items)
}

fn apply_replacements(code: &str, mut replacements: Vec<(u32, u32, String)>) -> String {
    replacements.sort_by(|a, b| b.0.cmp(&a.0));
    let mut out = code.to_string();
    for (start, end, text) in replacements {
        let s = start as usize;
        let e = end as usize;
        if s <= e && e <= out.len() && out.is_char_boundary(s) && out.is_char_boundary(e) {
            out.replace_range(s..e, &text);
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Разбор путей, пакетов, HTML и CSS
// ---------------------------------------------------------------------------

fn collect_dependencies(project: &BTreeMap<String, Vec<u8>>) -> BTreeMap<String, String> {
    let mut deps = BTreeMap::new();
    let Some(raw) = project.get("package.json") else {
        return deps;
    };
    let Ok(pkg) = serde_json::from_slice::<serde_json::Value>(raw) else {
        return deps;
    };
    for section in ["dependencies", "devDependencies", "peerDependencies"] {
        if let Some(obj) = pkg.get(section).and_then(|v| v.as_object()) {
            for (name, version) in obj {
                if let Some(ver) = version.as_str() {
                    deps.entry(name.clone()).or_insert_with(|| ver.to_string());
                }
            }
        }
    }
    deps
}

fn pin_version(version: &str) -> Option<String> {
    let trimmed = version.trim();
    if trimmed.is_empty()
        || trimmed == "*"
        || trimmed == "latest"
        || trimmed.starts_with("workspace:")
        || trimmed.starts_with("file:")
        || trimmed.starts_with("link:")
        || trimmed.starts_with("git")
        || trimmed.contains("://")
    {
        return None;
    }
    let chars: Vec<char> = trimmed.chars().collect();
    for start in 0..chars.len() {
        if chars[start].is_ascii_digit() {
            let mut end = start;
            while end < chars.len() && (chars[end].is_ascii_digit() || chars[end] == '.') {
                end += 1;
            }
            if end > start {
                let mut value: String = chars[start..end].iter().collect();
                while value.ends_with('.') {
                    value.pop();
                }
                if !value.is_empty() {
                    return Some(value);
                }
            }
        }
    }
    None
}

fn split_spec_query(spec: &str) -> (&str, &str) {
    let idx = spec
        .find(|c| c == '?' || c == '#')
        .unwrap_or(spec.len());
    (&spec[..idx], &spec[idx..])
}

fn split_package_name(spec: &str) -> (String, String) {
    let path = spec.split(['?', '#']).next().unwrap_or(spec);
    let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
    if parts.is_empty() {
        return (String::new(), String::new());
    }
    if let Some(first) = parts.first().filter(|p| p.starts_with('@')) {
        if parts.len() >= 2 {
            let name = format!("{}/{}", first, parts[1]);
            let sub = if parts.len() > 2 {
                format!("/{}", parts[2..].join("/"))
            } else {
                String::new()
            };
            return (name, sub);
        }
        return (first.to_string(), String::new());
    }
    let name = parts[0].to_string();
    let sub = if parts.len() > 1 {
        format!("/{}", parts[1..].join("/"))
    } else {
        String::new()
    };
    (name, sub)
}

fn package_to_esm_url(spec: &str, deps: &BTreeMap<String, String>) -> Result<String> {
    let (clean, tail) = split_spec_query(spec);
    let (name, sub) = split_package_name(clean);
    if name.is_empty() {
        return Err(WebifyError::source(format!(
            "некорректное имя npm-пакета «{spec}»"
        )));
    }
    let pin = deps
        .get(&name)
        .and_then(|v| pin_version(v))
        .map(|v| format!("@{v}"))
        .unwrap_or_default();
    let query_raw = tail.trim_start_matches('?').trim_start_matches('#');
    let query = if query_raw.is_empty() {
        format!("target={ESM_TARGET}")
    } else if query_raw.contains("target=") {
        query_raw.to_string()
    } else {
        format!("{query_raw}&target={ESM_TARGET}")
    };
    Ok(format!("https://esm.sh/{name}{pin}{sub}?{query}"))
}

/// Разбирает путь esm.sh (`/react@19.0.0/es2022/react.mjs`,
/// `/@scope/pkg@1.0.0`, `/react-dom@19.0.0/client`) и возвращает имя пакета
/// и индекс первого сегмента после имени.
fn esm_package_from_segments(segments: &[&str]) -> Option<(String, usize)> {
    let first = *segments.first()?;
    if first.starts_with('@') {
        let second = *segments.get(1)?;
        let second_name = second.split_once('@').map(|(n, _)| n).unwrap_or(second);
        Some((format!("{first}/{second_name}"), 2))
    } else {
        let name = first.split_once('@').map(|(n, _)| n).unwrap_or(first);
        Some((name.to_string(), 1))
    }
}

fn normalize_rel_path(raw: &str) -> Option<String> {
    let mut parts: Vec<&str> = Vec::new();
    for seg in raw.split('/') {
        if seg.is_empty() || seg == "." {
            continue;
        }
        if seg == ".." {
            parts.pop()?;
            continue;
        }
        parts.push(seg);
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join("/"))
    }
}

fn file_ext(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);
    match name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() => ext.to_ascii_lowercase(),
        _ => String::new(),
    }
}

fn is_module_source(path: &str) -> bool {
    matches!(
        file_ext(path).as_str(),
        "ts" | "tsx" | "jsx" | "js" | "mjs" | "cjs" | "mts" | "cts"
    )
}

fn local_module_output_path(path: &str) -> String {
    let split = path.rsplit_once('/');
    let (dir, file) = match split {
        Some((d, f)) => (Some(d), f),
        None => (None, path),
    };
    let new_file = match file.rsplit_once('.') {
        Some((stem, ext)) => {
            let lower = ext.to_ascii_lowercase();
            match lower.as_str() {
                "tsx" | "ts" | "jsx" => format!("{stem}.js"),
                "mts" => format!("{stem}.mjs"),
                "cts" => format!("{stem}.cjs"),
                _ => file.to_string(),
            }
        }
        None => file.to_string(),
    };
    match dir {
        Some(d) => format!("{d}/{new_file}"),
        None => new_file,
    }
}

fn is_external_untouched(spec: &str) -> bool {
    let lower = spec.to_ascii_lowercase();
    lower.starts_with("data:") || lower.starts_with("blob:")
}

fn json_string(value: &str) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| "\"\"".to_string())
}

fn short_hash(input: &str, hex_len: usize) -> String {
    let digest = Sha256::digest(input.as_bytes());
    let mut out = String::with_capacity(hex_len);
    for byte in digest.iter() {
        let _ = write!(&mut out, "{byte:02x}");
        if out.len() >= hex_len {
            break;
        }
    }
    out.truncate(hex_len);
    out
}

// ---------------------------------------------------------------------------
// HTML
// ---------------------------------------------------------------------------

struct ScriptTag {
    start: usize,
    end: usize,
    norm_src: Option<String>,
    is_entry: bool,
    is_tailwind: bool,
}

fn normalized_script_src(raw: &str) -> Option<String> {
    let trimmed = raw.trim().trim_matches(|c| c == '"' || c == '\'');
    let without_query = trimmed
        .split(['?', '#'])
        .next()
        .unwrap_or(trimmed)
        .trim();
    let clean = without_query
        .strip_prefix("./")
        .unwrap_or(without_query)
        .trim_start_matches('/');
    if clean.is_empty() {
        None
    } else {
        Some(clean.to_string())
    }
}

fn find_attr_range(tag: &str, name: &str) -> Option<(usize, usize)> {
    let lower = tag.to_ascii_lowercase();
    let bytes = lower.as_bytes();
    let needle = name.to_ascii_lowercase();
    let nlen = needle.len();
    let mut from = 0usize;
    while let Some(rel) = lower[from..].find(&needle) {
        let idx = from + rel;
        let before_ok = idx == 0
            || matches!(
                bytes[idx - 1],
                b' ' | b'\t' | b'\n' | b'\r' | b'<' | b'/'
            );
        let after_idx = idx + nlen;
        let after_ok = after_idx < bytes.len()
            && !(bytes[after_idx].is_ascii_alphanumeric()
                || bytes[after_idx] == b'_'
                || bytes[after_idx] == b'-');
        from = idx + nlen;
        if !before_ok || !after_ok {
            continue;
        }
        let rest = &tag[after_idx..];
        let trimmed = rest.trim_start();
        if !trimmed.starts_with('=') {
            continue;
        }
        let after_eq = trimmed[1..].trim_start();
        let value_offset = tag.len() - after_eq.len();
        if let Some(quote) = after_eq.chars().next().filter(|c| *c == '"' || *c == '\'') {
            let start = value_offset + quote.len_utf8();
            let inner = &tag[start..];
            let end = inner.find(quote).map(|i| start + i).unwrap_or(tag.len());
            return Some((start, end));
        }
        let end = after_eq
            .find(|c: char| c.is_whitespace() || c == '>')
            .map(|i| value_offset + i)
            .unwrap_or(tag.len());
        return Some((value_offset, end));
    }
    None
}

fn attr_value(tag: &str, name: &str) -> Option<String> {
    let (start, end) = find_attr_range(tag, name)?;
    Some(tag[start..end].to_string())
}

fn replace_attr_value(tag: &str, name: &str, value: &str) -> String {
    if let Some((start, end)) = find_attr_range(tag, name) {
        let mut out = tag.to_string();
        out.replace_range(start..end, value);
        out
    } else {
        tag.to_string()
    }
}

fn scan_script_tags(html: &str) -> Vec<ScriptTag> {
    let lower = html.to_ascii_lowercase();
    let mut tags = Vec::new();
    let mut from = 0usize;
    while let Some(rel) = lower[from..].find("<script") {
        let start = from + rel;
        let Some(end_rel) = lower[start..].find('>') else {
            break;
        };
        let end = start + end_rel + 1;
        from = end;
        let tag = &html[start..end];
        let src = attr_value(tag, "src");
        let norm_src = src.as_deref().and_then(normalized_script_src);
        let is_tailwind = src
            .as_deref()
            .map(|s| {
                let l = s.to_ascii_lowercase();
                l.contains("tailwindcss")
            })
            .unwrap_or(false);
        tags.push(ScriptTag {
            start,
            end,
            norm_src,
            is_entry: false,
            is_tailwind,
        });
    }
    tags
}

fn find_entry_module(html: &str, project: &BTreeMap<String, Vec<u8>>) -> Option<String> {
    for tag in scan_script_tags(html) {
        let Some(norm) = tag.norm_src else {
            continue;
        };
        if project.contains_key(&norm) && is_module_source(&norm) {
            return Some(norm);
        }
    }
    None
}

fn rewrite_html(
    html: &str,
    entry_module: &str,
    entry_out: &str,
    tailwind: bool,
) -> Result<String> {
    let mut tags = scan_script_tags(html);
    let Some(entry_idx) = tags
        .iter()
        .position(|tag| tag.norm_src.as_deref() == Some(entry_module))
    else {
        return Err(WebifyError::source(
            "в index.html не найден модульный скрипт исходников для офлайн-сборки",
        ));
    };
    tags[entry_idx].is_entry = true;
    let entry_start = tags[entry_idx].start;
    let has_tailwind_before = tags
        .iter()
        .any(|tag| tag.is_tailwind && tag.start < entry_start);

    let mut out = String::with_capacity(html.len() + 1024);
    let mut cursor = 0usize;
    for tag in &tags {
        if tag.is_entry {
            out.push_str(&html[cursor..tag.start]);
            out.push_str(ENV_SCRIPT);
            if tailwind && !has_tailwind_before {
                out.push_str("<script src=\"/__webify/tailwind.js\"></script>");
            }
            let original = &html[tag.start..tag.end];
            let rewritten = replace_attr_value(original, "src", &format!("/{entry_out}"));
            out.push_str(&rewritten);
            cursor = tag.end;
        } else if tag.is_tailwind && tailwind {
            out.push_str(&html[cursor..tag.start]);
            if tag.start < entry_start {
                let original = &html[tag.start..tag.end];
                let rewritten = replace_attr_value(original, "src", "/__webify/tailwind.js");
                out.push_str(&rewritten);
            }
            // Скрипт Tailwind после точки входа пропускаем: локальный уже
            // подключён перед модулем.
            cursor = tag.end;
        }
    }
    out.push_str(&html[cursor..]);
    Ok(out)
}

// ---------------------------------------------------------------------------
// Tailwind
// ---------------------------------------------------------------------------

fn detect_tailwind(project: &BTreeMap<String, Vec<u8>>, html: &str) -> Option<u32> {
    if let Some(pkg_raw) = project.get("package.json") {
        if let Ok(pkg) = serde_json::from_slice::<serde_json::Value>(pkg_raw) {
            for section in ["dependencies", "devDependencies"] {
                if let Some(version) = pkg
                    .get(section)
                    .and_then(|v| v.as_object())
                    .and_then(|deps| deps.get("tailwindcss"))
                    .and_then(|v| v.as_str())
                {
                    let trimmed = version.trim_start_matches(['^', '~', 'v', ' ']);
                    return Some(if trimmed.starts_with('4') { 4 } else { 3 });
                }
            }
        }
    }

    let mut found_v4 = false;
    let mut found_v3 = false;
    for (path, data) in project {
        let lower = path.to_ascii_lowercase();
        if !(lower.ends_with(".css")
            || lower.ends_with(".html")
            || lower.ends_with(".htm")
            || lower.ends_with(".ts")
            || lower.ends_with(".tsx")
            || lower.ends_with(".js")
            || lower.ends_with(".jsx"))
        {
            continue;
        }
        let text = String::from_utf8_lossy(data);
        let text_lower = text.to_ascii_lowercase();
        if text_lower.contains("@import \"tailwindcss")
            || text_lower.contains("@import 'tailwindcss")
            || text_lower.contains("@import url(\"tailwindcss")
            || text_lower.contains("@import url('tailwindcss")
        {
            found_v4 = true;
        }
        if text_lower.contains("@tailwind base")
            || text_lower.contains("@tailwind components")
            || text_lower.contains("@tailwind utilities")
        {
            found_v3 = true;
        }
    }
    if found_v4 {
        return Some(4);
    }
    if found_v3 {
        return Some(3);
    }

    let html_lower = html.to_ascii_lowercase();
    if html_lower.contains("@tailwindcss/browser") {
        return Some(4);
    }
    if html_lower.contains("cdn.tailwindcss.com") {
        return Some(3);
    }
    None
}

fn strip_tailwind_css(css: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let lower = css.to_ascii_lowercase();
    let mut cursor = 0usize;
    while cursor < css.len() {
        let rest = &lower[cursor..];
        let next_at = rest.find('@').map(|i| cursor + i);
        let Some(at) = next_at else {
            out.push_str(&css[cursor..]);
            break;
        };
        out.push_str(&css[cursor..at]);
        let after = &lower[at..];
        let is_tailwind_import = after.starts_with("@import")
            && after
                .find(';')
                .map(|semi| after[..semi].contains("tailwindcss"))
                .unwrap_or(false);
        let is_tailwind_directive = after.starts_with("@tailwind ");
        if is_tailwind_import || is_tailwind_directive {
            let Some(semi) = css[at..].find(';') else {
                break;
            };
            cursor = at + semi + 1;
            // Съедаем перевод строки после удалённой директивы.
            if css[cursor..].starts_with("\r\n") {
                cursor += 2;
            } else if css[cursor..].starts_with('\n') {
                cursor += 1;
            }
        } else {
            out.push_str(&css[at..at + 1]);
            cursor = at + 1;
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Тесты
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pins_versions_from_semver_ranges() {
        assert_eq!(pin_version("^19.0.0"), Some("19.0.0".to_string()));
        assert_eq!(pin_version("~4.2"), Some("4.2".to_string()));
        assert_eq!(pin_version("latest"), None);
        assert_eq!(pin_version("workspace:*"), None);
    }

    #[test]
    fn builds_esm_urls_with_scoped_packages() {
        let mut deps = BTreeMap::new();
        deps.insert("react".to_string(), "^19.0.0".to_string());
        deps.insert("@google/genai".to_string(), "1.0.0".to_string());
        assert_eq!(
            package_to_esm_url("react", &deps).unwrap(),
            "https://esm.sh/react@19.0.0?target=es2022"
        );
        assert_eq!(
            package_to_esm_url("react-dom/client", &deps).unwrap(),
            "https://esm.sh/react-dom/client?target=es2022"
        );
        assert_eq!(
            package_to_esm_url("@google/genai", &deps).unwrap(),
            "https://esm.sh/@google/genai@1.0.0?target=es2022"
        );
    }

    #[test]
    fn transpiles_typescript_without_jsx_dependencies() {
        let code = transpile_module(
            "interface User { name: string }\nconst user: User = { name: 'A' };\nexport const greeting = `Hi ${user.name}`;",
            "src/main.ts",
        )
        .unwrap();
        assert!(code.contains("greeting"));
        assert!(!code.contains("interface User"));
    }

    #[test]
    fn transpiles_tsx_with_automatic_runtime() {
        let code = transpile_module(
            "export default function App() { return <h1>Hello</h1>; }",
            "src/App.tsx",
        )
        .unwrap();
        assert!(code.contains("react/jsx-runtime"));
        assert!(code.contains("jsx"));
        assert!(!code.contains("<h1>"));
    }

    #[test]
    fn rewrites_import_meta_env() {
        let code = transpile_module(
            "export const mode = import.meta.env.MODE; if (import.meta.hot) import.meta.hot.accept();",
            "src/main.ts",
        )
        .unwrap();
        assert!(code.contains("globalThis.__WEBIFY_ENV__"));
        assert!(code.contains("globalThis.__WEBIFY_HOT__"));
        assert!(!code.contains("import.meta"));
    }

    #[test]
    fn collects_import_specifiers_and_rewrites() {
        let code = "import React from 'react';\nimport './index.css';\nexport { x } from './x.js';\nexport * from \"./y\";\nconst lazy = import('./lazy');";
        let spans = collect_specifier_spans(code, "src/main.mjs").unwrap();
        let values: Vec<&str> = spans.iter().map(|s| s.value.as_str()).collect();
        assert_eq!(values, vec!["react", "./index.css", "./x.js", "./y", "./lazy"]);
    }

    #[test]
    fn bundles_local_modules_and_inlines_env() {
        let mut files = BTreeMap::new();
        files.insert(
            "index.html".to_string(),
            br#"<!doctype html><html><head></head><body><div id="root"></div><script type="module" src="/src/main.ts"></script></body></html>"#.to_vec(),
        );
        files.insert(
            "package.json".to_string(),
            br#"{"scripts":{"build":"vite build"},"dependencies":{"tailwindcss":"^4.0.0"}}"#.to_vec(),
        );
        files.insert(
            "src/main.ts".to_string(),
            b"import { greet } from './lib'; import './style.css'; console.log(import.meta.env.MODE, greet('x'));".to_vec(),
        );
        files.insert(
            "src/lib.ts".to_string(),
            b"export function greet(name: string): string { return 'Hi ' + name; }".to_vec(),
        );
        files.insert(
            "src/style.css".to_string(),
            b"@import \"tailwindcss\";\nbody { color: red; }".to_vec(),
        );
        files.insert(
            "src/logo.svg".to_string(),
            b"<svg></svg>".to_vec(),
        );

        // Кеш-папка задана, но Tailwind качается из сети — подставляем
        // заранее подготовленный кеш, чтобы тест был полностью офлайн.
        let cache = std::env::temp_dir().join(format!(
            "webify-offline-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let tw_dir = cache.join("tailwind");
        std::fs::create_dir_all(&tw_dir).unwrap();
        std::fs::write(tw_dir.join("tailwind-v4.js"), b"/* tailwind */").unwrap();

        let bundle = build_offline_bundle(&files, "index.html", Some(&cache)).unwrap();
        let html = String::from_utf8(bundle.files["index.html"].clone()).unwrap();
        assert!(html.contains("globalThis.__WEBIFY_ENV__"));
        assert!(html.contains("/__webify/tailwind.js"));
        assert!(html.contains("src=\"/src/main.js\""));
        assert!(!html.contains("/src/main.ts"));
        let main_js = String::from_utf8(bundle.files["src/main.js"].clone()).unwrap();
        assert!(main_js.contains("/src/lib.js"));
        assert!(main_js.contains("/src/style.css.js"));
        assert!(main_js.contains("globalThis.__WEBIFY_ENV__"));
        assert!(bundle.files.contains_key("src/lib.js"));
        assert!(bundle.files.contains_key("__webify/tailwind.js"));
        let css = String::from_utf8(bundle.files["src/style.css"].clone()).unwrap();
        assert!(!css.contains("tailwindcss"));
        assert!(css.contains("body { color: red; }"));
        let _ = std::fs::remove_dir_all(&cache);
    }

    #[test]
    fn rewrites_remote_tailwind_script_and_strips_directives() {
        let html = r#"<html><head><script src="https://cdn.tailwindcss.com"></script></head><body><script type="module" src="/src/main.ts"></script></body></html>"#;
        let mut files = BTreeMap::new();
        files.insert("index.html".to_string(), html.as_bytes().to_vec());
        files.insert("src/main.ts".to_string(), b"console.log(1);".to_vec());
        files.insert("src/a.css".to_string(), b"@tailwind base;\n@tailwind components;\n@tailwind utilities;\n.x{color:red}".to_vec());
        assert_eq!(detect_tailwind(&files, html), Some(3));
        let cleaned = strip_tailwind_css("@import \"tailwindcss\";\n@tailwind base;\n.a{color:blue}");
        assert!(!cleaned.contains("tailwind"));
        assert!(cleaned.contains(".a{color:blue}"));
    }

    #[test]
    fn canonicalizes_esm_shims_to_project_versions() {
        let mut deps = BTreeMap::new();
        deps.insert("react".to_string(), "^19.0.0".to_string());
        let project = BTreeMap::new();
        let bundler = OfflineBundler {
            project: &project,
            deps,
            output: BTreeMap::new(),
            cache_dir: default_cache_dir(),
            agent: http_agent(),
            remote_paths: HashMap::new(),
            local_done: HashMap::new(),
            local_pending: HashSet::new(),
            warnings: Vec::new(),
            remote_count: 0,
        };
        assert_eq!(
            bundler.canonicalize_remote_url(
                "https://esm.sh/react@^19.3.0-canary-fb2177c1-20251114?target=es2022"
            ),
            "https://esm.sh/react@19.0.0?target=es2022"
        );
        // Внутренние версионные файлы esm.sh не переписываем.
        assert_eq!(
            bundler.canonicalize_remote_url(
                "https://esm.sh/react@19.0.0/es2022/react.mjs"
            ),
            "https://esm.sh/react@19.0.0/es2022/react.mjs"
        );
    }
}
