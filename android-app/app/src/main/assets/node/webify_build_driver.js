#!/usr/bin/env node
'use strict';

// Build driver for Google AI Studio / Vite projects under Node.js Mobile on
// Android. The project has already been installed by npm; this script adapts
// the installed dependencies to the mobile libnode limitations and runs Vite:
//
//  * preloads the Intl shim (normally already loaded by NODE_OPTIONS);
//  * replaces native Rollup with @rollup/wasm-node of the same version;
//  * rewrites Unicode property escapes (\p{...}) unsupported by mobile V8;
//  * points esbuild at the packaged Android binary and aligns its JS version;
//  * invokes node_modules/vite/bin/vite.js build directly.

const fs = require('fs');
const path = require('path');
const { spawnSync } = require('child_process');

const ESBUILD_TARGET_VERSION = process.env.WEBIFY_ESBUILD_VERSION || '0.25.10';

function log(message) {
  process.stderr.write(`[webify-build] ${message}\n`);
}

function fail(message) {
  const error = new Error(message);
  error.webifyBuild = true;
  throw error;
}

function readJson(file) {
  try {
    return JSON.parse(fs.readFileSync(file, 'utf8'));
  } catch (error) {
    fail(`could not read ${file}: ${error.message}`);
  }
}

function fileExists(file) {
  try {
    return fs.statSync(file).isFile();
  } catch (_) {
    return false;
  }
}

function directoryExists(dir) {
  try {
    return fs.statSync(dir).isDirectory();
  } catch (_) {
    return false;
  }
}

function loadIntlShim() {
  if (typeof globalThis.Intl !== 'undefined') return;
  const candidates = [
    process.env.WEBIFY_INTL_SHIM,
    path.join(__dirname, 'intl_shim.js'),
  ].filter(Boolean);
  for (const candidate of candidates) {
    if (fileExists(candidate)) {
      require(candidate);
      return;
    }
  }
}

function copyTree(source, target) {
  const stat = fs.lstatSync(source);
  if (stat.isDirectory()) {
    fs.mkdirSync(target, { recursive: true });
    for (const entry of fs.readdirSync(source)) {
      copyTree(path.join(source, entry), path.join(target, entry));
    }
    return;
  }
  if (stat.isSymbolicLink()) {
    const link = fs.readlinkSync(source);
    try {
      fs.symlinkSync(link, target);
    } catch (_) {
      // Ignore links that cannot be recreated on the device filesystem.
    }
    return;
  }
  fs.copyFileSync(source, target);
  try {
    fs.chmodSync(target, stat.mode);
  } catch (_) {
    // Permissions are best-effort.
  }
}

function runNpm(projectDir, toolDir, args) {
  const npmCli = process.env.WEBIFY_NPM_CLI;
  if (!npmCli || !fileExists(npmCli)) {
    fail('npm-cli.js is not configured (WEBIFY_NPM_CLI) — cannot prepare the Vite build');
  }
  const result = spawnSync(process.execPath, [npmCli, ...args], {
    cwd: toolDir,
    env: process.env,
    stdio: ['ignore', 'pipe', 'pipe'],
    encoding: 'utf8',
  });
  if (result.error) {
    fail(`failed to run npm: ${result.error.message}`);
  }
  if (result.status !== 0) {
    const output = `${result.stderr || ''}${result.stdout || ''}`.trim().slice(-1200);
    fail(`npm ${args.join(' ')} failed: ${output}`);
  }
}

function prepareRollupWasm(projectDir) {
  const rollupDir = path.join(projectDir, 'node_modules', 'rollup');
  if (!directoryExists(rollupDir)) return;
  const rollupPkg = readJson(path.join(rollupDir, 'package.json'));
  const wasmMarker = path.join(rollupDir, 'dist', 'wasm-node', 'bindings_wasm_bg.wasm');
  if (fileExists(wasmMarker)) {
    log(`Rollup ${rollupPkg.version} already uses the WASM build`);
    return;
  }
  const version = String(rollupPkg.version || '').trim();
  if (!version) fail('installed Rollup has no version');

  const toolDir = path.join(projectDir, '.webify-tools', 'rollup-wasm');
  fs.mkdirSync(toolDir, { recursive: true });
  fs.writeFileSync(
    path.join(toolDir, 'package.json'),
    JSON.stringify({ name: 'webify-rollup-wasm', private: true, version: '1.0.0' }),
  );
  log(`installing @rollup/wasm-node@${version}`);
  runNpm(projectDir, toolDir, [
    'install',
    '--ignore-scripts',
    '--no-audit',
    '--no-fund',
    '--no-package-lock',
    '--loglevel=error',
    `@rollup/wasm-node@${version}`,
  ]);
  const packageDir = path.join(toolDir, 'node_modules', '@rollup', 'wasm-node');
  if (!directoryExists(packageDir)) {
    fail(`@rollup/wasm-node@${version} was not installed`);
  }
  fs.rmSync(rollupDir, { recursive: true, force: true });
  fs.mkdirSync(rollupDir, { recursive: true });
  copyTree(packageDir, rollupDir);
  if (!fileExists(wasmMarker)) {
    fail('@rollup/wasm-node package does not contain the WASM binary');
  }
  log(`replaced native Rollup ${version} with @rollup/wasm-node`);
}

