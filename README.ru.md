# Webify

[English](README.md)

**Webify** — открытая кроссплатформенная утилита, которая превращает ссылку на
сайт, одиночный HTML-файл, статический сайт (ZIP/папка) или исходный проект
Google AI Studio / Vite в нативные приложения для **Android, Windows, Linux и macOS**.

Ядро написано на Rust (`core-rust`, крейт `webify-core`), наружу отдаёт единый
`app_config.json` и API для Android через UniFFI. Оформление демо-страниц и иконок —
в стиле **Material 3 Expressive** с фирменным цветом `#006A60`.

> **Статус проекта.** Ядро `webify-core` собирается и проходит unit-тесты.
> Шаблоны раннеров (`base_template.apk`, `runner-win.exe`, `runner-linux`,
> `runner-macos`) в репозиторий не входят — их собирает CI
> (`.github/workflows/build.yml`). Приложения-оболочки готовы: `android-app`
> (Kotlin + Jetpack Compose) и `desktop-app` (Tauri v2 + `ui/index.html`); их job'ы
> `android-app` и `desktop-app` собирают APK-сборщик и desktop-бандлы под Linux,
> Windows и macOS. Релизы **0.1.0** (тег `Beta`) и **0.1.1** (тег `0.1.1`)
> опубликованы в GitHub Releases — см. раздел «Скачать». Текущая версия в
> репозитории — **0.1.32**:
> «Мои проекты» и обновление собранных приложений в один клик, уникальные
> `package_id` и ключи подписи для каждого приложения, пять языков интерфейса
> (английский, русский, украинский, казахский, испанский), портативный менеджер
> Node.js LTS для desktop и встроенная среда Node.js Mobile для сборки Google AI
> Studio / Vite на Android. Для ИИ-агентов есть MCP-сервер (`mcp-server/`) и CLI
> `webify-cli`.
> Лендинг проекта лежит в `site/` (чистые HTML/CSS/JS, без внешних зависимостей).

---

## Содержание

