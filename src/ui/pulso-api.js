'use strict';

// The bridge between the page and the Tauri app.
(() => {
  const { invoke } = window.__TAURI__.core;
  const { listen } = window.__TAURI__.event;
  window.pulso = Object.freeze({
    state: () => invoke('state'),
    refresh: () => invoke('refresh'),
    preference: (key, value) => invoke('preference', { key, value }),
    integrate: (provider, enabled) => invoke('integrate', { provider, enabled }),
    scan: () => invoke('scan'),
    wakeDistro: distro => invoke('wake_distro', { distro }),
    pickFolder: () => invoke('pick_folder'),
    removeFolder: path => invoke('remove_folder', { path }),
    minimize: () => invoke('minimize'),
    moveBar: (dx, save) => invoke('move_bar', { dx, save }),
    barPopup: height => invoke('bar_popup', { height }),
    quit: () => invoke('quit'),
    subscribe: listener => { listen('pulso:state', event => listener(event.payload)); },
  });
})();
