// LocalLLM Studio - Tauri bridge (replaces the Electron preload).
// Exposes window.api with exactly the same method surface as preload.js,
// mapped onto Tauri invoke() + event listen() from the global __TAURI__ API.
(function () {
  if (!window.__TAURI__) {
    document.addEventListener('DOMContentLoaded', function () {
      var t = document.getElementById('brand-sub');
      if (t) t.textContent = 'bridge error';
    });
    return;
  }
  var T = window.__TAURI__;
  var core = T.core;
  var ev = T.event;

  function invoke(cmd, args) {
    return core.invoke(cmd, args);
  }

  window.api = {
    // catalog & models
    catalog: function () { return invoke('catalog'); },
    modelsList: function () { return invoke('models_list'); },
    download: function (id) { return invoke('models_download', { id: id }); },
    cancelDownload: function (id) { return invoke('models_cancel', { id: id }); },
    deleteModel: function (id) { return invoke('models_delete', { id: id }); },
    addLocal: function (path, mmproj) { return invoke('models_add_local', { path: path, mmproj: mmproj === undefined ? null : mmproj }); },
    setMmproj: function (id, mmproj) { return invoke('models_set_mmproj', { id: id, mmproj: mmproj }); },
    pickFile: function (filters) { return invoke('models_pick_file', { filters: filters === undefined ? null : filters }); },
    inspect: function (path) { return invoke('models_inspect', { path: path }); },

    // engines
    startLLM: function (opts) { return invoke('engine_start_llm', { opts: opts }); },
    stopLLM: function () { return invoke('engine_stop_llm'); },
    llamaStatus: function () { return invoke('engine_llama_status'); },
    chat: function (messages, opts) { return invoke('engine_chat', { messages: messages, opts: opts === undefined ? null : opts }); },
    chatStop: function () { return invoke('engine_chat_stop'); },
    mirageStatus: function () { return invoke('mirage_status'); },

    // agent mode
    agentRun: function (messages, opts) { return invoke('agent_run', { messages: messages, opts: opts === undefined ? null : opts }); },
    agentStop: function () { return invoke('agent_stop'); },

    // projects
    pickFolder: function () { return invoke('projects_pick_folder'); },
    scanProject: function (root) { return invoke('projects_scan', { root: root }); },
    readProjectFile: function (root, path) { return invoke('projects_read_file', { root: root, path: path }); },
    startSD: function (entry) { return invoke('engine_start_sd', { entry: entry }); },
    stopSD: function () { return invoke('engine_stop_sd'); },
    sdStatus: function () { return invoke('engine_sd_status'); },
    sdGen: function (params) { return invoke('engine_sd_gen', { params: params }); },
    sdJob: function (jobId) { return invoke('engine_sd_job', { jobId: jobId }); },
    sdCancel: function (jobId) { return invoke('engine_sd_cancel', { jobId: jobId }); },
    sdCaps: function () { return invoke('engine_sd_caps'); },

    // hardware & settings
    hw: function () { return invoke('hw_detect'); },
    getSettings: function () { return invoke('settings_get'); },
    setSettings: function (s) { return invoke('settings_set', { s: s }); },

    // CUDA engine pack (optional NVIDIA accelerator, v4.7.0)
    enginePackStatus: function () { return invoke('engine_pack_status'); },
    enginePackInstall: function () { return invoke('engine_pack_install'); },
    enginePackCancel: function () { return invoke('engine_pack_cancel'); },
    enginePackRemove: function () { return invoke('engine_pack_remove'); },

    // misc
    saveImage: function (b64, name) { return invoke('app_save_image', { b64: b64, name: name === undefined ? null : name }); },
    openFolder: function (p) { return invoke('app_open_folder', { p: p === undefined ? null : p }); },
    openPath: function (p) { return invoke('app_open_path', { p: p }); },
    paths: function () { return invoke('app_paths'); },

    // events (same channel names as the Electron ipcRenderer events)
    on: function (ch, fn) {
      var unlisten = ev.listen(ch, function (e) { fn(e.payload); });
      return function () {
        unlisten.then(function (u) { try { u(); } catch (err) {} });
      };
    }
  };

  // pdf.js worker: Tauri serves the frontend from a custom protocol, so load
  // the worker from a blob URL (works reliably in WebView2 / WebKitGTK).
  if (window.pdfjsLib && window.pdfjsLib.GlobalWorkerOptions) {
    fetch('vendor/pdf.worker.min.js')
      .then(function (r) { return r.blob(); })
      .then(function (b) { window.pdfjsLib.GlobalWorkerOptions.workerSrc = URL.createObjectURL(b); })
      .catch(function () { window.pdfjsLib.GlobalWorkerOptions.workerSrc = 'vendor/pdf.worker.min.js'; });
  }
})();
