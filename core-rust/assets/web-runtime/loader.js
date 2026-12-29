/* Webify runtime for Google AI Studio / Vite source exports.
 * Runs in the generated app's WebView, transpiles TS/TSX with the embedded
 * Babel standalone and resolves bare packages through esm.sh. */
(function () {
  'use strict';

  var WHITE_EXT = ['', '.tsx', '.ts', '.jsx', '.js', '.mjs', '.cjs', '.json'];
  var FALLBACK_EXT = ['/index.tsx', '/index.ts', '/index.jsx', '/index.js', '/index.mjs'];
  var ASSET_EXT = /\.(png|jpe?g|gif|webp|svg|ico|bmp|avif|woff2?|ttf|otf|eot|mp3|mp4|webm|wav|ogg|wasm)$/i;

  var textCache = new Map();
  var urlCache = new Map();
  var pkgDeps = {};
  var env = Object.assign({ MODE: 'production', DEV: false, PROD: true }, window.__WEBIFY_ENV__ || {});

  window.__WEBIFY_ENV__ = env;
  window.process = window.process || {};
  window.process.env = Object.assign({}, env, window.process.env || {});

  function showError(err) {
    var message = err && err.message ? err.message : String(err);
    if (window.console && console.error) console.error('[Webify runtime]', err);
    var box = document.createElement('div');
    box.setAttribute('style', [
      'position:fixed', 'inset:0', 'z-index:2147483647', 'display:flex',
      'align-items:center', 'justify-content:center', 'padding:24px',
      'background:#111', 'color:#ffd9dc', 'font:15px/1.45 system-ui,sans-serif',
      'text-align:center', 'box-sizing:border-box'
    ].join(';'));
    box.textContent = 'Не удалось запустить приложение: ' + message;
    (document.body || document.documentElement).appendChild(box);
  }

  function normalizePath(basePath, spec) {
    var combined;
    if (spec.charAt(0) === '/') combined = spec.slice(1);
    else {
      var base = basePath || '';
      var slash = base.lastIndexOf('/');
      var dir = slash >= 0 ? base.slice(0, slash) : '';
      combined = (dir ? dir + '/' : '') + spec;
    }
    var out = [];
    var parts = combined.split('/');
    for (var i = 0; i < parts.length; i++) {
      var seg = parts[i];
      if (!seg || seg === '.') continue;
      if (seg === '..') out.pop();
      else out.push(seg);
    }
    return out.join('/');
  }

  function cleanSpec(spec) {
    return spec.split('?')[0].split('#')[0];
  }

  function fetchText(path) {
    if (textCache.has(path)) return textCache.get(path);
    var url = '/' + path.split('/').map(encodeURIComponent).join('/');
    var promise = fetch(url, { cache: 'no-store' }).then(function (res) {
      if (!res.ok) throw new Error('HTTP ' + res.status + ' для /' + path);
      return res.text();
    });
    textCache.set(path, promise);
    return promise;
  }

  function tryFetchText(path) {
    var url = '/' + path.split('/').map(encodeURIComponent).join('/');
    return fetch(url, { cache: 'no-store' }).then(function (res) {
      if (!res.ok) return null;
      return res.text();
    }).catch(function () { return null; });
  }

  function resolveLocal(spec, importerPath) {
    var clean = cleanSpec(spec);
    var base = normalizePath(importerPath, clean);
    var candidates = [];
    if (/\.[a-z0-9]+$/i.test(base) || ASSET_EXT.test(base)) {
      candidates.push(base);
    } else {
      for (var i = 0; i < WHITE_EXT.length; i++) candidates.push(base + WHITE_EXT[i]);
      for (var j = 0; j < FALLBACK_EXT.length; j++) candidates.push(base + FALLBACK_EXT[j]);
    }
    var index = 0;
    function next() {
      if (index >= candidates.length) {
        return Promise.reject(new Error('Не найден модуль «' + spec + '» (импорт из /' + importerPath + ')'));
      }
      var candidate = candidates[index++];
      return tryFetchText(candidate).then(function (text) {
        if (text === null) return next();
        textCache.set(candidate, Promise.resolve(text));
        return { path: candidate, text: text };
      });
    }
    return next();
  }

  function packageParts(spec) {
    var parts = spec.split('/');
    var name, sub;
    if (spec.charAt(0) === '@' && parts.length >= 2) {
      name = parts.slice(0, 2).join('/');
      sub = parts.slice(2).join('/');
    } else {
      name = parts[0];
      sub = parts.slice(1).join('/');
    }
    return { name: name, sub: sub };
  }

  function bareToUrl(spec) {
    var q = spec.indexOf('?');
    var query = q >= 0 ? spec.slice(q) : '';
    var bare = q >= 0 ? spec.slice(0, q) : spec;
    var info = packageParts(bare);
    var version = pkgDeps[info.name];
    var ver = '';
    if (version) {
      version = String(version).trim();
      var m = /^(?:[\^~v=<>]*\s*)?(\d+(?:\.\d+){0,2}(?:-[0-9A-Za-z.-]+)?)/.exec(version);
      if (m) ver = '@' + m[1];
    }
    return 'https://esm.sh/' + info.name + ver + (info.sub ? '/' + info.sub : '') + (query || '');
  }

  function transformModule(text, path) {
    var lower = path.toLowerCase();
    var isTs = /\.(tsx?|mts|cts)$/.test(lower);
    var isJsx = /\.(jsx|tsx)$/.test(lower);
    var presets = [];
    if (isTs) {
      presets.push(['typescript']);
    }
    if (isJsx) {
      presets.push(['react', { runtime: 'automatic', development: false }]);
    }
    var code = text;
    if (!presets.length) return Promise.resolve(code);

    var out;
    try {
      out = window.Babel.transform(code, {
        filename: path,
        presets: presets,
        sourceType: 'module',
        comments: false,
        compact: false
      }).code;
    } catch (err) {
      return Promise.reject(new Error('Ошибка компиляции /' + path + ': ' + (err && err.message ? err.message : err)));
    }
    out = out.replace(/import\.meta\.env/g, 'window.__WEBIFY_ENV__');
    return Promise.resolve(out);
  }

  function collectSpecifiers(code) {
    var specs = [];
    var seen = new Set();
    var patterns = [
      /(^|[;\n])\s*(?:import|export)\b[^;]*?\bfrom\s*(['"])([^'"]+)\2/g,
      /(^|[;\n])\s*import\s*(['"])([^'"]+)\2/g,
      /\bimport\s*\(\s*(['"])([^'"]+)\1\s*\)/g
    ];
    for (var p = 0; p < patterns.length; p++) {
      var re = patterns[p];
      var m;
      while ((m = re.exec(code)) !== null) {
        var spec = p === 2 ? m[2] : m[3];
        if (!seen.has(spec)) {
          seen.add(spec);
          specs.push(spec);
        }
      }
    }
    return specs;
  }

  function rewriteSpecifiers(code, mapping) {
    var patterns = [
      /((?:^|[;\n])\s*(?:import|export)\b[^;]*?\bfrom\s*)(['"])([^'"]+)\2/g,
      /((?:^|[;\n])\s*import\s*)(['"])([^'"]+)\2/g,
      /(\bimport\s*\(\s*)(['"])([^'"]+)\2(\s*\))/g
    ];
    // The dynamic-import pattern has a trailing group; handle it separately.
    var result = code;
    result = result.replace(patterns[0], function (match, pre, quote, spec) {
      return mapping.has(spec) ? pre + quote + mapping.get(spec) + quote : match;
    });
    result = result.replace(patterns[1], function (match, pre, quote, spec) {
      return mapping.has(spec) ? pre + quote + mapping.get(spec) + quote : match;
    });
    result = result.replace(/\bimport\s*\(\s*(['"])([^'"]+)\1\s*\)/g, function (match, quote, spec) {
      return mapping.has(spec) ? 'import(' + quote + mapping.get(spec) + quote + ')' : match;
    });
    return result;
  }

  function injectStyle(cssText) {
    var style = document.createElement('style');
    style.setAttribute('data-webify-source', '1');
    style.textContent = cssText;
    document.head.appendChild(style);
  }

  function blobUrlFromCode(code) {
    return URL.createObjectURL(new Blob([code], { type: 'text/javascript' }));
  }

  function buildModule(path) {
    if (urlCache.has(path)) return urlCache.get(path);
    var promise = (function () {
      if (path === '__webify/loader.js' || path === '__webify/babel.min.js') {
        return Promise.reject(new Error('Внутренний модуль не может быть импортирован: ' + path));
      }
      if (/\.css$/i.test(path)) {
        return fetchText(path).then(function (css) {
          // Tailwind directives are handled by the browser build loaded in index.html.
          var cleaned = css.replace(/@import\s+["']tailwindcss["'];?/g, '');
          var code = 'var s=document.createElement("style");s.setAttribute("data-webify-source","1");s.textContent=' +
            JSON.stringify(cleaned) + ';document.head.appendChild(s);export default {};';
          return blobUrlFromCode(code);
        });
      }
      if (/\.json$/i.test(path)) {
        return fetchText(path).then(function (json) {
          var value;
          try { value = JSON.parse(json); } catch (e) { value = null; }
          return blobUrlFromCode('export default ' + JSON.stringify(value) + ';');
        });
      }
      if (ASSET_EXT.test(path)) {
        return Promise.resolve(blobUrlFromCode('export default ' + JSON.stringify('/' + path) + ';'));
      }
      return fetchText(path).then(function (text) {
        return transformModule(text, path);
      }).then(function (code) {
        var specs = collectSpecifiers(code);
        return Promise.all(specs.map(function (spec) {
          return resolveImport(spec, path).then(function (url) {
            return { spec: spec, url: url };
          });
        })).then(function (pairs) {
          var mapping = new Map();
          pairs.forEach(function (pair) { mapping.set(pair.spec, pair.url); });
          return blobUrlFromCode(rewriteSpecifiers(code, mapping));
        });
      });
    })();
    urlCache.set(path, promise);
    return promise;
  }

  function resolveImport(spec, importerPath) {
    if (/^(?:https?:|data:|blob:)/i.test(spec)) return Promise.resolve(spec);
    if (spec.charAt(0) === '#' || spec.charAt(0) === '\0') {
      return Promise.reject(new Error('Неподдерживаемый импорт «' + spec + '» в /' + importerPath));
    }
    var clean = cleanSpec(spec);
    if (clean.slice(0, 2) === '@/') {
      // Common Vite alias "@" -> "/src".
      clean = '/src/' + clean.slice(2);
      spec = clean;
    }
    if (clean.charAt(0) === '/' || clean.charAt(0) === '.') {
      return resolveLocal(spec, importerPath).then(function (found) {
        return buildModule(found.path);
      });
    }
    return Promise.resolve(bareToUrl(spec));
  }

  function loadPackageJson() {
    return tryFetchText('package.json').then(function (raw) {
      if (!raw) return;
      try {
        var pkg = JSON.parse(raw);
        var deps = Object.assign({}, pkg.dependencies || {}, pkg.devDependencies || {});
        Object.keys(deps).forEach(function (name) { pkgDeps[name] = deps[name]; });
      } catch (e) { /* ignore malformed package.json */ }
    });
  }

  function start() {
    if (!window.Babel) {
      showError(new Error('встроенный транспилятор Babel не загрузился'));
      return;
    }
    var entry = window.__WEBIFY_ENTRY__ || 'src/main.tsx';
    entry = normalizePath('', entry.charAt(0) === '/' ? entry : '/' + entry);
    loadPackageJson().then(function () {
      return buildModule(entry);
    }).then(function (url) {
      return import(url);
    }).catch(function (err) {
      showError(err);
    });
  }

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', start, { once: true });
  } else {
    start();
  }
})();
