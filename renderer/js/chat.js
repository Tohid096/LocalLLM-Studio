// Chat tab: conversations, streaming responses, image attach (VLM), doc/code context
// v4.5.0: full markdown final render (syntax highlighting + KaTeX math),
//        longer agent runs, better defaults.
// v4.4.1: hotfix - TLS backend for downloads. v4.4.0: throttled token rendering (smooth on long code answers), tok/s stats,
//        copy buttons on code blocks, Agent mode (tool loop), Vision Bridge notes,
//        project-scoped chats.
const Chat = {
  models: [],           // all usable chat/vision models (installed + custom)
  conversations: [],    // [{id, title, projectId, messages: [...]}]
  current: null,
  attachedImages: [],   // [{name, dataUrl}]
  attachedDocs: [],     // [{name, text}] - documents & code files as context
  generating: false,
  streamingBubble: null,
  agentMode: false,
  agentTrail: [],       // events of the running (or last) agent turn
  tokenCount: 0,
  firstTokenAt: 0,
  sendStartedAt: 0,
  lastFlushAt: 0,
  flushTimer: null,
  lastToolCard: null,
  pinnedToBottom: true,

  async init() {
    this.listenTokens();
    this.listenAgent();
    this.listenVisionBridge();
    el('btn-new-chat').onclick = () => this.newChat();
    el('btn-send').onclick = () => this.send();
    el('btn-stop').onclick = () => this.stop();
    el('chat-input').addEventListener('keydown', (e) => {
      if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); this.send(); }
    });
    el('file-image').addEventListener('change', (e) => this.onPickImages(e));
    el('file-doc').addEventListener('change', (e) => this.onPickDocs(e));
    el('btn-chat-model').onclick = () => this.toggleModel();
    el('chat-model-select').onchange = () => this.updateChip();
    el('btn-agent').onclick = () => this.toggleAgent();
    this.agentMode = localStorage.getItem('llm-agent-mode') === '1';
    this.syncAgentButton();
    // stop autoscroll from hijacking the reading position
    el('messages').addEventListener('scroll', () => {
      const b = el('messages');
      this.pinnedToBottom = (b.scrollHeight - b.scrollTop - b.clientHeight) < 80;
    });
    this.conversations = JSON.parse(localStorage.getItem('llm-chats') || '[]');
    this.renderChatList();
    if (!this.conversations.length) this.newChat();
    else this.openChat(this.conversations[0].id);
    this.refreshModels();
    window.addEventListener('models-changed', () => this.refreshModels());
    window.addEventListener('projects-changed', () => this.renderChatList());
  },

  toggleAgent() {
    this.agentMode = !this.agentMode;
    localStorage.setItem('llm-agent-mode', this.agentMode ? '1' : '0');
    this.syncAgentButton();
    toast(this.agentMode
      ? 'Agent mode ON — the model can list, read, write and search files in your project folder. Use it for real tasks.'
      : 'Agent mode off', this.agentMode ? 'ok' : '');
  },

  syncAgentButton() {
    const b = el('btn-agent');
    if (!b) return;
    b.classList.toggle('on', this.agentMode);
    b.title = this.agentMode
      ? 'Agent mode is ON. Turn it off for plain conversation.'
      : 'Agent mode: the model can list, read, write and search files in your project folder to complete the task step by step';
  },

  listenTokens() {
    window.api.on('chat-token', (d) => {
      if (!this.firstTokenAt) this.firstTokenAt = performance.now();
      this.tokenCount++;
      const bub = this.streamingBubble;
      if (bub && bub.isConnected) {
        bub.dataset.buf += d.text;
        this.scheduleFlush();
      }
    });
    window.api.on('llama-status', () => this.updateChip());
  },

  listenAgent() {
    window.api.on('agent-event', (ev) => {
      if (!ev || !ev.type) return;
      this.agentTrail.push(ev);
      const bub = this.streamingBubble;
      if (!bub || !bub.isConnected) return;
      const stepsBox = bub.querySelector('.agent-steps');
      if (!stepsBox) return;
      const card = this.renderAgentCard(ev);
      if (card) stepsBox.appendChild(card);
      this.scrollDown();
    });
  },

  listenVisionBridge() {
    window.api.on('vision-bridge', (d) => {
      const note = el('bridge-note');
      if (!note) return;
      if (d.stage === 'progress') {
        note.innerHTML = icon('eye') + ' Vision Bridge: describing image ' + (d.done + 1) + ' of ' + d.total + ' via ' + esc(d.model) + '…';
      } else if (d.stage === 'done') {
        note.innerHTML = icon('eye') + ' ' + d.count + ' image(s) described via ' + esc(d.model) + ' — the model can now "see" them.';
      } else if (d.stage === 'error') {
        note.innerHTML = icon('alert') + ' Vision Bridge: ' + esc(d.error);
      }
    });
  },

  // cheap streaming HTML: escape + newlines; full markdown happens once, at the end
  streamToHtml(buf) {
    let s = esc(buf);
    s = s.replace(/`([^`\n]+)`/g, '<code>$1</code>');
    s = s.replace(/\*\*([^*\n]+)\*\*/g, '<b>$1</b>');
    s = s.replace(/\n/g, '<br>');
    return s;
  },

  scheduleFlush() {
    if (this.flushTimer) return;
    const wait = Math.max(0, 60 - (performance.now() - (this.lastFlushAt || 0)));
    this.flushTimer = setTimeout(() => {
      this.flushTimer = null;
      this.lastFlushAt = performance.now();
      const bub = this.streamingBubble;
      if (bub && bub.isConnected && bub.dataset.buf) {
        const answer = bub.querySelector('.answer');
        if (answer) {
          answer.innerHTML = this.streamToHtml(bub.dataset.buf);
        } else {
          bub.innerHTML = this.streamToHtml(bub.dataset.buf) + '<span class="cursor"></span>';
        }
        this.scrollDown();
      }
    }, wait);
  },

  async refreshModels() {
    const list = await window.api.modelsList();
    const models = [
      ...list.chat.filter(m => m.installed),
      ...list.vision.filter(m => m.installed && m.kind !== 'cactus'), // Mirage is a bridge engine, not a chat model
      ...(list.security || []).filter(m => m.installed), // uncensored / offsec models load like any chat model
      ...(list.custom || [])
    ];
    this.models = models;
    const sel = el('chat-model-select');
    const prev = sel.value;
    sel.innerHTML = '';
    for (const m of models) {
      const o = document.createElement('option');
      o.value = m.id;
      const vTag = m.category === 'vision' ? ' · vision' : (m.category === 'security' ? ' · security' : '');
      o.textContent = (m.name || m.id) + vTag;
      sel.appendChild(o);
    }
    if (!models.length) {
      const o = document.createElement('option');
      o.textContent = 'No models installed yet';
      o.value = '';
      sel.appendChild(o);
    }
    if (prev && models.some(m => m.id === prev)) sel.value = prev;
    this.updateChip();
  },

  currentModel() {
    const id = el('chat-model-select').value;
    return this.models.find(m => m.id === id) || null;
  },

  async updateChip() {
    const m = this.currentModel();
    const chip = el('chat-model-chip');
    const st = await window.api.llamaStatus();
    if (st.running && st.model && st.model.id === (m && m.id)) {
      chip.textContent = 'running' + (st.hasMmproj ? ' · vision ready' : ' · vision via bridge');
      chip.className = 'chip good';
      el('btn-chat-model').innerHTML = icon('stop');
    } else if (st.running) {
      chip.textContent = 'another model is loaded';
      chip.className = 'chip warn';
      el('btn-chat-model').innerHTML = icon('stop');
    } else {
      chip.textContent = m ? ('loaded: none · ' + (m.category === 'vision' ? 'vision model' : 'chat model')) : 'no model selected';
      chip.className = 'chip';
      el('btn-chat-model').innerHTML = icon('power');
    }
  },

  async toggleModel() {
    const st = await window.api.llamaStatus();
    if (st.running) {
      await window.api.stopLLM();
      toast('Model unloaded', 'ok');
      this.updateChip();
      return;
    }
    const m = this.currentModel();
    if (!m) return toast('Install a model from the Models tab first');
    await this.loadModel(m);
  },

  async loadModel(m) {
    toast('Loading ' + m.name + (m.category === 'vision' ? ' (with vision projector)…' : '…'));
    const opts = {
      modelPath: m.modelPath || m.sourcePath,
      mmprojPath: m.mmprojPath || null,
      modelInfo: { id: m.id, name: m.name },
      ctxSize: undefined
    };
    if (!opts.modelPath && m.sourcePath) opts.modelPath = m.sourcePath;
    const r = await window.api.startLLM(opts);
    if (r.ok) {
      toast(m.name + ' ready' + (m.category === 'vision' ? ' — attach images!' : ''), 'ok');
    } else {
      toast('Load failed: ' + r.error, 'err');
    }
    this.updateChip();
    return r.ok;
  },

  // ---------- conversations ----------
  newChat(projectId) {
    const c = { id: 'c' + Date.now(), title: 'New chat', projectId: projectId || null, messages: [], createdAt: Date.now() };
    this.conversations.unshift(c);
    this.openChat(c.id);
    this.save();
    return c;
  },
  openChat(id) {
    this.current = id;
    this.pinnedToBottom = true;
    this.renderChatList();
    this.renderMessages();
  },
  deleteChat(id) {
    this.conversations = this.conversations.filter(c => c.id !== id);
    if (this.current === id) { if (this.conversations.length) this.openChat(this.conversations[0].id); else this.newChat(); }
    this.save();
  },
  // quota-safe persistence: images are the heavy part, drop them first if needed
  save() {
    const data = JSON.stringify(this.conversations.slice(0, 40));
    try { localStorage.setItem('llm-chats', data); return; } catch (e) {}
    try {
      const slim = this.conversations.slice(0, 40).map(c => ({
        ...c,
        messages: c.messages.map(m => (m.images && m.images.length) ? { ...m, images: [] } : m)
      }));
      localStorage.setItem('llm-chats', JSON.stringify(slim));
      console.warn('chat history saved without images (storage quota)');
    } catch (e) {
      console.warn('could not save chat history', e);
    }
  },
  renderChatList() {
    const list = el('chat-list');
    list.innerHTML = '';
    const withProject = this.conversations.filter(c => c.projectId);
    const without = this.conversations.filter(c => !c.projectId);
    if (withProject.length) {
      list.appendChild(h('div', 'chat-group', 'Projects'));
      for (const c of withProject) list.appendChild(this.chatItem(c));
    }
    if (without.length) {
      list.appendChild(h('div', 'chat-group', 'Chats'));
      for (const c of without) list.appendChild(this.chatItem(c));
    }
  },
  chatItem(c) {
    const proj = (window.Projects) ? Projects.byId(c.projectId) : null;
    const label = (proj ? icon('folder') : '') + esc(c.title || 'New chat');
    const item = h('div', 'chat-item' + (c.id === this.current ? ' active' : ''), label);
    item.onclick = () => this.openChat(c.id);
    item.oncontextmenu = (e) => { e.preventDefault(); this.deleteChat(c.id); };
    return item;
  },
  conv() { return this.conversations.find(c => c.id === this.current); },

  renderMessages() {
    const box = el('messages');
    box.innerHTML = '';
    const c = this.conv();
    if (!c) return;
    if (!c.messages.length) {
      box.appendChild(h('div', 'empty', 'Start chatting!<br><small>Install a model in the Models tab, press the power button to load it, then type below.<br>Vision models read images — or attach images to ANY model: the <b>Vision Bridge</b> describes them for it.<br>Agent mode lets the model work with files in your project folder.</small>'));
      return;
    }
    for (const m of c.messages) this.renderMsg(m);
    this.scrollDown(true);
  },

  statsLine(stats, agent) {
    if (!stats && !agent) return '';
    const bits = [];
    if (agent && agent.length) {
      const calls = agent.filter(e => e.type === 'tool_call').length;
      bits.push('agent · ' + (stats && stats.steps ? stats.steps + ' steps' : '') + (calls ? ' · ' + calls + ' tool call' + (calls > 1 ? 's' : '') : ''));
    } else if (stats) {
      if (stats.tokens) bits.push(stats.tokens + ' tokens');
      if (stats.tps) bits.push(stats.tps + ' tok/s');
      if (stats.firstMs) bits.push('first token ' + Math.max(1, Math.round(stats.firstMs / 1000)) + 's');
    }
    if (stats && stats.ms) bits.push(Math.max(1, Math.round(stats.ms / 1000)) + 's total');
    return bits.length ? '<div class="stats-line">' + esc(bits.join(' · ')) + '</div>' : '';
  },

  renderMsg(m) {
    const box = el('messages');
    const div = h('div', 'msg ' + (m.role === 'user' ? 'user' : 'ai'));
    const av = h('div', 'avatar', m.role === 'user' ? icon('user') : (m.agent ? icon('bot') : icon('spark')));
    const bub = h('div', 'bubble');
    for (const img of (m.images || [])) {
      const im = document.createElement('img');
      im.src = img; im.className = 'att';
      bub.appendChild(im);
    }
    for (const d of (m.docs || [])) {
      bub.appendChild(h('div', 'doc-chip', icon('doc') + esc(d.name)));
    }
    if (m.visionNote) bub.appendChild(h('div', 'bridge-done', icon('eye') + esc(m.visionNote)));
    if (m.agent && m.agent.length) {
      bub.appendChild(h('div', 'agent-steps', this.agentCardsHtml(m.agent)));
    }
    if (m.stopped) bub.appendChild(h('div', 'stopped-note', icon('stop') + ' stopped by user — partial reply kept'));
    const span = h('span', '', m.role === 'user' ? mdToHtml(m.content) : mdToHtml(m.content || ''));
    bub.appendChild(span);
    bub.insertAdjacentHTML('beforeend', this.statsLine(m.stats, m.agent));
    div.appendChild(av); div.appendChild(bub);
    box.appendChild(div);
    addCopyButtons(bub);
    return bub;
  },
  // only force-scroll when the user is (or wants to be) at the bottom
  scrollDown(force) {
    const b = el('messages');
    if (!b) return;
    if (force || this.pinnedToBottom) b.scrollTop = b.scrollHeight;
  },

  // ---------- agent rendering ----------
  renderAgentCard(ev) {
    if (ev.type === 'step') {
      this.lastToolCard = null;
      return h('div', 'agent-card step', icon('spark') + ' step ' + ev.n + (ev.max ? ' / ' + ev.max : '') + ' — thinking…');
    }
    if (ev.type === 'vision') {
      return h('div', 'agent-card step', icon('eye') + ' ' + (ev.count || 0) + ' image(s) described via ' + esc(ev.model || 'vision model'));
    }
    if (ev.type === 'tool_call') {
      const card = h('div', 'agent-card call');
      card.appendChild(h('div', 'ac-head', icon('tool') + ' ' + esc(ev.name)));
      card.appendChild(h('pre', 'ac-args', esc(prettyJson(ev.args))));
      this.lastToolCard = card;
      return card;
    }
    if (ev.type === 'tool_result' && this.lastToolCard) {
      const res = h('div', 'ac-result ' + (ev.ok ? 'ok' : 'err'), (ev.ok ? '' : icon('alert') + ' ') + esc(ev.result || '') + (ev.ms ? ' <span class="ac-ms">' + ev.ms + ' ms</span>' : ''));
      this.lastToolCard.appendChild(res);
      return null;
    }
    if (ev.type === 'tool_result') {
      const card = h('div', 'agent-card call');
      card.appendChild(h('div', 'ac-head', icon('tool') + ' ' + esc(ev.name)));
      card.appendChild(h('div', 'ac-result ' + (ev.ok ? 'ok' : 'err'), (ev.ok ? '' : icon('alert') + ' ') + esc(ev.result || '')));
      return card;
    }
    return null;
  },

  agentCardsHtml(trail) {
    // saved-message rendering: tool_call + tool_result events merge into one card
    let html = '';
    let pendingArgs = '';
    for (const ev of trail) {
      if (ev.type === 'step') {
        html += '<div class="agent-card step">' + icon('spark') + ' step ' + esc(String(ev.n)) + (ev.max ? ' / ' + esc(String(ev.max)) : '') + '</div>';
      } else if (ev.type === 'vision') {
        html += '<div class="agent-card step">' + icon('eye') + ' ' + (ev.count || 0) + ' image(s) described via ' + esc(ev.model || 'vision model') + '</div>';
      } else if (ev.type === 'tool_call') {
        pendingArgs = prettyJson(ev.args);
      } else if (ev.type === 'tool_result') {
        html += '<div class="agent-card call"><div class="ac-head">' + icon('tool') + ' ' + esc(ev.name || '') + (ev.ms ? ' <span class="ac-ms">' + ev.ms + ' ms</span>' : '') + '</div>'
          + (pendingArgs ? '<pre class="ac-args">' + esc(pendingArgs) + '</pre>' : '')
          + '<div class="ac-result ' + (ev.ok ? 'ok' : 'err') + '">' + (ev.ok ? '' : icon('alert') + ' ') + esc(ev.result || '') + '</div></div>';
        pendingArgs = '';
      }
    }
    return html;
  },

  // ---------- attachments ----------
  async onPickImages(e) {
    for (const file of e.target.files) {
      try {
        const dataUrl = await this.fileToDataUrl(file);
        this.attachedImages.push({ name: file.name, dataUrl });
      } catch (err) {
        toast('Could not read image ' + file.name, 'err');
      }
    }
    e.target.value = '';
    this.renderAttachments();
  },
  async onPickDocs(e) {
    for (const file of e.target.files) {
      await this.attachDocFile(file);
    }
    e.target.value = '';
    this.renderAttachments();
  },
  async attachDocFile(file) {
    if (file.size > 200 * 1024 * 1024) { toast(file.name + ' is too large (200 MB limit)', 'err'); return; }
    try {
      if (file.name.toLowerCase().endsWith('.pdf')) {
        const text = await Docs.extractPdfText(await file.arrayBuffer());
        if (!text || text.replace(/\s/g, '').length < 40) {
          toast('“' + file.name + '” has no text layer (scanned images?). Attach page screenshots as images with a vision model instead.', 'err');
          return;
        }
        this.attachedDocs.push({ name: file.name, text });
        toast('PDF attached: ' + text.length.toLocaleString() + ' chars of text');
      } else {
        const text = await file.text();
        if (this.looksBinary(text)) {
          toast('“' + file.name + '” looks like a binary file. Supported: PDF, text, markdown, code, data files.', 'err');
          return;
        }
        if (!text.trim()) { toast('“' + file.name + '” is empty', 'err'); return; }
        this.attachedDocs.push({ name: file.name, text });
        toast('Attached “' + file.name + '”: ' + text.length.toLocaleString() + ' chars');
      }
    } catch (err) {
      toast('Could not read ' + file.name + ': ' + (err.message || err), 'err');
    }
  },
  looksBinary(text) {
    const sample = text.slice(0, 4000);
    if (!sample.length) return false;
    let bad = 0;
    for (let i = 0; i < sample.length; i++) {
      const c = sample.charCodeAt(i);
      if (c < 32 && c !== 9 && c !== 10 && c !== 13) bad++;
      else if (c === 0xFFFD) bad++;
    }
    return (bad / sample.length) > 0.02;
  },
  // downscale to max 1024px / JPEG for fast VLM input and small storage footprint
  fileToDataUrl(file) {
    return new Promise(async (res, rej) => {
      const url = URL.createObjectURL(file);
      try {
        const img = await new Promise((r, j) => { const i = new Image(); i.onload = () => r(i); i.onerror = j; i.src = url; });
        const MAX = 1024;
        const scale = Math.min(1, MAX / Math.max(img.width, img.height, 1));
        if (scale === 1 && file.size < 400 * 1024) {
          const r2 = new FileReader();
          r2.onload = () => res(r2.result);
          r2.onerror = rej;
          r2.readAsDataURL(file);
          return;
        }
        const canvas = document.createElement('canvas');
        canvas.width = Math.max(1, Math.round(img.width * scale));
        canvas.height = Math.max(1, Math.round(img.height * scale));
        canvas.getContext('2d').drawImage(img, 0, 0, canvas.width, canvas.height);
        res(canvas.toDataURL('image/jpeg', 0.85));
      } finally { URL.revokeObjectURL(url); }
    });
  },
  renderAttachments() {
    const strip = el('attach-strip');
    strip.innerHTML = '';
    for (const a of this.attachedImages) {
      const pill = h('div', 'attach-pill');
      const im = document.createElement('img'); im.src = a.dataUrl;
      pill.appendChild(im);
      pill.appendChild(h('span', '', esc(a.name)));
      const x = h('span', 'x', '✕');
      x.onclick = () => { this.attachedImages = this.attachedImages.filter(i => i !== a); this.renderAttachments(); };
      pill.appendChild(x);
      strip.appendChild(pill);
    }
    for (const d of this.attachedDocs) {
      const pill = h('div', 'attach-pill', icon('doc') + '<span>' + esc(d.name) + ' · ' + d.text.length.toLocaleString() + ' chars</span>');
      const x = h('span', 'x', '✕');
      x.onclick = () => { this.attachedDocs = this.attachedDocs.filter(i => i !== d); this.renderAttachments(); };
      pill.appendChild(x);
      strip.appendChild(pill);
    }
  },

  // ---------- send / stop ----------
  async send() {
    if (this.generating) return;
    const input = el('chat-input');
    const text = input.value.trim();
    if (!text && !this.attachedImages.length && !this.attachedDocs.length) return;
    const c = this.conv();
    if (!c) return;

    let st = await window.api.llamaStatus();
    const m = this.currentModel();
    if (!st.running) {
      if (!m) { toast('Select a model first (Models tab → install → pick here)'); return; }
      const ok = await this.loadModel(m);
      if (!ok) return;
    } else if (m && st.model && st.model.id !== m.id) {
      // user switched model in dropdown: reload
      const ok = await this.loadModel(m);
      if (!ok) return;
    }

    // keep the doc/code content ON the message - it is what the model will receive
    const userMsg = {
      role: 'user',
      content: text,
      images: this.attachedImages.map(a => a.dataUrl),
      docs: this.attachedDocs.map(d => ({ name: d.name, text: d.text }))
    };
    c.messages.push(userMsg);
    if (c.messages.length === 1) c.title = String(text || (userMsg.docs[0] && userMsg.docs[0].name) || (userMsg.images.length + ' image(s)')).slice(0, 36);
    input.value = '';
    input.style.height = 'auto';

    // render user msg
    const box = el('messages');
    if (c.messages.length === 1) box.innerHTML = '';
    this.renderMsg(userMsg);
    this.attachedImages = [];
    this.attachedDocs = [];
    this.renderAttachments();
    this.renderChatList();
    this.save();
    this.scrollDown(true);

    // build API messages (doc text really included, budgeted)
    const settings = await window.api.getSettings();
    const budget = Math.max(1000, parseInt(settings.docContextChars, 10) || 12000);
    const apiMessages = [];
    if (settings.systemPrompt) apiMessages.push({ role: 'system', content: settings.systemPrompt });
    const history = c.messages.slice(-20);
    // the most recent message carrying documents gets the full budget
    // (multi-turn Q&A keeps working: the doc stays in context on every turn)
    let lastDocIdx = -1;
    for (let i = history.length - 1; i >= 0; i--) if (history[i].docs && history[i].docs.length) { lastDocIdx = i; break; }
    for (let i = 0; i < history.length; i++) {
      const msg = history[i];
      if (msg.error) continue; // never feed UI error text back to the model
      const hasImages = (msg.images || []).length > 0;
      let content = msg.content || '';
      if (msg.docs && msg.docs.length) {
        if (i === lastDocIdx) {
          const per = Math.max(500, Math.floor(budget / msg.docs.length));
          for (const d of msg.docs) {
            const truncated = d.text.length > per;
            const t = truncated ? d.text.slice(0, per) : d.text;
            content += '\n\n[Attached document: ' + d.name + ']\n"""\n' + t + '\n"""'
              + (truncated ? '\n[document truncated — showing the first ' + per.toLocaleString() + ' of ' + d.text.length.toLocaleString()
                + ' characters; raise "Document context" in Settings → Generation for more]' : '');
          }
        } else {
          const names = msg.docs.map(d => '"' + d.name + '"').join(', ');
          content += '\n\n[Documents ' + names + ' were attached earlier and are omitted here to save context — refer to the latest attachment.]';
        }
      }
      if (hasImages) {
        const parts = [{ type: 'text', text: content }];
        for (const img of msg.images) parts.push({ type: 'image_url', image_url: { url: img } });
        apiMessages.push({ role: 'user', content: parts });
      } else {
        apiMessages.push({ role: msg.role, content });
      }
    }

    // streaming bubble + Stop button
    this.generating = true;
    this.pinnedToBottom = true;
    this.tokenCount = 0;
    this.firstTokenAt = 0;
    this.sendStartedAt = performance.now();
    this.agentTrail = [];
    this.lastToolCard = null;
    this.lastFlushAt = 0;
    el('btn-send').disabled = true;
    el('btn-send').style.display = 'none';
    el('btn-stop').hidden = false;
    const bub = this.renderMsg({ role: 'assistant', content: '', agent: this.agentMode ? [] : undefined });
    bub.dataset.streaming = '1';
    bub.dataset.buf = '';
    if (this.agentMode) {
      bub.innerHTML = '<div class="agent-steps"></div><div class="answer"><span class="cursor"></span></div><div class="bridge-note" id="bridge-note"></div>';
    } else {
      bub.innerHTML = '<div class="answer"></div><div class="bridge-note" id="bridge-note"></div>';
      bub.querySelector('.answer').innerHTML = '<span class="cursor"></span>';
    }
    this.streamingBubble = bub;
    this.scrollDown(true);

    // project workspace for agent mode
    const proj = c.projectId && window.Projects ? Projects.byId(c.projectId) : null;
    const agentOpts = {
      workspace: proj ? proj.rootPath : null,
      session: c.id
    };

    const r = this.agentMode
      ? await window.api.agentRun(apiMessages, agentOpts)
      : await window.api.chat(apiMessages);

    // finalize
    this.generating = false;
    this.streamingBubble = null;
    if (this.flushTimer) { clearTimeout(this.flushTimer); this.flushTimer = null; }
    el('btn-send').disabled = false;
    el('btn-send').style.display = '';
    el('btn-stop').hidden = true;
    el('btn-stop').disabled = false;
    el('btn-stop').textContent = '⏹ Stop';
    bub.dataset.streaming = '0';

    const totalMs = performance.now() - this.sendStartedAt;
    const genMs = this.firstTokenAt ? performance.now() - this.firstTokenAt : 0;
    const stats = {
      tokens: r.tokens || this.tokenCount,
      firstMs: this.firstTokenAt ? this.firstTokenAt - this.sendStartedAt : 0,
      ms: totalMs,
      tps: genMs > 200 && (r.tokens || this.tokenCount) ? Math.round(((r.tokens || this.tokenCount) / genMs) * 1000) : 0,
      steps: r.steps,
      toolCalls: r.toolCalls
    };

    if (r.ok) {
      let visionNote = '';
      if (r.visionBridge && r.visionBridge.count) {
        visionNote = r.visionBridge.count + ' image(s) described via ' + r.visionBridge.model + ' (Vision Bridge)';
      }
      const answerHtml = mdToHtml(r.text || '(empty response)');
      const agentHtml = this.agentMode ? '<div class="agent-steps">' + this.agentCardsHtml(this.agentTrail) + '</div>' : '';
      const noteHtml = visionNote ? '<div class="bridge-done">' + icon('eye') + esc(visionNote) + '</div>' : '';
      bub.innerHTML = agentHtml + noteHtml + '<div class="answer">' + answerHtml + '</div>' + this.statsLine(stats, this.agentMode ? this.agentTrail : null);
      addCopyButtons(bub);
      c.messages.push({
        role: 'assistant',
        content: r.text || '',
        stopped: !!r.stopped,
        agent: this.agentMode ? this.agentTrail : undefined,
        stats: stats,
        visionNote: visionNote || undefined
      });
    } else {
      bub.innerHTML = '<div class="answer">' + mdToHtml('**Error:** ' + r.error) + '</div>' + (this.agentMode ? '<div class="agent-steps">' + this.agentCardsHtml(this.agentTrail) + '</div>' : '');
      addCopyButtons(bub);
      // keep the error visible in the UI but out of the model's history
      c.messages.push({ role: 'assistant', content: 'Error: ' + r.error, error: true });
    }
    this.save();
    this.scrollDown();
  },

  async stop() {
    if (!this.generating) return;
    el('btn-stop').disabled = true;
    el('btn-stop').innerHTML = icon('stop') + '<span>Stopping…</span>';
    const r = this.agentMode ? await window.api.agentStop() : await window.api.chatStop();
    if (!r.ok) {
      // engine already finished (or died) - restore the button state
      el('btn-stop').disabled = false;
      el('btn-stop').innerHTML = icon('stop') + '<span>Stop</span>';
      if (!this.generating) return;
    }
    // the pending chat()/agentRun() promise resolves right after the abort with the
    // partial text; safety net if it never comes:
    setTimeout(() => {
      if (this.generating) {
        el('btn-stop').disabled = false;
        el('btn-stop').innerHTML = icon('stop') + '<span>Stop</span>';
        el('btn-send').disabled = false;
        el('btn-send').style.display = '';
        this.generating = false;
      }
    }, 3000);
  }
};
window.Chat = Chat;

// ---------- small shared helpers used by chat + projects ----------

function prettyJson(s) {
  if (typeof s !== 'string') return JSON.stringify(s, null, 2) || '';
  try { return JSON.stringify(JSON.parse(s), null, 2); } catch (e) { return s; }
}

// copy buttons on every rendered code block
function addCopyButtons(scope) {
  if (!scope || !scope.querySelectorAll) return;
  for (const pre of scope.querySelectorAll('pre')) {
    if (pre.querySelector('.copy-btn')) continue;
    if (pre.classList.contains('ac-args')) continue;
    const btn = h('button', 'copy-btn', '⧉ Copy');
    btn.onclick = () => {
      const text = pre.innerText.replace(/⧉ Copy$/i, '').trim();
      navigator.clipboard.writeText(text).then(() => {
        btn.textContent = '✓ Copied';
        setTimeout(() => { btn.textContent = '⧉ Copy'; }, 1600);
      }).catch(() => {
        toast('Clipboard blocked by the system', 'err');
      });
    };
    pre.appendChild(btn);
  }
}
