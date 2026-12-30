// Minimal Intl polyfill for the Node.js Mobile build on Android, where the
// embedded V8 is compiled without ICU. Loaded via NODE_OPTIONS=--require.
if (typeof globalThis.Intl === 'undefined') {
  const pad = (n, l = 2) => String(n).padStart(l, '0');

  class NumberFormat {
    constructor(locale, opts = {}) {
      this.opts = opts || {};
    }
    format(n) {
      const opts = this.opts;
      const min = opts.minimumFractionDigits || 0;
      const max = opts.maximumFractionDigits == null ? 3 : opts.maximumFractionDigits;
      let s = Number(n).toFixed(Math.max(0, Math.min(20, max)));
      if (min > 0) {
        const [a, b = ''] = s.split('.');
        s = a + '.' + (b + '0'.repeat(min)).slice(0, min);
      }
      return s;
    }
    formatToParts(n) {
      return [{ type: 'literal', value: this.format(n) }];
    }
    resolvedOptions() {
      return {
        locale: 'en',
        minimumFractionDigits: this.opts.minimumFractionDigits || 0,
        maximumFractionDigits:
          this.opts.maximumFractionDigits == null ? 3 : this.opts.maximumFractionDigits,
      };
    }
  }

  class DateTimeFormat {
    constructor(locale, opts = {}) {
      this.opts = opts || {};
    }
    format(d = new Date()) {
      const x = d instanceof Date ? d : new Date(d);
      const o = this.opts;
      if (o.timeStyle || o.hour || o.minute || o.second) {
        return `${pad(x.getHours())}:${pad(x.getMinutes())}:${pad(x.getSeconds())}`;
      }
      return `${x.getFullYear()}-${pad(x.getMonth() + 1)}-${pad(x.getDate())}`;
    }
    formatToParts(d = new Date()) {
      return [{ type: 'literal', value: this.format(d) }];
    }
    resolvedOptions() {
      return { locale: 'en', timeZone: 'UTC' };
    }
  }

  class Collator {
    constructor(locale, opts = {}) {
      this.opts = opts || {};
    }
    compare(a, b) {
      const x = String(a);
      const y = String(b);
      if (this.opts.sensitivity === 'base') {
        const xb = x.toLowerCase();
        const yb = y.toLowerCase();
        return xb < yb ? -1 : xb > yb ? 1 : 0;
      }
      return x < y ? -1 : x > y ? 1 : 0;
    }
    resolvedOptions() {
      return { locale: 'en', usage: 'sort', sensitivity: 'variant' };
    }
  }

  class PluralRules {
    select(n) {
      return Number(n) === 1 ? 'one' : 'other';
    }
    resolvedOptions() {
      return { locale: 'en', type: 'cardinal' };
    }
  }

  class RelativeTimeFormat {
    format(n, unit) {
      return `${n} ${unit}${Math.abs(Number(n)) === 1 ? '' : 's'}`;
    }
  }

  class ListFormat {
    format(parts) {
      return parts.join(', ');
    }
  }

  class Locale {
    constructor(tag = 'en') {
      this.language = String(tag).split('-')[0];
      this.baseName = String(tag);
    }
    toString() {
      return this.baseName;
    }
  }

  globalThis.Intl = {
    NumberFormat,
    DateTimeFormat,
    Collator,
    PluralRules,
    RelativeTimeFormat,
    ListFormat,
    Locale,
  };
}
