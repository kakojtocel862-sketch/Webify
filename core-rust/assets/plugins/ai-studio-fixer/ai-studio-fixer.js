/* Webify plugin: ai-studio-fixer — makes exported AI Studio pages behave in a WebView. */
(function () {
  'use strict';
  var settings = (window.__WEBIFY_PLUGINS__ || []).filter(function (p) { return p && p.id === 'ai-studio-fixer'; })[0] || {};
  settings = settings.settings || {};
  var root = document.documentElement;
  if (!root) return;
  root.setAttribute('data-webify-ai-studio-fixer', '1');
  if (settings.safeArea !== false) root.setAttribute('data-webify-safe-area', '1');

  function fixViewport() {
    if (settings.fixViewport === false) return;
    var meta = document.querySelector('meta[name="viewport"]');
    if (!meta) {
      meta = document.createElement('meta');
      meta.setAttribute('name', 'viewport');
      (document.head || root).appendChild(meta);
    }
    var content = meta.getAttribute('content') || '';
    if (content.indexOf('viewport-fit=cover') === -1) {
      meta.setAttribute('content', (content ? content + ', ' : '') + 'viewport-fit=cover');
    }
    if (content.indexOf('interactive-widget') === -1) {
      meta.setAttribute('content', meta.getAttribute('content') + ', interactive-widget=resizes-content');
    }
  }

  function setVh() {
    if (settings.fixDynamicViewport === false) return;
    var h = window.visualViewport && window.visualViewport.height ? window.visualViewport.height : window.innerHeight;
    if (h && h > 0) root.style.setProperty('--webify-vh', h + 'px');
  }

  function fixNativeControls() {
    if (settings.cleanExport === false) return;
    var controls = document.querySelectorAll('select, input, textarea, button');
    for (var i = 0; i < controls.length; i++) {
      var el = controls[i];
      if (el.dataset && el.dataset.webifyFixed) continue;
      if (el.dataset) el.dataset.webifyFixed = '1';
      var cs = window.getComputedStyle ? window.getComputedStyle(el) : null;
      if (cs && parseFloat(cs.fontSize) < 16 && (el.tagName === 'INPUT' || el.tagName === 'TEXTAREA' || el.tagName === 'SELECT')) {
        // Prevents iOS/WebView auto-zoom when focusing form fields.
        el.style.fontSize = '16px';
      }
    }
  }

  function run() {
    try {
      fixViewport();
      setVh();
      fixNativeControls();
      // AI Studio exports sometimes mount late; keep layout variables current.
      if (window.ResizeObserver) {
        var ro = new ResizeObserver(setVh);
        ro.observe(root);
      }
    } catch (err) {
      if (window.console && console.warn) console.warn('[Webify ai-studio-fixer]', err);
    }
  }

  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', run, { once: true });
  else run();
  window.addEventListener('resize', setVh, { passive: true });
  if (window.visualViewport) window.visualViewport.addEventListener('resize', setVh, { passive: true });
  setTimeout(run, 600);
})();