- [Скачать](#скачать)
- [Быстрый старт](#быстрый-старт)
- [Что умеет](#что-умеет)
- [Структура репозитория](#структура-репозитория)
- [Сборка и тесты ядра](#сборка-и-тесты-ядра)
  - [Сборка шаблонов вручную](#сборка-шаблонов-вручную)
- [CI: `.github/workflows/build.yml`](#ci-githubworkflowsbuildyml)
- [Приложения-сборщики](#приложения-сборщики)
  - [`desktop-app` — Windows / Linux / macOS (Tauri v2)](#desktop-app--windows--linux--macos-tauri-v2)
  - [`android-app` — сборщик для Android (Kotlin + Jetpack Compose)](#android-app--сборщик-для-android-kotlin--jetpack-compose)
  - [«Мои проекты» и обновление в один клик](#мои-проекты-и-обновление-в-один-клик)
- [MCP-сервер и `webify-cli`](#mcp-сервер-и-webify-cli)
- [Использование ядра из Rust](#использование-ядра-из-rust)
  - [Android / Kotlin через UniFFI](#android--kotlin-через-uniffi)
- [`app_config.json`](#app_configjson)
- [Обновления собранных приложений](#обновления-собранных-приложений)
- [Сайт Webify (`site/`)](#сайт-webify-site)
- [Ограничения](#ограничения)
- [Иконки и Material 3 Expressive](#иконки-и-material-3-expressive)
- [Лицензия](#лицензия)

---

## Скачать

Готовые сборки Webify **0.1.2** (тег `0.1.2`):
<https://github.com/kakojtocel862-sketch/Webify/releases/tag/0.1.2>

| Платформа | Файл в релизе |
| --- | --- |
| Android (сборщик, universal APK) | `Webify_0.1.2_android_universal.apk` |
| Windows (установщик) | `Webify_0.1.2_windows_setup.exe` |
| Linux (AppImage) | `Webify_0.1.2_amd64_Linux.appimage` |
| Linux (DEB-пакет) | `Webify_0.1.2_amd64_Linux.deb` |
| macOS (universal DMG) | `Webify_0.1.2_universal_MacOS.dmg` |

В релиз входят приложения-сборщики `android-app` и `desktop-app` (уже с полем
«Манифест обновлений» для собранных приложений). Сами сборщики обновляются
вручную — установите новый файл поверх старого. Собранные через Webify
приложения обновляются изнутри, см. раздел «Обновления собранных приложений».

Предыдущие релизы: **0.1.1** (тег `0.1.1`),
<https://github.com/kakojtocel862-sketch/Webify/releases/tag/0.1.1> (zip-архивы
сборщиков), и **0.1.0** (тег `Beta`),
<https://github.com/kakojtocel862-sketch/Webify/releases/tag/Beta>:
`webify_android_universal.apk` (Android), `Webify_0.1.0_x64-setup_windows.exe`
(Windows), `WebifyLinux.zip` (Linux), `Webify_0.1.0_universal_mac.dmg` (macOS).

> [!WARNING]
> **Если система предупреждает об опасности — это ложная тревога.**
> Webify — открытая утилита, которую вы собираете и ставите сами; сборки не
> подписаны платными сертификатами магазинов, поэтому системы защиты могут
> показывать предупреждения.
>
> - **Android / Google Play Protect** («Google Play считает это приложение
>   опасным»): просто проигнорируйте, нажмите **«Ещё»** → **«Всё равно
>   установить»**.
> - **Windows SmartScreen** («Windows защитила ваш компьютер»): нажмите
>   **«Подробнее»** → **«Запустить в любом случае»**.

---

## Быстрый старт

1. Установите сборщик Webify для своей платформы из раздела «Скачать» (APK для
   Android или desktop-бандл для Windows / Linux / macOS) либо соберите его из
   исходников — см. «Приложения-сборщики».
2. На вкладке сборки выберите источник: ссылку на сайт, HTML-разметку или файл,
   статический сайт (ZIP или папка) или исходник Google AI Studio / Vite
   (вкладка **AI Studio**: ZIP-экспорт, а в desktop-версии — ещё и папка).
   Источники **ZIP** и **Папка** только статические и никогда не запускают npm;
   проекты AI Studio / Vite собираются через Node.js и npm: в desktop используется
   системный или портативный Node.js LTS, в Android — встроенная среда Node.js
   Mobile.
3. Укажите название приложения. Поле package id можно оставить пустым — ядро
   сгенерирует уникальный `org.<slug>.xxxxxx` и отдельный ключ подписи.
4. Отметьте платформы (Android, Windows, Linux, macOS) и при желании настройте
   иконку, версию, ориентацию, доступы, PIN-код и манифест обновлений.
5. Нажмите «Собрать приложение». Готовые файлы появятся в выбранной папке:
   на desktop это `<Загрузки>/Webify` (или `~/Webify`, если папка загрузок
   недоступна), на Android — выбранная через SAF папка или
   `Android/data/org.webify.builder/files/Webify`.
6. Чтобы выпустить обновление, откройте «Мои проекты» → «Обновить»: версия и
   код версии увеличатся, `package_id` и ключ подписи сохранятся.
7. Для работы из ИИ-агента соберите `webify-cli` и подключите MCP-сервер из
   `mcp-server/` — см. «MCP-сервер и `webify-cli`».

---

## Что умеет

| Источник (`SourceKind`) | Как обрабатывается |
| --- | --- |
| `Url` — ссылка на сайт | Приложение открывает адрес из `start_url`; в APK/раннер вшивается локальная заглушка «Нет связи с сайтом» с кнопкой «Повторить» (работает без JS) |
| `Html` — одиночный HTML-файл или строка с разметкой | Сохраняется как `index.html`; относительные запросы к `/` обслуживаются из `assets/www/` |
| `Zip` — ZIP статического сайта | Только статика: ищет `index.html`, выбирает корень проекта, отбрасывает `__MACOSX`, `.git`, `node_modules` и прочий мусор, нормализует пути. Если в архиве лежит несобранный корень Vite/AI Studio и готовая сборка `dist/`, `build/` или `out/`, упаковывается она; иначе несобранный исходник падает с понятной ошибкой и ссылкой на вкладку **AI Studio** или ручную сборку. npm/Vite-сборка никогда не запускается |
| `Folder` — папка статического сайта | Те же статические правила (лимиты: 20 000 файлов, 256 МБ на файл, 1 ГБ всего) |
| `GoogleAiStudio` — исходник Google AI Studio / Vite (ZIP или папка) | Сначала берёт готовую сборку `dist/`, `build/` или `out/` (либо уже собранный HTML); иначе запускает `npm install` и production-сборку Vite через Node.js/npm (desktop: системный или портативный Node.js LTS; Android: встроенный Node.js Mobile) и честно падает, если Node.js/npm недоступны — тихого fallback нет |

**Исходник Google AI Studio / Vite.** Современный ZIP или папка из AI Studio —
это исходный проект (`package.json`, `index.html` → `/src/main.tsx`,
`vite.config.ts`), а не готовый сайт. Если в нём уже есть `dist/`, `build/` или
`out/`, Webify упаковывает готовую сборку как есть. Иначе проект нужно собрать
через Node.js и npm:

- **Desktop:** используются системные `node`/`npm` или портативный Node.js LTS
  в `~/.webify/runtime/node`. Если их нет, desktop предлагает скачать
  официальный LTS-архив Node.js с `nodejs.org` (с проверкой SHA-256) при первом
  запуске и в разделе «Среда Node.js» формы. Сборка выполняет `npm install` +
  `npm run build` во временной папке и упаковывает `dist/` (или `build/`/`out/`).
- **Android:** используется встроенная среда **Node.js Mobile** (Node 18.20.4):
  `libnode.so` + нативный лаунчер `libwebify_node.so`, JS-ассеты npm 10.8.2,
  esbuild 0.25.10 (`libwebify_esbuild.so`) и JS-драйвер сборки
  (`assets/node/webify_build_driver.js`). Драйвер подключает минимальный
  Intl-полифилл, заменяет нативный Rollup на `@rollup/wasm-node` установленной
  версии, патчит Unicode-property-escape, неподдерживаемые мобильным V8,
  выравнивает JS-обёртку esbuild под встроенный бинарь и запускает Vite
  напрямую. Для `npm install` Android-приложению нужен интернет; собранное
  приложение работает офлайн.

Для сборки нужны Node.js/npm (или готовая `dist/`). Если Node.js/npm
отсутствуют или сборка Vite упала, ошибка объясняет, как установить Node.js или
собрать вручную (`npm install && npm run build`), и указывает на вкладку
AI Studio. Старое поле `BuildRequest.build_mode` оставлено только для
совместимости API/сохранённых проектов и в пайплайне игнорируется (`rust_offline`
/ `babel_online` больше не влияют на упаковку исходников).

| Платформа | Что делает `webify-core` | Итоговый файл |
| --- | --- | --- |
| **Android** | Перепаковывает встроенный `base_template.apk`: патчит бинарный `AndroidManifest.xml` (package, versionName, versionCode) и `resources.arsc` (название и пакет), подменяет PNG-иконки `mipmap-*`, кладёт `assets/app_config.json` и `assets/www/*`, удаляет старую подпись и подписывает **APK Signature Scheme v2** | `<slug>.apk` |
| **Windows** | Патчит ресурсы PE (`RT_ICON`/`RT_GROUP_ICON`, секция `.rsrc2`) своей иконкой и дописывает ZIP-оверлей в конец EXE | `<slug>.exe` |
| **Linux** | Дописывает ZIP-оверлей в конец ELF-раннера и выставляет права `0755` | `<slug>-linux-x86_64` |
| **macOS** | Собирает бандл `.app`: `Contents/Info.plist`, `Contents/Resources/icon.icns`, исполняемый файл (раннер + ZIP-оверлей) в `Contents/MacOS/` | `<slug>.app` |

Формат оверлея desktop-раннеров:

```text
[ ZIP-байты ][ zip_len: u64 LE ][ "WEBIFY_ZIP_OVERLAY" ]
```

Внутри ZIP: `app_config.json`, файлы сайта в `www/<путь>` и (необязательно) `icon.rgba`.
Если оверлея нет, «голый» раннер показывает встроенную демо-страницу.

`<slug>` получается транслитерацией названия приложения в ASCII (до 64 символов).

**Уникальные `package_id` и ключи подписи.** Если `package_id` не задан вручную
(поле пустое) или невалиден, ядро генерирует уникальный идентификатор
`org.<slug>.<суффикс>` — например, `org.myapp.k3f9q2`. Суффикс
состоит из 6 символов из `a-z` и `2-9` (без `0`/`1`): первый — буква `a-z`,
остальные пять — `a-z` и `2`–`9`. Поэтому сегмент валиден для Android, а два
разных приложения с одинаковым названием не сталкиваются. Валидный `package_id`, заданный вручную, сохраняется
как есть (2–8 сегментов через точку, каждый начинается с `a-z`, дальше `a-z0-9_`,
до 40 символов). При сборке обновления сохранённый `package_id` не меняется.

Для каждого уникального `package_id` создаётся собственная пара **ECDSA P-256**
ключ + самоподписанный сертификат: Subject `CN=<package_id>`, `O=Webify`,
`OU=Webify self-signed APK signing`, случайный серийный номер (16 случайных байт,
старший бит обнуляется, чтобы DER-INTEGER был положительным), срок действия
2020–2099, `KeyUsage = DigitalSignature`. Ключ и сертификат хранятся в
`<output_dir>/.webify/keys/<package_id>.p8` и `.crt.der` (имя файла очищается до
`[A-Za-z0-9._-]`). При повторной сборке того же проекта пара подхватывается из
хранилища; если одного из файлов нет или он повреждён, пара создаётся заново
целиком.

---

## Структура репозитория

```text
.
├── Cargo.toml                  # workspace: core-rust + templates/desktop-runner
├── Cargo.lock
├── core-rust/
│   ├── build.rs                # готовит встроенные шаблоны (или заглушки)
│   ├── assets/default-icon.png
│   ├── src/
│   │   ├── lib.rs              # публичный API крейта
│   │   ├── ffi.rs              # UniFFI-обёртки для Kotlin
│   │   ├── types.rs            # BuildRequest, BuildReport, Platform, SourceKind
│   │   ├── config.rs           # AppConfig, app_config.json, цвета, уникальный package id, slug
│   │   ├── update.rs           # манифест обновлений webify-update.json
│   │   ├── source.rs           # URL / HTML / статические ZIP/папка / сборка AI Studio+Vite
│   │   ├── node_runtime.rs     # настройка среды Node.js Mobile на Android
│   │   ├── icon.rs             # иконка → PNG по плотностям Android
│   │   ├── overlay.rs          # ZIP-оверлей для десктопа
│   │   ├── signing.rs          # ECDSA P-256 ключ + сертификат (CN=<package_id>) и подпись APK v2
│   │   ├── axml.rs, arsc.rs, pool.rs   # патч бинарных ресурсов Android
│   │   ├── pe.rs               # патч иконок PE (Windows EXE)
│   │   ├── templates.rs        # встроенные шаблоны и TemplateStatus
│   │   ├── builder/            # android.rs, windows.rs, linux.rs, macos.rs, mod.rs
│   │   └── bin/
│   │       ├── uniffi_bindgen.rs   # генерация Kotlin-биндингов (feature cli)
│   │       └── webify_cli.rs       # webify-cli: build / list / update / templates (JSON)
│   └── templates/              # сюда CI кладёт шаблоны (в .gitignore)
├── templates/
│   ├── android-template/       # Android-раннер (Kotlin, WebView, Gradle)
│   └── desktop-runner/         # раннер на tao + wry (Windows/Linux/macOS)
├── android-app/                # сборщик для Android (Kotlin, Jetpack Compose, UniFFI)
│   ├── webify-ci.keystore      # постоянный CI-ключ подписи APK (alias webify-ci, пароль android)
│   ├── app/src/main/java/org/webify/builder/
│   │   ├── MainActivity.kt     # точка входа Activity, применяет выбранный язык
│   │   ├── AppLocale.kt        # выбор языка: системный / English / Русский
│   │   ├── Theme.kt            # токены Material 3 Expressive (#006A60), темы
│   │   ├── Ui.kt               # Compose-интерфейс: онбординг, форма, настройки и результат
│   │   ├── WebifyViewModel.kt  # состояние, импорт файлов, SAF-папка, вызов ядра
│   │   └── Core.kt             # обёртка над Kotlin-биндингами UniFFI
│   └── app/src/main/res/       # иконки, темы, FileProvider; values/strings.xml (EN) и values-ru/strings.xml (RU)
├── desktop-app/                # сборщик для Windows/Linux/macOS (Tauri v2)
│   ├── ui/index.html           # самодостаточный M3E-интерфейс (HTML+CSS+JS) с переключателем EN/RU
│   └── src-tauri/              # main.rs (команды), tauri.conf.json, capabilities, иконки
├── mcp-server/                 # MCP-сервер на Python (FastMCP) для ИИ-агентов
│   ├── server.py               # инструменты webify_build_app / list_projects / update_project / check_templates
│   ├── pyproject.toml          # пакет webify-mcp, зависимость fastmcp
│   └── README.md               # настройка для OpenCode, Claude Desktop, Cursor
├── site/index.html             # лендинг Webify одним файлом (CSS, JS и иконка внутри)
├── scripts/gen_icons.py        # PNG / ICO / ICNS / Android mipmap из SVG
├── assets/                     # webify-icon.svg, symbol, monochrome, PNG
└── .github/workflows/build.yml # сборка шаблонов, .so, биндингов и релизов
```

---

## Сборка и тесты ядра

Нужен Rust **1.97+** (`rust-version` в `Cargo.toml`).

```bash
cargo test -p webify-core --lib            # 43 unit-теста ядра
cargo check -p webify-core --lib
cargo build --release -p webify-core --lib
cargo build --release -p webify-core --bin webify-cli   # CLI для MCP и скриптов
```

Шаблоны раннеров лежат в `core-rust/templates/` и не коммитятся:

| Файл | Откуда берётся |
| --- | --- |
| `base_template.apk` | `templates/android-template` → `assembleRelease` |
| `runner-win.exe` | `cargo build --release -p webify-runner` на Windows |
| `runner-linux` | `cargo build --release -p webify-runner` на Linux (x86_64) |
| `runner-macos` | `lipo -create` из сборок под `x86_64-apple-darwin` и `aarch64-apple-darwin` |
| `default-icon.png` | необязательно; есть запасной `core-rust/assets/default-icon.png` |

Если какого-то файла нет, `build.rs` подставляет заглушку
`WEBIFY_TEMPLATE_PLACEHOLDER:<имя>`. Ядро при этом компилируется и проходит тесты,
`templates_status()` честно сообщает, каких шаблонов нет, а `build_app(...)` /
`build_with_progress(...)` возвращают `WebifyError::Template` с подсказкой.

### Сборка шаблонов вручную

**Android-шаблон** (JDK 17, Android SDK Platform 35, Build-Tools 35.0.0, Gradle 8.11.1):

```bash
python3 -m pip install pillow cairosvg      # или apt install librsvg2-bin
python3 scripts/gen_icons.py --android-res templates/android-template/app/src/main/res
gradle -p templates/android-template assembleRelease
cp templates/android-template/app/build/outputs/apk/release/app-release-unsigned.apk \
   core-rust/templates/base_template.apk
```

**Desktop-раннеры:**

```bash
# Linux: libgtk-3-dev libwebkit2gtk-4.1-dev libsoup-3.0-dev
#        libjavascriptcoregtk-4.1-dev pkg-config libssl-dev build-essential
cargo build --release -p webify-runner
strip target/release/webify-runner
cp target/release/webify-runner core-rust/templates/runner-linux

# Windows (PowerShell)
cargo build --release -p webify-runner
Copy-Item target/release/webify-runner.exe core-rust/templates/runner-win.exe

# macOS (универсальный бинарник)
rustup target add x86_64-apple-darwin aarch64-apple-darwin
cargo build --release -p webify-runner --target x86_64-apple-darwin
cargo build --release -p webify-runner --target aarch64-apple-darwin
lipo -create target/x86_64-apple-darwin/release/webify-runner \
            target/aarch64-apple-darwin/release/webify-runner \
            -output core-rust/templates/runner-macos
```

После этого пересоберите ядро — шаблоны будут вшиты в `libwebify_core` / демо-приложения.
`gen_icons.py` без аргументов создаёт `assets/generated/` (PNG-набор, `icon.ico`,
`icon.icns`, Android-ресурсы); `--android-res <res>` дополнительно заполняет `mipmap-*`
в шаблоне Android.

---

## CI: `.github/workflows/build.yml`

Workflow запускается на push в `main`/`master`, pull request, `workflow_dispatch` и
на теги `v*`.

| Job | Что делает | Артефакт |
| --- | --- | --- |
| `prepare-release` | Для push в `main`/`master` и `workflow_dispatch`: релизит текущую версию из `Cargo.toml`, если её тега ещё нет, иначе вычисляет следующую (для тега берёт версию из `Cargo.toml`); готовит файлы версии для сборок, пока не коммитя их | `release-version-files` |
| `core-tests` | `cargo test -p webify-core --lib` | — |
| `detect-apps` | Проверяет, есть ли в репозитории `android-app` / `desktop-app` | outputs `android`, `desktop` |
| `android-template` | Перегенерирует иконки, собирает `app-release-unsigned.apk` шаблона | `base-template` |
| `desktop-runners` | Матрица Windows / Ubuntu 22.04 / macOS 14, universal-раннер через `lipo` | `runner-windows`, `runner-linux`, `runner-macos` |
| `rust-android-libs` | Скачивает шаблоны в `core-rust/templates/`, собирает `libwebify_core.so` под `arm64-v8a`, `armeabi-v7a`, `x86_64` (NDK `27.0.12077973`, `cargo-ndk`, API 24) и генерирует Kotlin-биндинги UniFFI | `webify-jni-libs`, `webify-kotlin-bindings` |
| `android-app` | Собирает APK-сборщик Webify: Gradle 8.11.1, AGP 8.7.3, Kotlin 2.0.21, Compose; jniLibs и Kotlin-биндинги UniFFI кладутся в `app/src/main/` | `android-app-release` (APK, AAB) |
| `desktop-app` | Матрица Linux / Windows / macOS: `npm run tauri build -- --bundles deb,appimage` / `nsis` / `app,dmg`; шаблоны раннеров кладутся в `core-rust/templates` | `desktop-app-linux`, `desktop-app-windows`, `desktop-app-macos` |
| `release` | Финальный шаг после успешной сборки и тестов: распаковывает архивы сборки, находит файлы приложений, именует ассеты `Webify_<версия>_<платформа>_<архитектура>.<расширение>`, затем (для `main`/`master` и `workflow_dispatch`) коммитит бамп версии при необходимости, создаёт тег и публикует GitHub Release через `gh` | `release-files` |

Что ожидают job'ы приложений:

- `android-app` — Gradle-проект с модулем `app` (`gradle -p android-app assembleRelease`);
  JNI-библиотеки скачиваются в `android-app/app/src/main/jniLibs`, Kotlin-биндинги
  UniFFI — в `android-app/app/src/main/java`. Для подписи release-сборки
  используются secrets: `WEBIFY_KEYSTORE_BASE64` (keystore в base64),
  `WEBIFY_KEYSTORE_PASSWORD`, `WEBIFY_KEY_ALIAS`, `WEBIFY_KEY_PASSWORD` (keystore
  раскладывается в `WEBIFY_KEYSTORE_PATH`); без них собирается unsigned APK.
- `desktop-app` — проект Tauri v2 (`npm run tauri build`, бандлы в
  `desktop-app/src-tauri/target/release/bundle`); шаблоны раннеров перед сборкой
  кладутся в `core-rust/templates`. `rpm` намеренно не собирается (нужен `rpmbuild`).

`release` не публикуется, если упал или отменён любой из job'ов, включая приложения.

Релизы **0.1.0** (тег `Beta`) и **0.1.1** (тег `0.1.1`) опубликованы из
артефактов CI. Следующие релизы создаёт финальный job `release` в `build.yml`:
push в `main`/`master` и `workflow_dispatch` публикуют текущую версию из
`Cargo.toml` (например, **0.1.32**), если её тега ещё нет; когда тег уже есть,
следующий релиз по умолчанию поднимает patch-версию (`workflow_dispatch`
позволяет выбрать patch/minor/major). Теги `0.1.32` / `v0.1.32` публикуют
существующий тег. Ассеты релиза именуются по шаблону
`Webify_<версия>_<платформа>_<архитектура>.<расширение>` (например,
`Webify_0.1.32_android_universal.apk`, `Webify_0.1.32_windows_x64.exe`,
`Webify_0.1.32_linux_x64.deb`, `Webify_0.1.32_linux_x64.appimage`,
`Webify_0.1.32_macos_universal.dmg` и `Webify_0.1.32_core_universal.zip`).

---

## Приложения-сборщики

Оба приложения оформлены в стиле **Material 3 Expressive** (токены света/тёмной
темы, один герой на экран, пилюльные сегменты и кнопки с морфингом формы,
пружины, поддержка `reduced motion`, доступность с клавиатуры и для скринридера):
форма сборки и экран результата с артефактами, предупреждениями и итоговым
`app_config.json`. Компиляция исходников идёт локально: статическим ZIP/папке
Node.js не нужен, а исходники Google AI Studio / Vite собираются через Node.js и
npm (desktop Node.js LTS или Android Node.js Mobile).

**Языки интерфейса: English / Русский / Українська / Қазақша / Español.**

- `desktop-app`: переключатель **EN / RU / UK / KZ / ES** в шапке окна. Все
  строки собраны в словаре `I18N`; при первом запуске язык определяется по
  `navigator.language`, выбор пользователя хранится в `localStorage`
  (`webify.lang`).
- `android-app`: кнопка с шестерёнкой в шапке открывает диалог «Настройки» →
  «Язык интерфейса»: «Системный» (по умолчанию), English, Русский, Українська,
  Қазақша или Español. Выбор языка хранится в
  `SharedPreferences` (`webify_prefs`, ключ `ui_language`) и применяется сразу
  через `AppLocale.kt` и пересоздание Activity. Строки вынесены в
  `res/values/strings.xml` (английский — язык по умолчанию) и локализованные
  папки `values-ru`, `values-uk`, `values-kk`, `values-es`.

### `desktop-app` — Windows / Linux / macOS (Tauri v2)

Окно загружает самодостаточный `desktop-app/ui/index.html` (без сборщика и
внешних CDN). Rust-команды в `src-tauri/src/main.rs` вызывают `webify-core`
напрямую и шлют прогресс событием `webify-progress` (`{ stage, percent }`).

**Портативный Node.js LTS.** `node_manager.rs` проверяет `node`/`npm` в
системном `PATH` и в `~/.webify/runtime/node`. При первом запуске без Node.js
интерфейс показывает диалог с предложением скачать официальный LTS-архив для
текущих ОС/архитектуры с `nodejs.org`; карточка статуса с кнопкой загрузки
всегда доступна в разделе «Среда Node.js» вкладки «Сборка». Архив проверяется по
`SHASUMS256.txt`, распаковывается в `~/.webify/runtime/node` и автоматически
используется для `npm install && npm run build` (через `WEBIFY_NPM` и `PATH`).
Прогресс передаётся событием `webify-node-progress`, команды — `node_status` /
`install_node`. Кеш офлайн-пакетов по умолчанию — `~/.webify/cache`.

```bash
cd desktop-app
npm install
npm run tauri dev                                  # окно Webify в dev-режиме
npm run tauri build -- --bundles deb,appimage      # Linux
npm run tauri build -- --bundles nsis              # Windows
npm run tauri build -- --bundles app,dmg           # macOS
```

Нужны Node 20+, Rust stable и системные зависимости Tauri: на Linux —
`libgtk-3-dev libwebkit2gtk-4.1-dev libsoup-3.0-dev libjavascriptcoregtk-4.1-dev
librsvg2-dev libayatana-appindicator3-dev libxdo-dev patchelf`; на Windows —
WebView2 Runtime, на macOS — Xcode Command Line Tools. Бандлы появляются в
`desktop-app/src-tauri/target/release/bundle/`.

Возможности формы: источник `URL`, `HTML` (разметка или файл), статические `ZIP`
и `Папка`, а также `AI Studio` (ZIP или папка проекта Google AI Studio / Vite,
сборка через Node.js и npm); название, package id с живым предпросмотром (пустое поле — ядро
само сгенерирует уникальный id вида `org.<slug>.xxxxxx`; транслит как в
ядре), версия и код версии, своя иконка, платформы, поведение (ориентация экрана
Android-приложения — авто / портрет / альбомная, полный экран, масштаб, обновление
жестом, отладка WebView), доступы (камера, микрофон, геолокация, уведомления),
PIN-код (4–10 цифр), ссылка на манифест обновлений (`update_url`), среда
Node.js со статусом и загрузкой, выбор папки результатов. При первом запуске
поверх формы
открывается окно «Куда сохранять приложения?»: выбранная папка запоминается в
`localStorage` (`webify.outputDir`) и подставляется при следующих запусках;
закрыть окно можно кнопкой «Продолжить» или клавишей Escape.
Статус встроенных в ядро шаблонов показывается в боковой колонке; если шаблона
нет, выводится предупреждение, а сборка под эту платформу честно завершится
ошибкой ядра.

### `android-app` — сборщик для Android (Kotlin + Jetpack Compose)

Тот же сценарий для Android: Compose-интерфейс (`Ui.kt`), состояние и импорт
выбранных файлов через SAF во внутренний кэш (`WebifyViewModel.kt`), тонкая
обёртка над сгенерированными Kotlin-биндингами UniFFI (`Core.kt`). Нужны JDK 17,
Android SDK Platform 35, Build-Tools 35.0.0, NDK 27.0.12077973, CMake 3.22.1+,
Gradle 8.11.1 и встроенные в `app/src/main/` jniLibs + Kotlin-биндинги (их
готовят job'ы `rust-android-libs` и `android-app`). Gradle-задача
`prepareNodeRuntime` скачивает Node.js Mobile 18.20.4, npm 10.8.2 и пакеты
esbuild 0.25.10 для каждого ABI, собирает нативный лаунчер `libwebify_node.so`
против `libnode.so` через NDK и кладёт `libnode.so`, `libwebify_node.so`,
`libwebify_esbuild.so` и `libc++_shared.so` для каждого ABI в APK. APK
использует `extractNativeLibs=true` (legacy JNI packaging), чтобы эти файлы
можно было запускать из `nativeLibraryDir`, и запрашивает разрешение `INTERNET`
для `npm install`.

```bash
gradle -p android-app assembleRelease
```

APK — в `android-app/app/build/outputs/apk/release/`. Для подписанной сборки
задайте `WEBIFY_KEYSTORE_PATH`, `WEBIFY_KEYSTORE_PASSWORD`, `WEBIFY_KEY_ALIAS`,
`WEBIFY_KEY_PASSWORD`. Если переменных нет, но рядом лежит
`android-app/webify-ci.keystore` (он в репозитории), APK подписывается этим
постоянным ключом (alias `webify-ci`, пароль `android`, PKCS12); именно его
использует CI, когда release-секреты не заданы. Поэтому каждая новая сборка
ставится поверх предыдущей как обновление. Номер версии в CI берётся из
`github.run_number` (`WEBIFY_VERSION_CODE`), локально — `1`.

**Первый запуск и папка результатов.** При первом запуске открывается экран
«Куда сохранять приложения?»: можно выбрать обычную папку через системный выбор
папки SAF (`ActivityResultContracts.OpenDocumentTree`, например Download) или
оставить служебную `Android/data/org.webify.builder/files/Webify`. Выбор
сохраняется в `SharedPreferences` (`webify_prefs`) с
`takePersistableUriPermission`; после каждой сборки готовые файлы копируются в
`<выбранная папка>/Webify` (через `androidx.documentfile`), а на экране результата
видно, куда именно. Поменять или сбросить папку можно в разделе «Куда сохранять»
формы; ключи подписи при этом остаются в служебной папке.

**Форма.** Помимо общего набора полей, на Android есть типы источников `URL`,
`HTML`, `ZIP` (только статический сайт) и `AI Studio` (ZIP проекта Google AI
Studio / Vite, собирается встроенной средой Node.js Mobile через `npm install` +
Vite). Приложение распаковывает npm и JS-ассеты (`intl_shim.js`,
`webify_build_driver.js`) во внутреннее хранилище, настраивает ядро через
UniFFI `configureNodeRuntime` путями из `nativeLibraryDir` для текущего ABI и
передаёт внутреннюю папку кеша как `BuildRequest.cacheDir`
(`filesDir/webify-cache`). Также доступны сегмент ориентации экрана («Авто» /
«Портрет» / «Альбомная»), раздел «Обновления» (ссылка на манифест обновлений) и
карточка выбора папки. Поле `orientation` уходит в `BuildRequest.orientation`
ядра, `updateUrl` — в `BuildRequest.updateUrl`. В отличие от desktop,
папка-источник здесь не выбирается: SAF не даёт ядру читать произвольное дерево
как путь (доступны URL, HTML, ZIP и AI Studio ZIP).

### «Мои проекты» и обновление в один клик

После каждой успешной сборки `webify-core` сохраняет проект в
`<папка результатов>/.webify/projects/<package_id>.json` и копирует туда иконку
(`<package_id>.png`). Рядом, в `.webify/keys/<package_id>.p8` (+ `.crt.der`),
лежит ключ подписи и сертификат этого приложения. Ключ и сертификат (ECDSA P-256,
`CN=<package_id>`, случайный серийный номер) создаются для каждого уникального
`package_id` свои, поэтому разные приложения подписываются разными ключами; если
ключ на месте, обновление Android-приложения встаёт поверх старой версии.

- **Ядро** (`core-rust/src/projects.rs`, экспорт в `ffi.rs`):
  `list_saved_projects`, `prepare_update_request` (`version_code + 1`, патч-версия
  `version_name`: `1.0.0 → 1.0.1`), `delete_saved_project`,
  `export_project_bundle` / `import_project_bundle` (архив `.webify-proj` с
  настройками, иконкой и ключами подписи).
- **desktop-app**: вкладка «Мои проекты» с карточками (иконка, название,
  package id, версия, бейдж «Ключ подписи сохранён»), кнопки «Обновить»,
  «Экспорт», «Удалить» и «Импорт .webify-proj». «Обновить» подставляет
  настройки, увеличивает версию, подсвечивает режим обновления и блокирует
  Package ID замком с подсказкой «Зафиксировано для установки поверх старой
  версии».
- **android-app**: вкладки «Сборка» / «Проекты»; «Обновить» подставляет
  параметры и сразу собирает обновление для URL либо открывает форму с баннером
  обновления для выбора нового ZIP/HTML. После сборки на экране результата
  появляется кнопка «Установить обновление» — APK ставится поверх старой версии
  с сохранением данных. Бандлы `.webify-proj` можно экспортировать и
  импортировать через SAF.

---

## MCP-сервер и `webify-cli`

В `mcp-server/` лежит MCP-сервер на Python ([FastMCP](https://gofastmcp.com)): он
даёт ИИ-агентам (Claude Desktop, Cursor, OpenCode и др.) инструменты для работы с
Webify. Сервер — тонкая прослойка, каждый инструмент вызывает бинарь
`webify-cli` из `core-rust` (JSON через stdin/stdout, прогресс — в stderr).

```bash
cargo build --release -p webify-core --bin webify-cli   # target/release/webify-cli
uv pip install -e ./mcp-server      # или: python3 -m pip install -e ./mcp-server
```

| Инструмент | Что делает |
| --- | --- |
| `webify_build_app` | Собирает приложение из URL, HTML, статических ZIP/папки или исходника Google AI Studio / Vite под Android / Windows / Linux / macOS: название, иконка, PIN, ориентация, разрешения, тема, окно |
| `webify_list_projects` | Показывает сохранённые проекты: настройки, версии, артефакты, наличие ключа подписи |
| `webify_update_project` | Обновляет проект в один клик: `version_code + 1`, патч-версия, тот же `package_id` и тот же ключ подписи |
| `webify_check_templates` | Проверяет, какие шаблоны (`base_template.apk`, `runner-win.exe`, `runner-linux`, `runner-macos`) встроены в ядро |

Переменные окружения: `WEBIFY_CLI` — путь к бинарю, `WEBIFY_OUTPUT_DIR` — папка
сборок по умолчанию (`~/Webify`), `WEBIFY_STORAGE_DIR` — где лежат
`.webify/projects` и `.webify/keys`. Конфиги для MCP-клиентов и примеры промптов —
в [mcp-server/README.md](mcp-server/README.md).

`webify-cli` можно использовать и без MCP, например в скриптах:

| Команда | Назначение |
| --- | --- |
| `webify-cli version` | Версия ядра (`app_version()`); алиасы `--version`, `-V` |
| `webify-cli templates` | Какие шаблоны встроены: `templates`, `complete`, `missing`, `files`, `message`; алиасы `check-templates`, `check_templates` |
| `webify-cli defaults [--app-name <имя>]` | JSON-заготовка `BuildRequest` со значениями по умолчанию (`{"ok": true, "request": {…}}`); алиас `new-request` |
| `webify-cli build --output <dir> [--request <file\|->]` | Сборка по JSON-запросу из stdin или файла; в ответе `package_id`, `app_name`, `version_name`, `version_code`, `output_dir`, `artifacts`, `warnings`, `config`, `project` |
| `webify-cli list --storage <dir>` | Сохранённые проекты из `<storage>/.webify/projects`: `storage_dir`, `count`, `projects` (у каждого проекта есть `has_signing_key`); алиас `projects` |
| `webify-cli update --storage <dir> --package-id <id> [--output <dir>] [--platforms android,windows,…] [--version-name X]` | Обновление проекта: `version_code + 1`, патч-версия, тот же `package_id` и ключ; ключи синхронизируются из `<storage>/.webify/keys` в выходную папку (явный `--output`, иначе папка прошлой сборки, иначе `<storage>`). В ответе те же поля, что у `build`, плюс `updated`, `previous_version_code`, `previous_version_name` |
| `webify-cli help` | Справка (`USAGE`); алиасы `--help`, `-h` |

В JSON-запросе `build` обязательны только `app_name` и `source` (URL,
HTML-строка, путь к ZIP/папке или путь к исходнику Google AI Studio / Vite);
`source_kind` (`url` / `html` / `zip` / `folder` / `google_ai_studio`) можно
опустить — он определяется автоматически, но исходник AI Studio/Vite нужно
явно передавать как `google_ai_studio`, если автоопределение приняло бы ZIP/папку
за статику. Остальные поля необязательны: `platforms`, `package_id`,
`icon_path`, `pin_code`, `orientation`, `version_name`, `version_code`,
`camera`, `microphone`, `geolocation`, `notifications`, `fullscreen`,
`allow_zoom`, `pull_to_refresh`, `allow_devtools`, `theme_color`,
`background_color`, `update_url`, `window_width`, `window_height`,
`window_resizable`, `build_mode` (устарело, оставлено для совместимости) и
`cache_dir` (по умолчанию — системная временная папка). Для headless-сборок под
Android/Node.js Mobile ядро также читает переменные `WEBIFY_NODE`,
`WEBIFY_NPM_CLI`, `WEBIFY_BUILD_DRIVER`, `WEBIFY_INTL_SHIM` и
`WEBIFY_ESBUILD_BIN` вместо вызова UniFFI `configureNodeRuntime`. Ответ — один JSON-объект в stdout:
`{"ok": true, ...}` или `{"ok": false, "error": "…"}` с кодом выхода 1;
прогресс сборки идёт в stderr.

```bash
echo '{"app_name":"Demo","source":"https://example.com","platforms":["android"]}' \
  | webify-cli build --output ~/Webify
webify-cli list --storage ~/Webify
webify-cli update --storage ~/Webify --package-id org.demo.k3f9q2 \
  --platforms android --version-name 1.0.2
webify-cli templates
```

---

## Использование ядра из Rust

```rust
use std::path::Path;
use webify_core::{build_with_progress, Platform, SourceKind};

fn main() -> webify_core::Result<()> {
    // Значения по умолчанию: package id генерируется уникальным
    // (org.<slug>.<случайный суффикс>), версия 1.0.0,
    // тема #006A60, окно 1280×800, включены все платформы.
    let mut request = webify_core::ffi::new_build_request("Моё приложение".into());
    request.source_kind = SourceKind::Zip;
    request.source = "export-from-ai-studio.zip".into();
    request.icon_path = Some("my-icon.png".into());
    request.platforms = vec![Platform::Android, Platform::Windows, Platform::Linux, Platform::MacOs];

    // progress(этап, процент) вызывается по ходу сборки.
    let report = build_with_progress(&request, Path::new("out"), |stage, percent| {
        eprintln!("{stage}: {percent}%");
    })?;

    for artifact in &report.artifacts {
        println!("{} — {} байт", artifact.path, artifact.size_bytes);
    }
    Ok(())
}
```

Полезные модули:

- `webify_core::config::AppConfig` — конфигурация и `to_json_pretty()`;
- `webify_core::source::{extract, offline_fallback_page}` — извлечение исходников;
- `webify_core::templates::{templates_status, base_template_apk, runner_linux, ...}`;
- `webify_core::signing::load_or_create_identity` — самоподписанный ECDSA P-256
  ключ и сертификат приложения (создаются для каждого уникального `package_id` в
  папке результата и переиспользуются для обновлений APK).

### Android / Kotlin через UniFFI

Экспортированные функции (`core-rust/src/ffi.rs`):

- `app_version(): String`
- `templates_status(): TemplateStatus` — какие шаблоны встроены в эту сборку `.so`
- `new_build_request(app_name: String): BuildRequest` — запрос со значениями по умолчанию
- `build_app(request: BuildRequest, output_dir: String): BuildReport` — сборка
- `list_saved_projects(storage_dir: String): Vec<SavedProject>` — сохранённые проекты
- `prepare_update_request(project: SavedProject): BuildRequest` — запрос на обновление
- `delete_saved_project(storage_dir: String, package_id: String, delete_keys: bool)`
- `export_project_bundle(storage_dir: String, package_id: String, bundle_path: String): String`
- `import_project_bundle(storage_dir: String, bundle_path: String): SavedProject`

Типы `BuildRequest`, `BuildReport`, `BuildArtifact`, `SavedProject`, `TemplateStatus`, перечисления
`SourceKind`, `Platform` и ошибка `WebifyError` экспортируются в Kotlin как records,
enums и flat error. Биндинги генерируются командой:

```bash
cargo run --release -p webify-core --features cli --bin uniffi-bindgen -- \
  generate --library dist/jniLibs/arm64-v8a/libwebify_core.so \
  --language kotlin --out-dir dist/uniffi-kotlin
```

В CI это делает job `rust-android-libs` (артефакты `webify-kotlin-bindings` и
`webify-jni-libs`). Для работы сгенерированного Kotlin-кода на Android нужна
зависимость JNA (`net.java.dev.jna:jna`).

---

## `app_config.json`

Один и тот же файл пишется в APK (`assets/app_config.json`) и в ZIP-оверлей десктопа
(`app_config.json`). Схема версии 1:

```json
{
  "schema_version": 1,
  "app_name": "Моё приложение",
  "package_id": "org.moeprilozhenie.k3f9q2",
  "version_name": "1.0.0",
  "version_code": 1,
  "source_kind": "zip",
  "launch_mode": "local",
  "start_url": "",
  "entry": "index.html",
  "theme_color": "#006A60",
  "background_color": "#F4FBF7",
  "status_bar_color": "#006A60",
  "navigation_bar_color": "#00382F",
  "fullscreen": false,
  "allow_zoom": false,
  "pull_to_refresh": true,
  "allow_devtools": false,
  "open_external_links_in_browser": true,
  "pin_code": "",
  "permissions": {
    "camera": false,
    "microphone": false,
    "geolocation": false,
    "notifications": false,
    "clipboard": true,
    "downloads": true
  },
  "android": { "orientation": "auto" },
  "desktop": {
    "width": 1280, "height": 800,
    "min_width": 360, "min_height": 480,
    "resizable": true, "center": true, "always_on_top": false
  },
  "update": { "url": "" }
}
```

`launch_mode`: `url` (открывать `start_url`, если сайт недоступен — локальная
заглушка) или `local` (файлы из `assets/www/` / `www/` внутри оверлея).
`android.orientation`: `auto` | `portrait` | `landscape` | `sensor`.
`update.url`: ссылка на JSON-манифест обновлений (`http`/`https`; пусто —
проверка обновлений выключена), см. следующий раздел.

---

## Обновления собранных приложений

Если в `BuildRequest.update_url` (в сборщиках — поле «Манифест обновлений», в
`app_config.json` — `update.url`) указана ссылка на JSON-манифест, собранное
приложение при запуске проверяет его и предлагает установить версию с большим
`version_code`. Пустая строка — проверка выключена.

Когда `update_url` задан, ядро пишет в папку результатов заготовку
`webify-update.json` с реальными SHA-256 файлов; для macOS рядом собирается
`<slug>-macos.zip` с `.app`-бандлом (его SHA-256 тоже уже в манифесте). Перед
публикацией замените имена файлов в `url` на прямые ссылки хостинга
(относительные ссылки разрешаются от адреса манифеста), при желании заполните
`notes` и выложите манифест по адресу `update.url`:

```json
{
  "schema_version": 1,
  "version_name": "1.2.0",
  "version_code": 12,
  "notes": "Что нового в этой версии",
  "platforms": {
    "android": { "url": "https://example.com/app-1.2.0.apk", "sha256": "…" },
    "windows": { "url": "https://example.com/App.exe", "sha256": "…" },
    "linux":   { "url": "https://example.com/App-linux-x86_64", "sha256": "…" },
    "macos":   { "url": "https://example.com/App-macos.zip", "sha256": "…" }
  }
}
```

- `version_code` должен быть больше установленного, иначе предложение не появится;
- `sha256` (hex, регистр не важен) необязателен, но если задан, скачанный файл
  сверяется с ним до установки;
- приложение берёт только запись своей платформы: `android`, `windows`, `linux`
  или `macos`.

Как ставится обновление:

- **Android** — диалог «Доступно обновление»; после согласия APK скачивается в
  кэш, проверяется SHA-256 и package id, затем отдаётся системному установщику
  через `FileProvider` (`<package_id>.webify.update`). На Android 8+ приложение
  один раз попросит разрешение «Установка неизвестных приложений» (разрешение
  `REQUEST_INSTALL_PACKAGES` уже добавлено в шаблон). Обновление ставится поверх
  только с тем же package id и тем же ключом подписи: ключи ядро хранит в
  `<output_dir>/.webify/keys/<package_id>.*`, поэтому следующую версию собирайте
  в ту же папку результатов.
- **Windows** — оверлей с версией и заметками; после согласия EXE скачивается,
  проверяется и подменяется `.cmd`-скриптом после выхода приложения, которое
  затем запускается заново.
- **Linux** — исполняемый файл (или AppImage, если задана переменная `APPIMAGE`)
  атомарно заменяется на месте, приложение перезапускается; папка с файлом
  должна быть доступна на запись.
- **macOS** — скачивается `<slug>-macos.zip`, распаковывается; скрипт
  дожидается выхода приложения, заменяет `.app`, снимает quarantine
  (`xattr -dr com.apple.quarantine`) и открывает обновлённый бандл. Если `.app`
  лежит в недоступной для записи папке, замена не удастся.

---

## Сайт Webify (`site/`)

Лендинг проекта — один самодостаточный файл `site/index.html`: CSS, JavaScript и
иконка (data-URI) встроены внутрь, внешних файлов и CDN нет. Поэтому его можно
открыть двойным кликом, положить на любой хостинг или раздать через GitHub Pages
как есть.

```bash
python3 -m http.server 8080 -d site   # http://localhost:8080
```

Оформление — Material 3 Expressive в фирменном `#006A60`: тёмная тема по
умолчанию и переключатель светлой (выбор запоминается в `localStorage`),
крупная типографика, пилюльные кнопки с морфингом формы, `prefers-reduced-motion`,
видимые фокус-кольца, мобильное меню и аккордеон FAQ. В hero — интерактивный
макет телефона с переключателем ориентации («Авто» / «Портрет» / «Альбомная»),
блоки возможностей, шагов, платформ, FAQ и CTA со ссылками на GitHub.

---

## Ограничения

- **Android-подпись** — только APK Signature Scheme v2 с самоподписанным ключом
  ECDSA P-256, который создаётся в папке результата для каждого уникального
  `package_id` (`<output_dir>/.webify/keys/<package_id>.p8` и `.crt.der`, Subject
  `CN=<package_id>`, случайный серийный номер) и затем переиспользуется: новые
  версии, собранные в том же `outputDir` с тем же `package_id`, подписываются тем
  же сертификатом и ставятся поверх старой. Храните эту папку (и ключи) — без неё
  обновить установленное приложение не получится. AAB, v3/v4 и Play App Signing не
  поддерживаются.
- **Шаблоны не в git.** Без CI или ручной сборки шаблонов ядро вернёт
  `WebifyError::Template`. Ветка `Url` работает и без них (заглушка встраивается в
  исходники), но сборка APK/EXE всё равно требует соответствующего шаблона.
- **URL-режим** не скачивает сайт: страница открывается в WebView по сети, поэтому
  офлайн не работает (кроме локальной заглушки). Некоторые сайты могут ограничивать
  открытие во встроенном браузере.
- **Windows** требует установленный WebView2 Runtime (есть в Windows 10/11 по
  умолчанию); «голый» раннер может не иметь иконки, пока ядро не запатчит ресурсы.
- **Linux** требует системные библиотеки WebKitGTK 4.1 (`libwebkit2gtk-4.1-0`);
  раннер собран на Ubuntu 22.04 (glibc ≥ 2.35), для более старых дистрибутивов
  пересоберите его.
- **macOS**: бандл не подписан и не нотаризован — при первом запуске может
  понадобиться «Открыть» через контекстное меню или снять карантин
  (`xattr -dr com.apple.quarantine MyApp.app`).
- **`desktop-app`** требует системный WebView2/WebKitGTK/WKWebView (как и раннеры
  выше); крейт `tauri` и плагин диалогов на момент написания не компилировались в
  этом окружении (нет GTK/WebKitGTK), проверка — статическая и через CI.
- **`android-app`** без jniLibs и сгенерированных Kotlin-биндингов UniFFI не
  компилируется (их кладёт CI); для работы Kotlin-кода нужна библиотека JNA.
  При отсутствии нативной библиотеки приложение не падает, а показывает понятную
  ошибку в интерфейсе. Интерфейс переведён на английский, русский, украинский,
  казахский и испанский; текст ошибок, приходящих из ядра или из `Core.kt` при
  отсутствии нативной библиотеки, может оставаться на русском.
- **Сборка Google AI Studio / Vite** требует интернет во время сборки:
  `npm install` скачивает зависимости проекта (а на Android — ещё и
  подходящий пакет `@rollup/wasm-node`). Готовая сборка `www/` работает
  офлайн. Статическим ZIP/папке Node.js и сеть не нужны.

---

## Иконки и Material 3 Expressive

- Фирменный стиль: тёмно-хвойный `#00382F` → `#006A60` → `#26A69A`, искра `#E8F5A2`,
  squircle `rx=128`, орбита и знак W из двух капсул (`assets/webify-icon.svg`).
- `scripts/gen_icons.py` генерирует PNG 16–1024, `icon.ico`, `icon.icns` и Android
  `mipmap-*` (legacy, round, adaptive foreground, monochrome) из SVG. Нужны Pillow и
  один из рендереров: CairoSVG, `rsvg-convert` или Inkscape.
- Демо-страницы шаблонов (Android `assets/www/index.html`, desktop
  `fallback.html` и локальная заглушка `offline_fallback_page` в `source.rs`)
  самодостаточны (без внешних шрифтов, скриптов и картинок), поддерживают светлую и
  тёмную темы, `prefers-reduced-motion: reduce`, фокус-кольца и `aria-live`.
- Справочник по токенам, форме и motion-рецептам — локальный скилл
  Material 3 Expressive (`.opencode/skills/`, в репозиторий не входит).

## Лицензия

MIT — см. [LICENSE](LICENSE).
