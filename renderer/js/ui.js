// UI shell v4.8.0 — responsive navigation, collapsible panels, drawers.
//
// Layout model:
//   >= 900px  : nav rail is in-flow. The menu button toggles between the
//               full rail (232px) and an icon-only rail (60px). The choice
//               is remembered in localStorage. The chat history column can
//               be hidden the same way (chevron in the chat toolbar).
//   < 900px   : the nav rail and the chat history become overlay drawers
//               with a scrim (menu button in the top bar / chevron).
//   < 1100px  : the chat history column already turns into a drawer; the
//               image studio splits stack vertically.
const UI = {
  NARROW: 900,     // nav becomes an overlay drawer
  MED: 1100,       // chat history becomes an overlay drawer

  isNarrow() { return window.innerWidth < this.NARROW; },
  isMed() { return window.innerWidth < this.MED; },

  init() {
    // restore the saved desktop state
    if (localStorage.getItem('llm-nav-collapsed') === '1') {
      document.body.classList.add('nav-collapsed');
    }
    if (localStorage.getItem('llm-chats-hidden') === '1') {
      document.body.classList.add('chats-hidden');
    }

    el('btn-nav-toggle').onclick = () => this.toggleNav();
    el('btn-nav-toggle-m').onclick = () => this.toggleNav();
    el('btn-nav-close').onclick = () => this.closeDrawers();
    el('scrim').onclick = () => this.closeDrawers();
    el('btn-chats-toggle').onclick = () => this.toggleChats();
    el('btn-chats-open').onclick = () => {
      if (!document.body.classList.contains('chats-open')) this.toggleChats();
    };

    // Ctrl+B toggles the nav panel (like an IDE), Esc closes drawers
    window.addEventListener('keydown', (e) => {
      if (e.key === 'Escape') this.closeDrawers();
      if ((e.ctrlKey || e.metaKey) && (e.key === 'b' || e.key === 'B')) {
        e.preventDefault();
        this.toggleNav();
      }
    });

    window.addEventListener('resize', () => this.sync());
    this.sync();
  },

  sync() {
    // leaving narrow mode: make sure the drawer state is cleaned up
    if (!this.isNarrow()) document.body.classList.remove('nav-open');
    if (!this.isMed()) document.body.classList.remove('chats-open');
    // entering narrow mode: drawers start closed
    if (this.isNarrow()) document.body.classList.remove('nav-open');
  },

  toggleNav() {
    const b = document.body.classList;
    if (this.isNarrow()) {
      const open = b.toggle('nav-open');
      if (open) b.remove('chats-open'); // only one drawer at a time
    } else {
      const c = b.toggle('nav-collapsed');
      localStorage.setItem('llm-nav-collapsed', c ? '1' : '0');
    }
  },

  toggleChats() {
    const b = document.body.classList;
    if (this.isMed()) {
      const open = b.toggle('chats-open');
      if (open) b.remove('nav-open');
    } else {
      const h = b.toggle('chats-hidden');
      localStorage.setItem('llm-chats-hidden', h ? '1' : '0');
    }
  },

  closeDrawers() {
    document.body.classList.remove('nav-open', 'chats-open');
  }
};
window.UI = UI;
window.addEventListener('DOMContentLoaded', () => UI.init());
