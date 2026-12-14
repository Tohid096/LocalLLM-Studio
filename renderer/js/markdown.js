// Markdown renderer with syntax highlighting (highlight.js) and real math
// (KaTeX). v4.5.0: chat answers get book-style math symbols and color-coded
// code instead of raw ``` blocks and $x^2$ noise.
//
// Pipeline (XSS-safe: every character of user/model text is escaped before
// any of our own HTML is generated):
//   1. fenced code blocks  ```lang ... ```  -> placeholder tokens
//   2. display math  $$...$$  and  \[...\]  -> placeholder tokens
//   3. inline math   $...$     and  \(...\) -> placeholder tokens
//   4. block markdown: headings, hr, blockquote, tables, lists, paragraphs
//   5. inline markdown: bold, italic, strike, links, inline code
//   6. placeholders are swapped back with KaTeX / highlight.js output
(function () {
  var HLJS = window.hljs || null;
  var KATEX = window.katex || null;

  // private-use chars as placeholders - cannot collide with real content
  var CB = '\uE000'; // code block
  var DM = '\uE001'; // display math
  var IM = '\uE002'; // inline math

  function esc(s) {
    return String(s)
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;');
  }

  // ---------------------------------------------------------------- math

  function katexHtml(tex, displayMode) {
    if (!KATEX) return null;
    try {
      return KATEX.renderToString(tex, {
        displayMode: displayMode,
        throwOnError: false,
        strict: false,
        trust: false,
        output: 'html',
        errorColor: '#f87171'
      });
    } catch (e) {
      return null;
    }
  }

  function mathPlaceholderHtml(tex, displayMode) {
    var html = katexHtml(tex, displayMode);
    if (html !== null) {
      return displayMode
        ? '<span class="math-block">' + html + '</span>'
        : '<span class="math-inline">' + html + '</span>';
    }
    // KaTeX missing or failed: show the source so nothing is silently lost
    return displayMode
      ? '<code class="math-raw">$$' + esc(tex) + '$$</code>'
      : '<code class="math-raw">$' + esc(tex) + '$</code>';
  }

  // ---------------------------------------------------------------- code

  var LANG_ALIAS = {
    js: 'javascript', jsx: 'javascript', ts: 'typescript', tsx: 'typescript',
    py: 'python', rb: 'ruby', sh: 'bash', shell: 'bash', zsh: 'bash',
    ps1: 'powershell', cs: 'csharp', 'c++': 'cpp', md: 'markdown',
    yml: 'yaml', golang: 'go', rs: 'rust', node: 'javascript'
  };

  function highlightCode(code, lang) {
    if (!HLJS) return { html: esc(code), lang: lang || '' };
    var l = (lang || '').toLowerCase();
    l = LANG_ALIAS[l] || l;
    try {
      if (l && HLJS.getLanguage(l)) {
        return { html: HLJS.highlight(code, { language: l, ignoreIllegals: true }).value, lang: l };
      }
      var auto = HLJS.highlightAuto(code);
      return { html: auto.value, lang: auto.language || '' };
    } catch (e) {
      return { html: esc(code), lang: l || '' };
    }
  }

  function codeBlockHtml(code, lang) {
    var r = highlightCode(code.replace(/\n$/, ''), lang);
    var label = r.lang || (lang || 'text');
    return (
      '<div class="codeblock"><div class="cb-head"><span class="cb-lang">' + esc(label) + '</span></div>' +
      '<pre><code class="hljs">' + r.html + '</code></pre></div>'
    );
  }

  // ---------------------------------------------------------------- inline markdown

  function inlineMd(text) {
    var s = text;
    // inline code first: content inside `..` is not further processed
    s = s.replace(/`([^`\n]+)`/g, function (_, c) {
      return '<code>' + c + '</code>';
    });
    // links [text](url) - http(s) only, text stays escaped
    s = s.replace(/\[([^\]]+)\]\((https?:\/\/[^\s)]+)\)/g, function (_, t, url) {
      return '<a href="' + url + '" target="_blank" rel="noopener noreferrer">' + t + '</a>';
    });
    // bold + italic + strikethrough
    s = s.replace(/\*\*\*([^*\n]+)\*\*\*/g, '<b><i>$1</i></b>');
    s = s.replace(/\*\*([^*\n]+)\*\*/g, '<b>$1</b>');
    s = s.replace(/(^|[^*\w])\*([^*\n]+)\*(?![*\w])/g, '$1<i>$2</i>');
    s = s.replace(/(^|[^_\w])_([^_\n]+)_(?![_\w])/g, '$1<i>$2</i>');
    s = s.replace(/~~([^~\n]+)~~/g, '<s>$1</s>');
    return s;
  }

  // ---------------------------------------------------------------- block markdown

  function splitRow(line) {
    var s = line.trim();
    if (s.charAt(0) === '|') s = s.slice(1);
    if (s.slice(-1) === '|') s = s.slice(0, -1);
    return s.split('|').map(function (c) { return c.trim(); });
  }

  function renderLines(lines) {
    var out = [];
    var i = 0;
    var n = lines.length;
    var para = [];

    function flushPara() {
      if (!para.length) return;
      out.push('<p>' + para.map(inlineMd).join('<br>') + '</p>');
      para = [];
    }

    while (i < n) {
      var line = lines[i];

      // blank line ends the paragraph
      if (!line.trim()) { flushPara(); i++; continue; }

      // a line that is just a code/math block placeholder renders as a block
      if (/^[\uE000\uE001]\d+[\uE000\uE001]$/.test(line.trim())) {
        flushPara();
        out.push(line.trim());
        i++; continue;
      }

      // heading
      var hd = line.match(/^(#{1,4})\s+(.*)$/);
      if (hd) {
        flushPara();
        var lvl = hd[1].length + 2; // # -> h3 .. #### -> h6 (chat scale)
        out.push('<h' + lvl + ' class="md-h">' + inlineMd(hd[2].replace(/\s#+$/, '')) + '</h' + lvl + '>');
        i++; continue;
      }

      // horizontal rule
      if (/^\s*([-*_])\s*(\1\s*){2,}$/.test(line)) {
        flushPara();
        out.push('<hr class="md-hr">');
        i++; continue;
      }

      // blockquote (consume consecutive > lines). NOTE: lines are ESCAPED
      // at this point, so '>' arrives as '&gt;'.
      if (/^\s*&gt;/.test(line)) {
        flushPara();
        var q = [];
        while (i < n && /^\s*&gt;/.test(lines[i])) {
          q.push(lines[i].replace(/^\s*&gt;\s?/, ''));
          i++;
        }
        out.push('<blockquote class="md-quote">' + renderLines(q) + '</blockquote>');
        continue;
      }

      // table: | a | b |  followed by  | --- | --- |
      if (/^\s*\|/.test(line) && i + 1 < n && /^\s*\|?[\s:|-]+\|[\s:|-]*$/.test(lines[i + 1]) && /-/.test(lines[i + 1])) {
        flushPara();
        var headCells = splitRow(line);
        i += 2;
        var body = [];
        while (i < n && /^\s*\|/.test(lines[i])) {
          body.push(splitRow(lines[i]));
          i++;
        }
        var t = '<table class="md-table"><thead><tr>';
        for (var c = 0; c < headCells.length; c++) t += '<th>' + inlineMd(headCells[c]) + '</th>';
        t += '</tr></thead><tbody>';
        for (var r = 0; r < body.length; r++) {
          t += '<tr>';
          for (c = 0; c < headCells.length; c++) t += '<td>' + inlineMd(body[r][c] || '') + '</td>';
          t += '</tr>';
        }
        t += '</tbody></table>';
        out.push(t);
        continue;
      }

      // lists (unordered / ordered), 2-level nesting via indentation
      var ul = line.match(/^(\s*)[-*+]\s+(.*)$/);
      var ol = line.match(/^(\s*)(\d+)[.)]\s+(.*)$/);
      if (ul || ol) {
        flushPara();
        var ordered = !!ol;
        var items = [];
        while (i < n) {
          var mu = lines[i].match(/^(\s*)[-*+]\s+(.*)$/);
          var mo = lines[i].match(/^(\s*)(\d+)[.)]\s+(.*)$/);
          if (ordered && mo) {
            items.push({ indent: mo[1].length, text: mo[3] });
          } else if (!ordered && mu) {
            items.push({ indent: mu[1].length, text: mu[2] });
          } else if (/^\s{2,}\S/.test(lines[i]) && items.length) {
            // continuation line of the previous item
            items[items.length - 1].text += ' ' + lines[i].trim();
          } else {
            break;
          }
          i++;
        }
        var baseIndent = items.length ? items[0].indent : 0;
        var html = ordered ? '<ol class="md-list">' : '<ul class="md-list">';
        var inSub = false;
        for (var k = 0; k < items.length; k++) {
          var it = items[k];
          if (it.indent > baseIndent + 1 && !inSub) {
            html += ordered ? '<ol class="md-list">' : '<ul class="md-list">';
            inSub = true;
          } else if (it.indent <= baseIndent + 1 && inSub) {
            html += ordered ? '</ol>' : '</ul>';
            inSub = false;
          }
          html += '<li>' + inlineMd(it.text) + '</li>';
        }
        if (inSub) html += ordered ? '</ol>' : '</ul>';
        html += ordered ? '</ol>' : '</ul>';
        out.push(html);
        continue;
      }

      // plain paragraph line
      para.push(line);
      i++;
    }
    flushPara();
    return out.join('');
  }

  // ---------------------------------------------------------------- main

  function render(text) {
    if (text === null || text === undefined) text = '';
    var src = String(text).replace(/\r\n?/g, '\n');

    var codeBlocks = [];
    var displayMath = [];
    var inlineMaths = [];

    function codeToken(html) {
      codeBlocks.push(html);
      return '\n\n' + CB + (codeBlocks.length - 1) + CB + '\n\n';
    }

    // 1. fenced code blocks (own paragraphs, so surrounding text is kept)
    src = src.replace(/```([\w+#.-]*)\n?([\s\S]*?)```/g, function (_, lang, code) {
      return codeToken(codeBlockHtml(code, lang));
    });
    // unterminated fence at the end of a streamed answer: render as code too
    var fenceAt = src.lastIndexOf('```');
    if (fenceAt !== -1) {
      var before = src.slice(0, fenceAt);
      var rest = src.slice(fenceAt);
      if (!/^```[\w+#.-]*\n?[\s\S]*```/.test(rest)) {
        var m = rest.match(/^```([\w+#.-]*)\n?([\s\S]*)$/);
        if (m) {
          src = before + codeToken(codeBlockHtml(m[2], m[1]));
        }
      }
    }

    // 2. display math $$...$$ and \[...\]
    src = src.replace(/\$\$([\s\S]+?)\$\$/g, function (_, tex) {
      displayMath.push(mathPlaceholderHtml(tex, true));
      return '\n\n' + DM + (displayMath.length - 1) + DM + '\n\n';
    });
    src = src.replace(/\\\[([\s\S]+?)\\\]/g, function (_, tex) {
      displayMath.push(mathPlaceholderHtml(tex, true));
      return '\n\n' + DM + (displayMath.length - 1) + DM + '\n\n';
    });

    // 3. inline math $...$ (guards: no newline, no space just inside the $,
    //    so "costs $5 and $10" is NOT parsed as math)
    src = src.replace(/\$([^$\n]+?)\$/g, function (whole, tex) {
      if (!tex.trim() || /^\s/.test(tex) || /\s$/.test(tex)) return whole;
      inlineMaths.push(mathPlaceholderHtml(tex, false));
      return IM + (inlineMaths.length - 1) + IM;
    });
    src = src.replace(/\\\(([\s\S]+?)\\\)/g, function (_, tex) {
      inlineMaths.push(mathPlaceholderHtml(tex, false));
      return IM + (inlineMaths.length - 1) + IM;
    });

    // 4-5. escape + block/inline markdown
    var escaped = esc(src);
    var html = renderLines(escaped.split('\n'));

    // 6. substitute placeholders back (they survive esc() untouched)
    html = html
      .replace(new RegExp(IM + '(\\d+)' + IM, 'g'), function (_, i) { return inlineMaths[+i]; })
      .replace(new RegExp(DM + '(\\d+)' + DM, 'g'), function (_, i) { return displayMath[+i]; })
      .replace(new RegExp(CB + '(\\d+)' + CB, 'g'), function (_, i) { return codeBlocks[+i]; });

    return html;
  }

  window.Markdown = { render: render };
})();
