// Projects tab: a project = a folder on the user's PC + its chats.
// Agent mode works inside the project folder (list/read/write/search files).
// Project files can also be attached to a normal chat as document context.
const Projects = {
  projects: [],   // [{id, name, rootPath, createdAt}]
  current: null,

  async init() {
    el('btn-new-project').onclick = () => this.create();
    this.projects = JSON.parse(localStorage.getItem('llm-projects') || '[]');
    this.render();
    window.addEventListener('projects-changed', () => this.render());
  },

  byId(id) { return this.projects.find(p => p.id === id) || null; },

  save() { localStorage.setItem('llm-projects', JSON.stringify(this.projects)); },

  chatsOf(p) { return (Chat.conversations || []).filter(c => c.projectId === p.id); },

  async create() {
    const folder = await window.api.pickFolder();
    if (!folder) return;
    const name = folder.replace(/[\\/]+$/, '').split(/[\\/]/).pop() || 'project';
    for (const p of this.projects) {
      if (p.rootPath === folder) { toast('That folder is already a project (' + p.name + ')', 'err'); this.open(p.id); return; }
    }
    const p = { id: 'p' + Date.now(), name: name, rootPath: folder, createdAt: Date.now() };
    this.projects.unshift(p);
    this.save();
    this.render();
    window.dispatchEvent(new Event('projects-changed'));
    toast('Project “' + name + '” created. Start an agent chat from it, or attach its files in Chat.', 'ok');
  },

  open(id) { this.current = id; this.render(); },

  remove(id) {
    const p = this.byId(id);
    if (!p) return;
    if (!confirm('Remove project “' + p.name + '”? Files on disk are NOT touched. Its chats stay (they just lose the project label).')) return;
    this.projects = this.projects.filter(x => x.id !== id);
    this.save();
    this.render();
    window.dispatchEvent(new Event('projects-changed'));
  },

  render() {
    const listBox = el('projects-list');
    const detail = el('project-detail');
    if (!listBox || !detail) return;

    const cur = this.current && this.byId(this.current) ? this.byId(this.current) : null;
    detail.innerHTML = '';

    if (!this.projects.length) {
      listBox.innerHTML = '';
      const empty = h('div', 'empty', 'No projects yet.<br><small>Click <b>+ New project</b> and pick a folder — its files become the agent\'s workspace.<br>Example: point it at an empty folder and ask the agent to “create a Python merge sort module with tests, then review it”.</small>');
      listBox.appendChild(empty);
      return;
    }

    if (!cur) {
      const grid = h('div', 'proj-grid');
      for (const p of this.projects) grid.appendChild(this.card(p));
      listBox.innerHTML = '';
      listBox.appendChild(grid);
      return;
    }

    // list + detail
    const grid = h('div', 'proj-grid');
    for (const p of this.projects) grid.appendChild(this.card(p));
    listBox.innerHTML = '';
    listBox.appendChild(grid);
    this.renderDetail(cur, detail);
  },

  card(p) {
    const chats = this.chatsOf(p);
    const c = h('div', 'model-card proj-card' + (p.id === this.current ? ' installed' : ''));
    const head = h('div', 'model-head');
    head.appendChild(h('div', 'model-name', icon('folder') + esc(p.name)));
    const tags = h('div', 'model-tags');
    tags.appendChild(h('span', 'chip', chats.length + ' chat' + (chats.length === 1 ? '' : 's')));
    head.appendChild(tags);
    c.appendChild(head);
    c.appendChild(h('div', 'model-desc', esc(p.rootPath)));
    const foot = h('div', 'model-foot');
    const openBtn = h('button', 'btn btn-primary', '<span>Open</span>');
    openBtn.style.flex = '1';
    openBtn.onclick = () => this.open(p.id);
    foot.appendChild(openBtn);
    const del = h('button', 'btn btn-danger', icon('trash') + '<span>Remove</span>');
    del.style.flex = '1';
    del.onclick = () => this.remove(p.id);
    foot.appendChild(del);
    c.appendChild(foot);
    return c;
  },

  async renderDetail(p, box) {
    const wrap = h('div', 'card proj-detail');
    wrap.appendChild(h('h3', '', icon('folder') + esc(p.name)));
    wrap.appendChild(h('div', 'hint', esc(p.rootPath)));

    const actions = h('div', 'proj-actions');
    const aOpen = h('button', 'btn', icon('folder-open') + '<span>Open folder</span>');
    aOpen.onclick = () => window.api.openFolder(p.rootPath);
    actions.appendChild(aOpen);
    const aChat = h('button', 'btn btn-primary', icon('plus') + '<span>New project chat</span>');
    aChat.onclick = () => {
      Chat.newChat(p.id);
      document.querySelector('.nav-item[data-tab="chat"]').click();
      toast('Project chat created — Agent mode works in ' + p.name, 'ok');
    };
    actions.appendChild(aChat);
    const aAgent = h('button', 'btn btn-primary', icon('bot') + '<span>New agent task</span>');
    aAgent.onclick = () => {
      Chat.newChat(p.id);
      Chat.agentMode = true;
      localStorage.setItem('llm-agent-mode', '1');
      Chat.syncAgentButton();
      document.querySelector('.nav-item[data-tab="chat"]').click();
      const input = el('chat-input');
      input.value = 'Working in the project "' + p.name + '": ';
      input.focus();
      toast('Agent chat ready — describe the task, the model will use this folder', 'ok');
    };
    actions.appendChild(aAgent);
    wrap.appendChild(actions);

    wrap.appendChild(h('div', 'model-cat', 'Files (agent workspace)'));
    const fileList = h('div', 'proj-files');
    fileList.appendChild(h('div', 'hint', 'scanning…'));
    wrap.appendChild(fileList);
    box.appendChild(wrap);

    const scan = await window.api.scanProject(p.rootPath);
    fileList.innerHTML = '';
    if (!scan.ok) {
      fileList.appendChild(h('div', 'hint', icon('alert') + ' ' + esc(scan.error || 'folder not found')));
      return;
    }
    if (!scan.files.length) {
      fileList.appendChild(h('div', 'hint', 'The folder is empty — perfect for a fresh agent task.'));
      return;
    }
    const files = scan.files.filter(f => !f.dir).slice(0, 200);
    const dirs = scan.files.filter(f => f.dir).slice(0, 12);
    if (dirs.length) {
      const drow = h('div', 'proj-dirs');
      for (const d of dirs) drow.appendChild(h('span', 'chip', icon('folder') + esc(d.name)));
      fileList.appendChild(drow);
    }
    const grid = h('div', 'proj-file-grid');
    for (const f of files) {
      const item = h('div', 'proj-file');
      item.appendChild(h('span', 'pf-name', esc(f.name)));
      item.appendChild(h('span', 'pf-size', fmtSize(f.size)));
      item.title = f.path + ' — click to attach to the current chat as context';
      item.onclick = async () => {
        const r = await window.api.readProjectFile(p.rootPath, f.path);
        if (!r.ok) { toast('Could not read ' + f.name + ': ' + r.error, 'err'); return; }
        Chat.attachedDocs.push({ name: r.name, text: r.text });
        Chat.renderAttachments();
        toast('Attached “' + r.name + '” to the chat (' + r.text.length.toLocaleString() + ' chars)', 'ok');
        document.querySelector('.nav-item[data-tab="chat"]').click();
      };
      grid.appendChild(item);
    }
    fileList.appendChild(grid);
    if (scan.truncated || scan.files.length > 200) {
      fileList.appendChild(h('div', 'hint', 'Showing the first 200 files of ' + scan.count + '. The agent can list the rest itself.'));
    }
  }
};
window.Projects = Projects;
