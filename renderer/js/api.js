// Shared helpers for renderer modules
function el(id) { return document.getElementById(id); }
function h(tag, cls, html) { const e = document.createElement(tag); if (cls) e.className = cls; if (html !== undefined) e.innerHTML = html; return e; }
// icon(name) -> inline SVG markup from the sprite in index.html (CSP-safe)
function icon(name, size) {
  return '<svg class="ico"' + (size ? ' style="width:' + size + 'px;height:' + size + 'px"' : '') + '><use href="#i-' + name + '"/></svg>';
}
function fmtSize(bytes) {
  if (bytes >= 1e9) return (bytes / 1e9).toFixed(2) + ' GB';
  if (bytes >= 1e6) return (bytes / 1e6).toFixed(0) + ' MB';
  if (bytes >= 1e3) return (bytes / 1e3).toFixed(0) + ' KB';
  return bytes + ' B';
}
function esc(s) { return String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;'); }
function toast(msg, type = '') {
  const t = h('div', 'toast ' + type, esc(msg));
  el('toast-wrap').appendChild(t);
  setTimeout(() => { t.style.opacity = '0'; t.style.transition = 'opacity .4s'; setTimeout(() => t.remove(), 400); }, 5200);
}
// full markdown: v4.5.0 - headings, lists, tables, links, syntax-highlighted
// code (highlight.js) and real math typesetting (KaTeX) via js/markdown.js.
// Falls back to the minimal renderer if markdown.js failed to load.
function mdToHtml(text) {
  if (window.Markdown && window.Markdown.render) return window.Markdown.render(text);
  let s = esc(text);
  s = s.replace(/```(\w*)\n?([\s\S]*?)```/g, (_, l, c) => `<pre><code>${c.replace(/\n$/, '')}</code></pre>`);
  s = s.replace(/`([^`\n]+)`/g, '<code>$1</code>');
  s = s.replace(/\*\*([^*\n]+)\*\*/g, '<b>$1</b>');
  s = s.replace(/\n/g, '<br>');
  return s;
}
window.el = el; window.h = h; window.icon = icon; window.fmtSize = fmtSize; window.esc = esc; window.toast = toast; window.mdToHtml = mdToHtml;