function patchEsbuild(projectDir) {
  const esbuildDir = path.join(projectDir, 'node_modules', 'esbuild');
  if (!directoryExists(esbuildDir)) {
    log('esbuild is not installed as a direct dependency');
    return;
  }
  const binary = process.env.ESBUILD_BINARY_PATH || process.env.WEBIFY_ESBUILD_BIN || '';
  if (!binary || !fileExists(binary)) {
    fail('the bundled esbuild binary is missing (ESBUILD_BINARY_PATH)');
  }
  const pkg = readJson(path.join(esbuildDir, 'package.json'));
  const oldVersion = String(pkg.version || '').trim();
  const mainFile = path.join(esbuildDir, 'lib', 'main.js');
  if (!fileExists(mainFile)) return;
  if (oldVersion && oldVersion !== ESBUILD_TARGET_VERSION) {
    const source = fs.readFileSync(mainFile, 'utf8');
    const needle = `"${oldVersion}"`;
    const replacement = `"${ESBUILD_TARGET_VERSION}"`;
    if (source.includes(needle)) {
      fs.writeFileSync(mainFile, source.split(needle).join(replacement));
      log(`patched esbuild ${oldVersion} JS wrapper to match binary ${ESBUILD_TARGET_VERSION}`);
    }
  }
}

// Unicode property escapes are unavailable in the ICU-less mobile V8. These
// replacements cover the expressions used by Vite's bundled acorn and Rollup.
const UNICODE_PATCHES = [
  ['\\p{Surrogate}', '\\uD800-\\uDFFF'],
  ['\\p{ID_Start}', 'A-Za-z_$'],
  ['\\p{ID_Continue}', 'A-Za-z0-9_$'],
  ['\\p{Ll}', 'a-z'],
  ['\\p{Lu}', 'A-Z'],
  ['\\p{L}', 'A-Za-z'],
  ['\\p{Nl}', '0-9'],
  ['\\p{Nd}', '0-9'],
  ['\\p{M}', 'A-Za-z'],
  ['\\p{Zs}', ' '],
  ['\\p{Z}', ' '],
  ['\\p{Cc}', '\\x00-\\x1f\\x7f'],
  ['\\p{C}', '\\x00-\\x1f\\x7f'],
  ['\\p{Pc}', '_'],
  ['\\p{P}', '!-/:-@\\[-`{-~'],
];

function patchUnicodeFile(file) {
  let source;
  try {
    source = fs.readFileSync(file, 'utf8');
  } catch (_) {
    return false;
  }
  if (!source.includes('\\p{')) return false;
  let patched = source;
  for (const [from, to] of UNICODE_PATCHES) {
    if (patched.includes(from)) patched = patched.split(from).join(to);
  }
  if (patched !== source) {
    fs.writeFileSync(file, patched);
    return true;
  }
  return false;
}

function patchUnicodeTree(root, counters) {
  if (!directoryExists(root)) return;
  const stack = [root];
  while (stack.length) {
    const dir = stack.pop();
    let entries;
    try {
      entries = fs.readdirSync(dir, { withFileTypes: true });
    } catch (_) {
      continue;
    }
    for (const entry of entries) {
      const full = path.join(dir, entry.name);
      if (entry.isDirectory()) {
        stack.push(full);
      } else if (entry.isFile() && /\.(?:js|mjs|cjs)$/i.test(entry.name)) {
        if (patchUnicodeFile(full)) counters.files += 1;
      }
    }
  }
}

function patchUnicode(projectDir) {
  const counters = { files: 0 };
  const modules = path.join(projectDir, 'node_modules');
  patchUnicodeTree(path.join(modules, 'vite'), counters);
  patchUnicodeTree(path.join(modules, 'rollup'), counters);
  patchUnicodeTree(path.join(modules, '@vitejs'), counters);
  if (counters.files > 0) {
    log(`patched Unicode property escapes in ${counters.files} file(s)`);
  }
}

function runVite(projectDir) {
  const viteDir = path.join(projectDir, 'node_modules', 'vite');
  if (!directoryExists(viteDir)) {
    fail('vite is not installed in node_modules');
  }
  const bin = path.join(viteDir, 'bin', 'vite.js');
  if (!fileExists(bin)) {
    fail('node_modules/vite/bin/vite.js is missing');
  }
  log('running Vite production build');
  const result = spawnSync(process.execPath, [bin, 'build'], {
    cwd: projectDir,
    env: process.env,
    stdio: 'inherit',
  });
  if (result.error) {
    fail(`failed to start Vite: ${result.error.message}`);
  }
  if (result.status !== 0) {
    fail(`Vite build exited with code ${result.status == null ? 'unknown' : result.status}`);
  }
}

function main() {
  loadIntlShim();
  const projectDir = path.resolve(process.argv[2] || process.cwd());
  if (!directoryExists(projectDir)) {
    fail(`project directory does not exist: ${projectDir}`);
  }
  const pkgFile = path.join(projectDir, 'package.json');
  if (!fileExists(pkgFile)) {
    fail('package.json not found in the project directory');
  }
  // Ensure the Intl shim is loaded in every child Node process too.
  const shim = process.env.WEBIFY_INTL_SHIM || path.join(__dirname, 'intl_shim.js');
  if (fileExists(shim)) {
    process.env.WEBIFY_INTL_SHIM = shim;
    if (!String(process.env.NODE_OPTIONS || '').includes(shim)) {
      const options = String(process.env.NODE_OPTIONS || '').trim();
      process.env.NODE_OPTIONS = `${options}${options ? ' ' : ''}--require ${shim}`;
    }
  }
  prepareRollupWasm(projectDir);
  patchEsbuild(projectDir);
  patchUnicode(projectDir);
  runVite(projectDir);
}

try {
  main();
} catch (error) {
  if (error && error.webifyBuild) {
    process.stderr.write(`[webify-build] error: ${error.message}\n`);
  } else {
    process.stderr.write(
      `[webify-build] error: ${error && error.stack ? error.stack : String(error)}\n`,
    );
  }
  process.exit(1);
}
