/* Webify — лендинг: тема, мобильное меню, демо ориентации, появление блоков. */
(function () {
  'use strict';

  var THEME_KEY = 'webify.site.theme';
  var root = document.documentElement;

  function safeGet(key) {
    try { return window.localStorage.getItem(key) || ''; } catch (e) { return ''; }
  }

  function safeSet(key, value) {
    try { window.localStorage.setItem(key, value); } catch (e) { /* приватный режим */ }
  }

  // -----------------------------------------------------------------
  // Тема: тёмная по умолчанию, выбор запоминается.
  // -----------------------------------------------------------------
  function applyTheme(theme) {
    root.setAttribute('data-theme', theme === 'light' ? 'light' : 'dark');
    var meta = document.querySelector('meta[name="theme-color"]');
    if (meta) meta.setAttribute('content', theme === 'light' ? '#F5FBF8' : '#0E1513');
  }

  var savedTheme = safeGet(THEME_KEY);
  applyTheme(savedTheme === 'light' ? 'light' : 'dark');

  var themeToggle = document.getElementById('theme-toggle');
  if (themeToggle) {
    themeToggle.addEventListener('click', function () {
      var next = root.getAttribute('data-theme') === 'light' ? 'dark' : 'light';
      applyTheme(next);
      safeSet(THEME_KEY, next);
      themeToggle.setAttribute('aria-label', next === 'light' ? 'Включить тёмную тему' : 'Включить светлую тему');
    });
  }

  // -----------------------------------------------------------------
  // Мобильное меню
  // -----------------------------------------------------------------
  var navToggle = document.getElementById('nav-toggle');
  var nav = document.getElementById('primary-nav');

  function setNav(open) {
    if (!nav || !navToggle) return;
    nav.classList.toggle('is-open', open);
    navToggle.setAttribute('aria-expanded', open ? 'true' : 'false');
    navToggle.setAttribute('aria-label', open ? 'Закрыть меню' : 'Открыть меню');
  }

  if (navToggle && nav) {
    navToggle.addEventListener('click', function () {
      setNav(!nav.classList.contains('is-open'));
    });

    nav.addEventListener('click', function (event) {
      var link = event.target.closest ? event.target.closest('a') : null;
      if (link) setNav(false);
    });

    document.addEventListener('click', function (event) {
      if (!nav.classList.contains('is-open')) return;
      if (nav.contains(event.target) || navToggle.contains(event.target)) return;
      setNav(false);
    });

    document.addEventListener('keydown', function (event) {
      if (event.key === 'Escape' && nav.classList.contains('is-open')) {
        setNav(false);
        navToggle.focus();
      }
    });

    window.addEventListener('resize', function () {
      if (window.innerWidth > 860) setNav(false);
    });
  }

  // -----------------------------------------------------------------
  // Демо ориентации: переключаем мокап телефона
  // -----------------------------------------------------------------
  var phone = document.getElementById('phone-preview');
  var caption = document.getElementById('mock-caption');
  var orientButtons = document.querySelectorAll('#orient-buttons .seg-btn');
  var ORIENT_CAPTIONS = {
    auto: 'Авто · следует датчику устройства',
    portrait: 'Портрет · 1080 × 2400',
    landscape: 'Альбомная · 2400 × 1080'
  };

  function setOrientation(mode) {
    if (!phone) return;
    var resolved = mode === 'landscape' ? 'landscape' : 'portrait';
    phone.setAttribute('data-orientation', resolved);
    phone.setAttribute('data-mode', mode);
    if (caption) caption.textContent = ORIENT_CAPTIONS[mode] || ORIENT_CAPTIONS.auto;
    if (orientButtons && orientButtons.length) {
      Array.prototype.forEach.call(orientButtons, function (btn) {
        var active = btn.getAttribute('data-orient') === mode;
        btn.classList.toggle('is-active', active);
        btn.setAttribute('aria-pressed', active ? 'true' : 'false');
      });
    }
  }

  if (orientButtons && orientButtons.length) {
    Array.prototype.forEach.call(orientButtons, function (btn) {
      btn.addEventListener('click', function () {
        setOrientation(btn.getAttribute('data-orient') || 'auto');
      });
    });
  }

  // -----------------------------------------------------------------
  // Появление секций при прокрутке (уважает reduced motion)
  // -----------------------------------------------------------------
  var reduceMotion = window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  var revealNodes = document.querySelectorAll('.reveal');

  if (reduceMotion || typeof window.IntersectionObserver !== 'function') {
    Array.prototype.forEach.call(revealNodes, function (el) {
      el.classList.add('is-visible');
    });
  } else {
    var observer = new IntersectionObserver(
      function (entries) {
        entries.forEach(function (entry) {
          if (entry.isIntersecting) {
            entry.target.classList.add('is-visible');
            observer.unobserve(entry.target);
          }
        });
      },
      { rootMargin: '0px 0px -8% 0px', threshold: 0.08 }
    );

    Array.prototype.forEach.call(revealNodes, function (el, index) {
      // Небольшая каскадная задержка внутри одной сетки
      var parent = el.parentElement;
      var siblings = parent ? parent.querySelectorAll(':scope > .reveal') : [el];
      var pos = Array.prototype.indexOf.call(siblings, el);
      if (pos > 0) el.style.transitionDelay = Math.min(pos * 45, 220) + 'ms';
      observer.observe(el);
    });
  }

  // -----------------------------------------------------------------
  // FAQ: открываем один вопрос за раз (аккордеон)
  // -----------------------------------------------------------------
  var faqItems = document.querySelectorAll('.faq-item');
  Array.prototype.forEach.call(faqItems, function (item) {
    item.addEventListener('toggle', function () {
      if (!item.open) return;
      Array.prototype.forEach.call(faqItems, function (other) {
        if (other !== item && other.open) other.open = false;
      });
    });
  });
})();
