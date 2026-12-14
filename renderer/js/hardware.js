// Hardware tab: CPU, GPUs (Vulkan), NPU status, engine versions and the
// optional CUDA engine pack for NVIDIA laptops.
const Hardware = {
  info: null,
  packListener: null,

  async init() {
    await this.detect();
    // live progress for the CUDA pack download
    window.api.on('engine-pack', (d) => this.updatePackProgress(d));
  },

  async detect() {
    const box = el('hw-content');
    box.innerHTML = '<div class="hw-card"><h3>' + icon('refresh') + ' Detecting hardware…</h3></div>';
    this.info = await window.api.hw();
    const i = this.info;
    box.innerHTML = '';

    // CPU card
    const cpu = h('div', 'hw-card');
    cpu.appendChild(h('h3', '', icon('cpu') + ' Processor'));
    cpu.appendChild(this.row('Model', i.cpu.name));
    cpu.appendChild(this.row('Architecture', i.arch.toUpperCase() + ' · ' + i.platform));
    cpu.appendChild(this.row('Cores', i.cpu.physical + ' physical / ' + i.cpu.logical + ' logical'));
    cpu.appendChild(this.row('Engine threads', i.cpu.threads + ' (auto-tuned, Zen AVX-512 kernels used when available)'));
    cpu.appendChild(h('div', 'hw-note', 'llama.cpp ships CPU kernels down to AVX-512 "Zen4/Zen5" variants — on Ryzen AI 300 series the fastest kernel is picked automatically.'));
    box.appendChild(cpu);

    // RAM
    const ram = h('div', 'hw-card');
    ram.appendChild(h('h3', '', icon('db') + ' Memory'));
    ram.appendChild(this.row('Total', i.ram.totalGB + ' GB'));
    ram.appendChild(this.row('Free now', i.ram.freeGB + ' GB'));
    ram.appendChild(h('div', 'hw-note', 'Rule of thumb: a Q4 model uses ~0.6 GB per billion parameters, plus ~1 GB overhead. The app watches free RAM while loading and stops an engine before Windows freezes.'));
    box.appendChild(ram);

    // GPUs / Vulkan
    const gpu = h('div', 'hw-card');
    gpu.appendChild(h('h3', '', icon('gpu') + ' Graphics — Vulkan devices'));
    const hasVulkan = (i.vulkanDevices || []).length > 0;
    const nvidia = !!i.nvidia;
    if (hasVulkan) {
      for (const d of i.vulkanDevices) gpu.appendChild(this.row(d.id, d.name, /nvidia|radeon|arc|geforce/i.test(d.name) ? 'ok-green' : ''));
      gpu.appendChild(h('div', 'hw-note ok-green', 'Chat and image generation run on the GPU automatically. On hybrid laptops the discrete GPU (NVIDIA / Radeon / Arc) is picked for you — the fast one, not the weak iGPU.'));
    } else {
      gpu.appendChild(this.row('Vulkan devices', 'none detected', 'ok-amber'));
      gpu.appendChild(h('div', 'hw-note', 'No Vulkan device was reported by the engine. If you have an AMD/Intel/NVIDIA GPU: update your graphics driver (the Vulkan runtime ships with it), then restart the app. Everything still runs on CPU meanwhile.'));
    }
    box.appendChild(gpu);

    // CUDA engine pack (NVIDIA laptops)
    const pack = h('div', 'hw-card');
    pack.appendChild(h('h3', '', icon('bolt') + ' NVIDIA turbo — CUDA engine pack'));
    const installed = i.cudaPack && i.cudaPack.installed;
    if (nvidia) {
      if (installed) {
        pack.appendChild(this.row('Status', 'installed (used automatically)', 'ok-green'));
        pack.appendChild(h('div', 'pack-note', 'The CUDA build of llama.cpp is installed and is tried first on every model load. If it ever fails, the app falls back to the bundled Vulkan engine automatically.'));
        const rm = h('button', 'btn btn-danger btn-block', icon('trash') + '<span>Remove CUDA pack (frees ~1.5 GB)</span>');
        rm.style.marginTop = '8px';
        rm.onclick = async () => {
          const r = await window.api.enginePackRemove();
          if (r.ok) { toast('CUDA pack removed — the Vulkan engine takes over', 'ok'); this.detect(); }
          else toast('Could not remove: ' + r.error, 'err');
        };
        pack.appendChild(rm);
      } else {
        pack.appendChild(this.row('Status', 'not installed (Vulkan engine in use)', 'ok-amber'));
        pack.appendChild(h('div', 'pack-note', 'Your NVIDIA GPU works on the bundled Vulkan engine, but the official CUDA 12.4 build is typically 20-40% faster for LLMs. One-time download: ~730 MB, resumable, installed next to the app (engines\\llama-cuda).'));
        const row = h('div', 'pack-row');
        const go = h('button', 'btn btn-primary', icon('down') + '<span>Download CUDA engine pack</span>');
        go.style.flex = '1';
        go.onclick = () => this.installPack(go);
        row.appendChild(go);
        pack.appendChild(row);
        const pb = h('div', 'pbar pack-progress');
        pb.id = 'pack-progress';
        pb.style.display = 'none';
        pb.appendChild(h('div'));
        pack.appendChild(pb);
        const st = h('div', 'pack-note');
        st.id = 'pack-status';
        pack.appendChild(st);
      }
    } else {
      pack.appendChild(this.row('Status', 'not applicable (no NVIDIA GPU found)', ''));
      pack.appendChild(h('div', 'pack-note', 'The CUDA pack only accelerates NVIDIA GPUs. Your GPU(s) above run on the Vulkan engine, which supports NVIDIA, AMD and Intel equally.'));
    }
    box.appendChild(pack);

    // NPU
    const npu = h('div', 'hw-card');
    npu.appendChild(h('h3', '', icon('bot') + ' NPU (XDNA)'));
    if (i.npu && i.npu.detected) {
      for (const n of i.npu.names) npu.appendChild(this.row('Device', n, 'ok-green'));
      npu.appendChild(h('div', 'hw-note', 'NPU detected by Windows. Heads-up, honest engineering: GGUF models (llama.cpp / stable-diffusion.cpp) cannot execute on NPUs — NPUs run ONNX graphs via the Ryzen AI SDK. This app therefore accelerates your GPU via Vulkan (or CUDA), and uses your CPU\'s AVX-512 units. Your NPU stays available for other apps (e.g. Windows Studio Effects).'));
    } else {
      npu.appendChild(this.row('Status', 'not detected', 'ok-amber'));
      npu.appendChild(h('div', 'hw-note', 'If your CPU has an NPU (Ryzen AI 300 / Core Ultra), install "AMD Ryzen AI Driver" or Intel\'s NPU driver from Windows Update / vendor site. Note: GGUF models cannot run on NPUs anyway — the GPU is the accelerator this app uses.'));
    }
    box.appendChild(npu);

    // engines card
    const eng = h('div', 'hw-card');
    eng.appendChild(h('h3', '', icon('terminal') + ' Engines'));
    const ev = i.engineVersions || {};
    eng.appendChild(this.row('llama.cpp', String(ev.llama || 'unknown') + ' · Vulkan build' + ((i.cudaPack && i.cudaPack.installed) ? ' + CUDA pack' : '')));
    eng.appendChild(this.row('stable-diffusion.cpp', String(ev.sd || 'unknown') + ' · Vulkan build'));
    const st = await window.api.llamaStatus();
    eng.appendChild(this.row('Chat engine', st.running ? ('running (' + (st.model ? st.model.name : '') + (st.engine ? ' · ' + st.engine : '') + ')') : 'idle', st.running ? 'ok-green' : ''));
    const sst = await window.api.sdStatus();
    eng.appendChild(this.row('Image engine', sst.running ? 'running (' + (sst.model ? sst.model.name : '') + ')' : 'idle', sst.running ? 'ok-green' : ''));
    const btn = h('button', 'btn btn-block reinit', icon('refresh') + '<span>Re-detect hardware</span>');
    btn.onclick = () => this.detect();
    eng.appendChild(btn);
    box.appendChild(eng);
  },

  async installPack(btn) {
    btn.disabled = true;
    btn.innerHTML = icon('down') + '<span>Starting…</span>';
    const r = await window.api.enginePackInstall();
    if (!r.ok) {
      toast('Could not start: ' + r.error, 'err');
      btn.disabled = false;
      btn.innerHTML = icon('down') + '<span>Download CUDA engine pack</span>';
      return;
    }
    toast('Downloading the CUDA engine pack (~730 MB) — keep using the app, it installs itself', 'ok');
  },

  updatePackProgress(d) {
    const pb = el('pack-progress');
    const st = el('pack-status');
    if (d.stage === 'downloading' && pb) {
      pb.style.display = 'block';
      const pct = d.fileTotal ? Math.min(100, Math.round((d.fileDone / d.fileTotal) * 100)) : 0;
      pb.firstElementChild.style.width = pct + '%';
      if (st) st.textContent = 'Downloading ' + d.file + ' — ' + pct + '% (' + fmtSize(d.fileDone || 0) + ' / ' + fmtSize(d.fileTotal || 0) + ')';
    } else if (d.stage === 'extracting' && pb) {
      pb.firstElementChild.style.width = '100%';
      if (st) st.textContent = 'Extracting ' + d.file + '…';
    } else if (d.stage === 'done') {
      toast('CUDA engine pack installed. NVIDIA loads just got faster', 'ok');
      this.detect();
    } else if (d.stage === 'error') {
      toast('Engine pack download failed: ' + (d.error === 'canceled' ? 'canceled' : d.error), 'err');
      this.detect();
    }
  },

  row(k, v, cls) {
    const r = h('div', 'hw-row');
    r.appendChild(h('span', 'k', esc(k)));
    r.appendChild(h('span', 'v ' + (cls || ''), esc(v)));
    return r;
  }
};
window.Hardware = Hardware;
