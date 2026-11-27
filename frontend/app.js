(() => {
  'use strict';

  const MAP_SIZE = 1536;
  const WORLD_MIN = -3000;
  const WORLD_MAX = 3000;
  const WORLD_SPAN = 6000;
  const DEFAULT_ROAD_NODES = 27083;

  const IS_TAURI = Boolean(
    window.__TAURI__ &&
    window.__TAURI__.core &&
    typeof window.__TAURI__.core.invoke === 'function'
  );

  const REDUCED_MOTION_MQ = window.matchMedia('(prefers-reduced-motion: reduce)');
  const SUPPORTS_OVERLAY = Boolean(window.CSS && CSS.supports && CSS.supports('overlay', 'auto'));
  const SUPPORTS_CLOSED_BY = 'closedBy' in HTMLDialogElement.prototype;

  const CAT_COLORS = {
    rol: '#e5a922',
    trabajo: '#67a4e0',
    salud: '#d85b5b',
    pueblo: '#5db075',
    ciudad: '#c9a6e8',
    barrio: '#8f9aa8',
    custom: '#ece9e2'
  };

  const DEFAULT_CONFIG = {
    window: { always_on_top: false, default_mode: 'launcher' },
    taxi: {
      default_ficha: 20,
      tick_seconds: 15,
      avg_speed_kmh: 92.0,
      central_x: 1753.0,
      central_y: -1952.0,
      central_nombre: 'Central de Taxistas (Unity Station)'
    },
    camionero: { nivel_actual: 2 },
    chatlog: { enabled: false, path: '', poll_ms: 500, taxi_keywords: [] }
  };

  const state = {
    view: 'launcher',
    mode: 'taxi',
    revision: null,
    config: structuredClone(DEFAULT_CONFIG),
    taxiLocations: [],
    camionero: null,
    warnings: [],
    dataDir: '',
    showPins: true,
    alwaysOnTop: false,
    chatlogActive: false,
    lastChatEventId: 0,
    mapReady: false,
    mapBlobUrl: null,
    hasFittedCamera: false,

    taxi: {
      origin: {
        nombre: DEFAULT_CONFIG.taxi.central_nombre,
        x: DEFAULT_CONFIG.taxi.central_x,
        y: DEFAULT_CONFIG.taxi.central_y
      },
      originCustomized: false,
      query: '',
      category: 'todos',
      results: [],
      highlightIdx: -1,
      selected: null,
      route: null,
      fichaPrice: DEFAULT_CONFIG.taxi.default_ficha,
      sessionTrips: 0,
      pickOriginMode: false,
      editingPlaceId: null,
      deletingPlace: null,
      searchSeq: 0,
      routeSeq: 0
    },

    trucker: {
      submode: 'camionero',
      depotId: 'easter-basin-sf',
      selectedBaseId: 'base-transportista-lv',
      customOrigin: null,
      selectedRouteOrigin: null,
      cargoFilter: 'Todos',
      transportistaFilter: 'Todos',
      selectedRouteId: null,
      selectedTarget: null,
      route: null,
      level: 2,
      sessionTrips: 0,
      sessionEarned: 0,
      transportistaLevel: 1,
      transportistaVip: false,
      transportistaSessionTrips: 0,
      transportistaSessionEarned: 0,
      routeSeq: 0
    },

    camera: {
      cx: MAP_SIZE / 2,
      cy: MAP_SIZE / 2,
      zoom: 0.65
    },

    pointer: {
      dragging: false,
      dragMoved: false,
      downX: 0,
      downY: 0,
      lastX: 0,
      lastY: 0,
      hoveredPin: null,
      cursorWorld: { x: 0, y: 0 },
      contextWorld: null
    },

    timers: {
      bootstrapPoll: null,
      chatlogPoll: null,
      rafPulse: null,
      liveFlash: null
    }
  };

  const els = {};

  function cacheElements() {
    els.body = document.body;
    els.customTheme = document.getElementById('user-custom-theme');
    els.mapImg = document.getElementById('map-source-img');

    els.viewLauncher = document.getElementById('view-launcher');
    els.launcherHeading = document.getElementById('launcher-heading');
    els.launcherTaxiCount = document.getElementById('launcher-taxi-count');
    els.launcherTruckerCount = document.getElementById('launcher-trucker-count');
    els.launcherStatusText = document.getElementById('launcher-status-text');

    els.viewWorkspace = document.getElementById('view-workspace');
    els.btnGoLauncher = document.getElementById('btn-go-launcher');
    els.btnModeTaxi = document.getElementById('btn-mode-taxi');
    els.btnModeCamionero = document.getElementById('btn-mode-camionero');
    els.btnTogglePins = document.getElementById('btn-toggle-pins');
    els.btnToggleOntop = document.getElementById('btn-toggle-ontop');
    els.btnToggleChatlog = document.getElementById('btn-toggle-chatlog');
    els.btnCommands = document.getElementById('btn-commands');
    els.popoverCommands = document.getElementById('popover-commands');

    els.warningsBar = document.getElementById('warnings-bar');
    els.warningsText = document.getElementById('warnings-text');
    els.btnDismissWarnings = document.getElementById('btn-dismiss-warnings');

    els.panelTaxi = document.getElementById('panel-taxi');
    els.taxiPanelHeading = document.getElementById('taxi-panel-heading');
    els.taxiSessionTrips = document.getElementById('taxi-session-trips');
    els.taxiOriginName = document.getElementById('taxi-origin-name');
    els.taxiOriginCoords = document.getElementById('taxi-origin-coords');
    els.btnTaxiArrived = document.getElementById('btn-taxi-arrived');
    els.btnTaxiPickOrigin = document.getElementById('btn-taxi-pick-origin');
    els.taxiSearch = document.getElementById('taxi-search');
    els.taxiCategoryChips = document.getElementById('taxi-category-chips');
    els.taxiHotspotChips = document.getElementById('taxi-hotspot-chips');
    els.taxiRouteDist = document.getElementById('taxi-route-dist');
    els.taxiRouteEta = document.getElementById('taxi-route-eta');
    els.taxiFichaInput = document.getElementById('taxi-ficha-input');
    els.taxiRouteFare = document.getElementById('taxi-route-fare');
    els.taxiRouteSummary = document.getElementById('taxi-route-summary');
    els.cmdTaxiFichaVal = document.getElementById('cmd-taxi-ficha-val');
    els.taxiSelectedCard = document.getElementById('taxi-selected-card');
    els.taxiSelectedName = document.getElementById('taxi-selected-name');
    els.taxiSelectedCat = document.getElementById('taxi-selected-cat');
    els.taxiSelectedMeta = document.getElementById('taxi-selected-meta');
    els.taxiSelectedNote = document.getElementById('taxi-selected-note');
    els.btnEditSelectedPlace = document.getElementById('btn-edit-selected-place');
    els.btnDeleteSelectedPlace = document.getElementById('btn-delete-selected-place');
    els.taxiResultsCount = document.getElementById('taxi-results-count');
    els.taxiResults = document.getElementById('taxi-results');
    els.btnOpenAddPlace = document.getElementById('btn-open-add-place');

    els.panelCamionero = document.getElementById('panel-camionero');
    els.truckerPanelHeading = document.getElementById('trucker-panel-heading');
    els.truckerLevelBadge = document.getElementById('trucker-level-badge');
    els.truckerSubmodeSwitch = document.getElementById('trucker-submode-switch');
    els.truckerDepotLabel = document.getElementById('trucker-depot-label');
    els.truckerDepotList = document.getElementById('trucker-depot-list');
    els.truckerCargoChips = document.getElementById('trucker-cargo-chips');
    els.btnFocusTunnel = document.getElementById('btn-focus-tunnel');
    els.tunnelTitle = document.getElementById('tunnel-title');
    els.tunnelSaving = document.getElementById('tunnel-saving');
    els.tunnelNote = document.getElementById('tunnel-note');
    els.truckerRouteDist = document.getElementById('trucker-route-dist');
    els.truckerRouteEta = document.getElementById('trucker-route-eta');
    els.truckerRouteShortcut = document.getElementById('trucker-route-shortcut');
    els.truckerRoutes = document.getElementById('trucker-routes');
    els.truckerLevelSelect = document.getElementById('trucker-level-select');
    els.truckerVipWrap = document.getElementById('trucker-vip-wrap');
    els.truckerVipToggle = document.getElementById('trucker-vip-toggle');
    els.btnTruckerAddTrip = document.getElementById('btn-trucker-add-trip');
    els.btnTruckerReset = document.getElementById('btn-trucker-reset');
    els.truckerSessionTrips = document.getElementById('trucker-session-trips');
    els.truckerSessionEarned = document.getElementById('trucker-session-earned');
    els.truckerTableSummaryLabel = document.getElementById('trucker-table-summary-label');
    els.truckerTableHead = document.getElementById('trucker-table-head');
    els.truckerLevelsTbody = document.getElementById('trucker-levels-tbody');
    els.truckerVehicles = document.getElementById('trucker-vehicles');
    els.truckerCmdStrip = document.getElementById('trucker-cmd-strip');

    els.mapStage = document.getElementById('map-stage');
    els.mapCanvas = document.getElementById('map-canvas');
    els.mapPickBanner = document.getElementById('map-pick-banner');
    els.btnCancelPickOrigin = document.getElementById('btn-cancel-pick-origin');
    els.mapContextMenu = document.getElementById('map-context-menu');
    els.ctxCoordsLabel = document.getElementById('ctx-coords-label');
    els.telemetryCoords = document.getElementById('telemetry-coords');
    els.telemetryRegion = document.getElementById('telemetry-region');
    els.telemetryZoom = document.getElementById('telemetry-zoom');
    els.telemetryLive = document.getElementById('telemetry-live');
    els.toastRegion = document.getElementById('toast-region');

    els.dialogAddPlace = document.getElementById('dialog-add-place');
    els.dialogAddTitle = document.getElementById('dialog-add-title');
    els.formAddPlace = document.getElementById('form-add-place');
    els.btnCloseAddDialog = document.getElementById('btn-close-add-dialog');
    els.btnCancelAddPlace = document.getElementById('btn-cancel-add-place');
    els.btnSubmitAddPlace = document.getElementById('btn-submit-add-place');
    els.placeNombre = document.getElementById('place-nombre');
    els.placeCategoria = document.getElementById('place-categoria');
    els.placeRegion = document.getElementById('place-region');
    els.placeX = document.getElementById('place-x');
    els.placeY = document.getElementById('place-y');
    els.placeAliases = document.getElementById('place-aliases');
    els.placeNota = document.getElementById('place-nota');
    els.placeIcono = document.getElementById('place-icono');
    els.placeDestacado = document.getElementById('place-destacado');

    els.dialogConfirmDelete = document.getElementById('dialog-confirm-delete');
    els.deletePlaceName = document.getElementById('delete-place-name');
    els.btnCloseDeleteDialog = document.getElementById('btn-close-delete-dialog');
    els.btnCancelDeletePlace = document.getElementById('btn-cancel-delete-place');
    els.btnConfirmDeletePlace = document.getElementById('btn-confirm-delete-place');
  }

  /* RPC transport compatible with both Tauri v2 and --preview-http */
  async function rpc(cmd, payload = {}) {
    if (IS_TAURI) {
      return window.__TAURI__.core.invoke(cmd, payload);
    }
    const response = await fetch(`/api/${cmd}`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(payload)
    });
    if (!response.ok) {
      const msg = await response.text().catch(() => response.statusText);
      throw new Error(`RPC ${cmd} fallo (${response.status}): ${msg}`);
    }
    return response.json();
  }

  /* Formatters */
  function clamp(val, min, max) {
    return Math.min(max, Math.max(min, val));
  }

  function fmtInt(n) {
    return Math.round(Number(n) || 0).toLocaleString('es-AR');
  }

  function fmtCurrency(n) {
    return '$' + Math.round(Number(n) || 0).toLocaleString('es-AR');
  }

  function fmtKm(meters) {
    const km = (Number(meters) || 0) / 1000;
    return `${km.toFixed(2)} km`;
  }

  function fmtEta(seconds) {
    const s = Math.max(0, Math.round(Number(seconds) || 0));
    const mins = Math.floor(s / 60);
    const rem = s % 60;
    if (mins === 0) return `${rem} s`;
    return `${mins} m ${String(rem).padStart(2, '0')} s`;
  }

  function fmtCoordPair(x, y) {
    return `X ${Math.round(Number(x) || 0)} · Y ${Math.round(Number(y) || 0)}`;
  }

  /* GTA SA coordinate projection */
  function worldToBase(wx, wy) {
    return {
      bx: ((wx - WORLD_MIN) * MAP_SIZE) / WORLD_SPAN,
      by: ((WORLD_MAX - wy) * MAP_SIZE) / WORLD_SPAN
    };
  }

  function baseToWorld(bx, by) {
    return {
      wx: (bx * WORLD_SPAN) / MAP_SIZE + WORLD_MIN,
      wy: WORLD_MAX - (by * WORLD_SPAN) / MAP_SIZE
    };
  }

  function baseToScreen(bx, by) {
    const rect = els.mapCanvas.getBoundingClientRect();
    return {
      sx: (bx - state.camera.cx) * state.camera.zoom + rect.width / 2,
      sy: (by - state.camera.cy) * state.camera.zoom + rect.height / 2
    };
  }

  function screenToBase(sx, sy) {
    const rect = els.mapCanvas.getBoundingClientRect();
    return {
      bx: (sx - rect.width / 2) / state.camera.zoom + state.camera.cx,
      by: (sy - rect.height / 2) / state.camera.zoom + state.camera.cy
    };
  }

  function worldToScreen(wx, wy) {
    const { bx, by } = worldToBase(wx, wy);
    return baseToScreen(bx, by);
  }

  function screenToWorld(sx, sy) {
    const { bx, by } = screenToBase(sx, sy);
    return baseToWorld(bx, by);
  }

  function inferRegion(wx, wy) {
    if (wx > 200 && wy < -700) return 'Los Santos';
    if (wx < -1150 && wy > -900 && wy < 1600) return 'San Fierro';
    if (wx > 700 && wy > 550) return 'Las Venturas';
    if (wx <= 700 && wy > 600) return 'Tierra Robada / Bone County';
    if (wx < -300 && wy <= -900) return 'Whetstone / Flint County';
    return 'Red County';
  }

  /* Notifications */
  function showToast(title, detail = '', variant = 'taxi', action = null) {
    const item = document.createElement('div');
    item.className = `toast-item toast-item--${variant}`;

    const head = document.createElement('div');
    head.className = 'toast-item__head';

    const titleEl = document.createElement('strong');
    titleEl.textContent = title;
    head.appendChild(titleEl);

    if (action && typeof action.onClick === 'function') {
      const btn = document.createElement('button');
      btn.type = 'button';
      btn.className = 'btn btn--ghost btn--xs';
      btn.textContent = action.label;
      btn.addEventListener('click', () => {
        action.onClick();
        item.remove();
      });
      head.appendChild(btn);
    }

    item.appendChild(head);

    if (detail) {
      const detailEl = document.createElement('div');
      detailEl.className = 'toast-item__detail';
      detailEl.textContent = detail;
      item.appendChild(detailEl);
    }

    els.toastRegion.appendChild(item);
    while (els.toastRegion.children.length > 4) {
      els.toastRegion.firstElementChild.remove();
    }

    window.setTimeout(() => {
      item.remove();
    }, 4200);
  }

  async function copyCommand(text, triggerEl = null) {
    let copied = false;
    try {
      if (navigator.clipboard && navigator.clipboard.writeText) {
        await navigator.clipboard.writeText(text);
        copied = true;
      }
    } catch (_err) {
      copied = false;
    }

    if (!copied) {
      const ta = document.createElement('textarea');
      ta.value = text;
      ta.setAttribute('readonly', '');
      ta.style.position = 'fixed';
      ta.style.opacity = '0';
      document.body.appendChild(ta);
      ta.select();
      try {
        copied = document.execCommand('copy');
      } catch (_err) {
        copied = false;
      }
      ta.remove();
    }

    if (triggerEl) {
      triggerEl.setAttribute('data-copied', 'true');
      window.setTimeout(() => triggerEl.removeAttribute('data-copied'), 900);
    }

    showToast(copied ? `Copiado: ${text}` : 'No se pudo copiar', '', copied ? 'ok' : 'err');
  }

  /* View transitions with reduced motion guard and focus transfer */
  function focusHeading(el) {
    if (!el) return;
    try {
      el.focus({ preventScroll: true });
    } catch (_err) {
      el.focus();
    }
  }

  function runViewTransition(updateDom, focusTarget) {
    const canTransition =
      !REDUCED_MOTION_MQ.matches &&
      typeof document.startViewTransition === 'function';

    if (canTransition) {
      const vt = document.startViewTransition(() => {
        updateDom();
      });
      vt.finished.finally(() => {
        focusHeading(focusTarget);
        resizeCanvas();
        renderMap();
      });
    } else {
      updateDom();
      focusHeading(focusTarget);
      resizeCanvas();
      renderMap();
    }
  }

  function openWorkspace(mode) {
    const nextMode = mode === 'camionero' ? 'camionero' : 'taxi';
    const focusEl = nextMode === 'taxi' ? els.taxiPanelHeading : els.truckerPanelHeading;

    runViewTransition(() => {
      state.view = 'workspace';
      state.mode = nextMode;
      state.taxi.pickOriginMode = false;
      syncViewDom();
    }, focusEl);

    window.requestAnimationFrame(() => {
      resizeCanvas();
      if (!state.hasFittedCamera) {
        applyCameraPreset('SA');
        state.hasFittedCamera = true;
      } else {
        renderMap();
      }
    });
  }

  function returnToLauncher() {
    hideContextMenu();
    setPickOriginMode(false);

    runViewTransition(() => {
      state.view = 'launcher';
      syncViewDom();
    }, els.launcherHeading);
  }

  function switchMode(mode) {
    const nextMode = mode === 'camionero' ? 'camionero' : 'taxi';
    if (state.view !== 'workspace') {
      openWorkspace(nextMode);
      return;
    }
    if (state.mode === nextMode) return;

    hideContextMenu();
    setPickOriginMode(false);
    const focusEl = nextMode === 'taxi' ? els.taxiPanelHeading : els.truckerPanelHeading;

    runViewTransition(() => {
      state.mode = nextMode;
      syncViewDom();
    }, focusEl);
  }

  function syncViewDom() {
    els.body.dataset.view = state.view;
    els.body.dataset.mode = state.mode;

    const isLauncher = state.view === 'launcher';
    els.viewLauncher.hidden = !isLauncher;
    els.viewWorkspace.hidden = isLauncher;

    const isTaxi = state.mode === 'taxi';
    els.panelTaxi.hidden = !isTaxi;
    els.panelCamionero.hidden = isTaxi;

    els.btnModeTaxi.setAttribute('aria-pressed', String(isTaxi));
    els.btnModeCamionero.setAttribute('aria-pressed', String(!isTaxi));

    els.mapPickBanner.hidden = !state.taxi.pickOriginMode;
    els.mapCanvas.dataset.picking = String(state.taxi.pickOriginMode);
    els.btnTaxiPickOrigin.setAttribute('aria-pressed', String(state.taxi.pickOriginMode));

    syncPulseLoop();
  }

  /* Bootstrap & Live Hot-Reload */
  function applyBootstrap(data, isHotReload = false) {
    if (!data) return;

    const prevRevision = state.revision;
    state.revision = data.revision ?? state.revision;
    state.config = {
      window: { ...DEFAULT_CONFIG.window, ...(data.config?.window || {}) },
      taxi: { ...DEFAULT_CONFIG.taxi, ...(data.config?.taxi || {}) },
      camionero: { ...DEFAULT_CONFIG.camionero, ...(data.config?.camionero || {}) },
      chatlog: { ...DEFAULT_CONFIG.chatlog, ...(data.config?.chatlog || {}) }
    };

    state.taxiLocations = Array.isArray(data.taxi_locations) ? data.taxi_locations : [];
    state.camionero = data.camionero || null;
    state.warnings = Array.isArray(data.warnings) ? data.warnings : [];
    state.dataDir = data.data_dir || '';
    state.alwaysOnTop = Boolean(data.always_on_top ?? state.config.window.always_on_top);
    state.chatlogActive = Boolean(data.chatlog_active);

    if (typeof data.custom_css === 'string') {
      els.customTheme.textContent = data.custom_css;
    }

    if (!state.taxi.originCustomized) {
      state.taxi.origin = {
        nombre: state.config.taxi.central_nombre,
        x: Number(state.config.taxi.central_x) || 1753.0,
        y: Number(state.config.taxi.central_y) || -1952.0
      };
    }

    if (!isHotReload) {
      const defaultFicha = clamp(Number(state.config.taxi.default_ficha) || 20, 2, 50);
      state.taxi.fichaPrice = defaultFicha;
      els.taxiFichaInput.value = String(defaultFicha);
      updateFichaCommandButton();

      const cfgLevel = clamp(Number(state.config.camionero.nivel_actual) || 2, 1, 6);
      state.trucker.level = cfgLevel;
      els.truckerLevelSelect.value = String(cfgLevel);

      const defMode = state.config.window.default_mode;
      if (defMode === 'taxi' || defMode === 'camionero') {
        openWorkspace(defMode);
      }
    }

    renderLauncherStats();
    renderWarnings();
    syncToolbarToggles();
    renderTaxiOrigin();
    renderCamioneroPanel();
    syncChatlogPoller();

    runTaxiSearch();

    if (isHotReload && prevRevision !== null && prevRevision !== state.revision) {
      flashLiveIndicator();
      showToast('Datos recargados desde ./data', `Revision ${state.revision}`, 'ok');
    }

    renderMap();
  }

  function renderLauncherStats() {
    const locCount = state.taxiLocations.length;
    const routesCount = state.camionero?.rutas?.length || 0;
    const transpRoutesCount = state.camionero?.transportista?.rutas?.length || 0;
    const levelsCount = state.camionero?.niveles?.length || 6;

    els.launcherTaxiCount.textContent = `${fmtInt(locCount)} puntos cargados`;
    els.launcherTruckerCount.textContent = transpRoutesCount
      ? `${routesCount} rutas Camionero · ${transpRoutesCount} rutas Transportista`
      : `${routesCount} rutas · Lvl 1 a ${levelsCount}`;
    els.launcherStatusText.textContent =
      `S1\u2011FZ · ${fmtInt(locCount)} ubicaciones · ${fmtInt(DEFAULT_ROAD_NODES)} nodos viales · Recarga en vivo`;
  }

  function renderWarnings() {
    if (state.warnings.length > 0) {
      els.warningsText.textContent = state.warnings.join(' | ');
      els.warningsBar.hidden = false;
    } else {
      els.warningsBar.hidden = true;
    }
  }

  function syncToolbarToggles() {
    els.btnTogglePins.setAttribute('aria-pressed', String(state.showPins));
    els.btnToggleOntop.setAttribute('aria-pressed', String(state.alwaysOnTop));
    els.btnToggleChatlog.setAttribute('aria-pressed', String(state.chatlogActive));
  }

  function flashLiveIndicator() {
    els.telemetryLive.classList.add('is-pulsing');
    if (state.timers.liveFlash) window.clearTimeout(state.timers.liveFlash);
    state.timers.liveFlash = window.setTimeout(() => {
      els.telemetryLive.classList.remove('is-pulsing');
    }, 1800);
  }

  async function refreshBootstrap(isHotReload = false) {
    try {
      const data = await rpc('get_bootstrap', {});
      if (isHotReload && state.revision !== null && data.revision === state.revision) {
        return;
      }
      applyBootstrap(data, isHotReload);
    } catch (err) {
      if (!isHotReload) {
        showToast('Error al cargar configuracion', String(err.message || err), 'err');
      }
    }
  }

  async function loadMapImage() {
    try {
      let srcUrl = '/data/san_andreas_base_1536.png';
      if (IS_TAURI) {
        const buf = await window.__TAURI__.core.invoke('get_map_image');
        const bytes = buf instanceof Uint8Array ? buf : new Uint8Array(buf);
        if (state.mapBlobUrl) URL.revokeObjectURL(state.mapBlobUrl);
        state.mapBlobUrl = URL.createObjectURL(new Blob([bytes], { type: 'image/png' }));
        srcUrl = state.mapBlobUrl;
      }

      els.mapImg.src = srcUrl;
      if (els.mapImg.complete && els.mapImg.naturalWidth > 0) {
        state.mapReady = true;
        renderMap();
      } else {
        els.mapImg.addEventListener(
          'load',
          () => {
            state.mapReady = true;
            if (state.view === 'workspace' && !state.hasFittedCamera) {
              applyCameraPreset('SA');
              state.hasFittedCamera = true;
            } else {
              renderMap();
            }
          },
          { once: true }
        );
      }
    } catch (err) {
      showToast('No se pudo cargar el mapa base', String(err.message || err), 'err');
    }
  }

  /* Taxi logic */
  function renderTaxiOrigin() {
    const o = state.taxi.origin;
    els.taxiOriginName.textContent = o.nombre;
    els.taxiOriginCoords.textContent = fmtCoordPair(o.x, o.y);
    els.taxiSessionTrips.textContent = String(state.taxi.sessionTrips);
    els.btnTaxiArrived.disabled = !state.taxi.selected;
  }

  function updateFichaCommandButton() {
    const val = clamp(Math.round(Number(state.taxi.fichaPrice) || 20), 2, 50);
    state.taxi.fichaPrice = val;
    const cmd = `/ficha ${val}`;
    els.cmdTaxiFichaVal.textContent = cmd;
    els.cmdTaxiFichaVal.dataset.copy = cmd;
    const popFicha = els.popoverCommands.querySelector('[data-copy^="/ficha "]');
    if (popFicha) {
      popFicha.textContent = cmd;
      popFicha.dataset.copy = cmd;
    }
  }

  function recalcTaxiFareFromRoute() {
    const route = state.taxi.route;
    if (!route) {
      els.taxiRouteDist.textContent = '-- km';
      els.taxiRouteEta.textContent = '--';
      els.taxiRouteFare.textContent = '~$0';
      els.taxiRouteSummary.textContent = 'Elegi un destino para calcular ruta calle por calle.';
      return;
    }

    const ticks = Number(route.ticks) || Math.max(1, Math.ceil((Number(route.tiempo_s) || 0) / (state.config.taxi.tick_seconds || 15)));
    const fare = ticks * state.taxi.fichaPrice;
    route.ficha_estimada = fare;

    els.taxiRouteDist.textContent = fmtKm(route.distancia_m);
    els.taxiRouteEta.textContent = fmtEta(route.tiempo_s);
    els.taxiRouteFare.textContent = `~${fmtCurrency(fare)}`;
    els.taxiRouteSummary.textContent = `${ticks} ticks de ${state.config.taxi.tick_seconds} s a $${state.taxi.fichaPrice} por ficha.`;
  }

  function renderTaxiSelectedCard() {
    const sel = state.taxi.selected;
    els.btnTaxiArrived.disabled = !sel;

    if (!sel) {
      els.taxiSelectedCard.hidden = true;
      return;
    }

    els.taxiSelectedCard.hidden = false;
    els.taxiSelectedName.textContent = sel.nombre;
    els.taxiSelectedCat.textContent = sel.categoria || 'punto';
    els.taxiSelectedMeta.textContent = `${sel.region || 'San Andreas'} · ${fmtCoordPair(sel.x, sel.y)}`;
    els.taxiSelectedNote.textContent = sel.nota || 'Destino activo en el mapa.';
  }

  async function runTaxiSearch() {
    const seq = ++state.taxi.searchSeq;
    const query = state.taxi.query.trim();
    const categoria = state.taxi.category === 'todos' ? null : state.taxi.category;

    let hits = [];
    try {
      const resp = await rpc('search_taxi', { query, categoria, limit: 60 });
      if (seq !== state.taxi.searchSeq) return;
      hits = Array.isArray(resp) ? resp : [];
    } catch (_err) {
      if (seq !== state.taxi.searchSeq) return;
      const qLower = query.toLowerCase();
      hits = state.taxiLocations
        .filter((loc) => (!categoria || loc.categoria === categoria))
        .filter((loc) => !qLower || loc.nombre.toLowerCase().includes(qLower))
        .slice(0, 60)
        .map((loc) => ({ score: 1, location: loc }));
    }

    state.taxi.results = hits;
    state.taxi.highlightIdx = hits.length > 0 ? 0 : -1;
    renderTaxiResults();
  }

  function renderTaxiResults() {
    const list = els.taxiResults;
    list.textContent = '';

    const hits = state.taxi.results;
    els.taxiResultsCount.textContent = `${hits.length} resultados`;

    if (hits.length === 0) {
      const empty = document.createElement('div');
      empty.className = 'results-empty';
      empty.textContent = 'Sin coincidencias. Proba otro termino o guarda el punto con clic derecho en el mapa.';
      list.appendChild(empty);
      return;
    }

    const frag = document.createDocumentFragment();
    hits.forEach((hit, index) => {
      const loc = hit.location || hit;
      const btn = document.createElement('button');
      btn.type = 'button';
      btn.className = 'result-item';
      btn.setAttribute('role', 'option');

      const isSelected = Boolean(state.taxi.selected && state.taxi.selected.id === loc.id);
      btn.setAttribute('aria-selected', String(isSelected));
      if (index === state.taxi.highlightIdx) {
        btn.classList.add('is-active');
      }

      const top = document.createElement('div');
      top.className = 'result-item__top';

      const title = document.createElement('span');
      title.className = 'result-item__title';
      title.textContent = loc.nombre;

      const cat = document.createElement('span');
      cat.className = 'tag-badge';
      cat.textContent = loc.categoria || 'lugar';

      top.appendChild(title);
      top.appendChild(cat);

      const sub = document.createElement('div');
      sub.className = 'result-item__sub tabular';

      const reg = document.createElement('span');
      reg.textContent = loc.region || 'San Andreas';

      const coords = document.createElement('span');
      coords.textContent = fmtCoordPair(loc.x, loc.y);

      sub.appendChild(reg);
      sub.appendChild(coords);

      btn.appendChild(top);
      btn.appendChild(sub);

      btn.addEventListener('click', () => {
        state.taxi.highlightIdx = index;
        selectTaxiDestination(loc, true);
      });

      frag.appendChild(btn);
    });

    list.appendChild(frag);
  }

  async function selectTaxiDestination(loc, frameAfter = true) {
    if (!loc) return;
    state.taxi.selected = loc;
    renderTaxiSelectedCard();
    renderTaxiResults();
    await computeTaxiRoute(frameAfter);
  }

  async function computeTaxiRoute(frameAfter = false) {
    const dest = state.taxi.selected;
    if (!dest) {
      state.taxi.route = null;
      recalcTaxiFareFromRoute();
      renderMap();
      return;
    }

    const seq = ++state.taxi.routeSeq;
    const o = state.taxi.origin;

    try {
      const route = await rpc('compute_route', {
        ox: Number(o.x),
        oy: Number(o.y),
        dx: Number(dest.x),
        dy: Number(dest.y),
        ficha_price: Number(state.taxi.fichaPrice)
      });
      if (seq !== state.taxi.routeSeq) return;
      state.taxi.route = route;
      recalcTaxiFareFromRoute();
      if (frameAfter) {
        frameActiveRoute();
      } else {
        renderMap();
      }
      syncPulseLoop();
    } catch (err) {
      if (seq !== state.taxi.routeSeq) return;
      showToast('No se pudo calcular la ruta', String(err.message || err), 'err');
    }
  }

  function handleTaxiArrived() {
    if (!state.taxi.selected) return;
    const dest = state.taxi.selected;
    state.taxi.origin = {
      nombre: dest.nombre,
      x: Number(dest.x),
      y: Number(dest.y)
    };
    state.taxi.originCustomized = true;
    state.taxi.sessionTrips += 1;
    state.taxi.selected = null;
    state.taxi.route = null;

    renderTaxiOrigin();
    renderTaxiSelectedCard();
    recalcTaxiFareFromRoute();
    renderTaxiResults();
    syncPulseLoop();
    renderMap();

    els.taxiSearch.value = '';
    state.taxi.query = '';
    runTaxiSearch();
    els.taxiSearch.focus();
    showToast('Viaje sumado', `Origen actualizado: ${dest.nombre}`, 'ok');
  }

  function setPickOriginMode(enabled) {
    state.taxi.pickOriginMode = Boolean(enabled);
    els.mapPickBanner.hidden = !state.taxi.pickOriginMode;
    els.mapCanvas.dataset.picking = String(state.taxi.pickOriginMode);
    els.btnTaxiPickOrigin.setAttribute('aria-pressed', String(state.taxi.pickOriginMode));
  }

  /* Camionero & Transportista logic */
  function isTransportistaSubmode() {
    return state.trucker.submode === 'transportista' && Boolean(state.camionero?.transportista);
  }

  function getActiveDepot() {
    const depositos = state.camionero?.depositos || [];
    return (
      depositos.find((d) => d.id === state.trucker.depotId) ||
      depositos.find((d) => d.principal) ||
      depositos[0] || {
        id: 'easter-basin-sf',
        nombre: 'Easter Basin (SF)',
        region: 'San Fierro',
        x: -1561.1,
        y: 311.1
      }
    );
  }

  function getActiveTransportistaBase() {
    const bases = state.camionero?.transportista?.bases || [];
    return (
      bases.find((b) => b.id === state.trucker.selectedBaseId) ||
      bases[0] || {
        id: 'base-transportista-lv',
        nombre: 'Sede Transportista (LV)',
        region: 'Las Venturas · Aeropuerto',
        x: 1520.0,
        y: 1460.0
      }
    );
  }

  function getTruckerOrigin() {
    if (state.trucker.customOrigin) return state.trucker.customOrigin;
    if (isTransportistaSubmode()) {
      if (state.trucker.selectedRouteOrigin) return state.trucker.selectedRouteOrigin;
      const base = getActiveTransportistaBase();
      return { nombre: base.nombre, x: base.x, y: base.y };
    }
    const dep = getActiveDepot();
    return { nombre: dep.nombre, x: dep.x, y: dep.y };
  }

  function getLevelInfo(lvl) {
    if (isTransportistaSubmode()) {
      const niveles = state.camionero?.transportista?.niveles || [];
      return (
        niveles.find((n) => Number(n.nivel) === Number(lvl)) || {
          nivel: lvl,
          pago_base: 2150,
          bonus_vip: 50
        }
      );
    }
    const niveles = state.camionero?.niveles || [];
    return niveles.find((n) => Number(n.nivel) === Number(lvl)) || { nivel: lvl, pago_base: 1500 };
  }

  function switchTruckerSubmode(submode) {
    const next = submode === 'transportista' && state.camionero?.transportista ? 'transportista' : 'camionero';
    if (state.trucker.submode === next) return;
    state.trucker.submode = next;
    state.trucker.customOrigin = null;
    state.trucker.selectedRouteOrigin = null;
    state.trucker.selectedRouteId = null;
    state.trucker.selectedTarget = null;
    state.trucker.route = null;
    els.truckerRouteDist.textContent = '-- km';
    els.truckerRouteEta.textContent = '--';
    renderCamioneroPanel();
    syncPulseLoop();
    renderMap();
  }

  function renderTableHeaders(cols) {
    const tr = document.createElement('tr');
    cols.forEach((label) => {
      const th = document.createElement('th');
      th.textContent = label;
      tr.appendChild(th);
    });
    els.truckerTableHead.textContent = '';
    els.truckerTableHead.appendChild(tr);
  }

  function renderCamioneroPanel() {
    const cam = state.camionero;
    if (!cam) return;

    const isTransp = isTransportistaSubmode();
    const transp = cam.transportista;

    if (els.truckerSubmodeSwitch) {
      els.truckerSubmodeSwitch.querySelectorAll('[data-submode]').forEach((btn) => {
        const active = btn.dataset.submode === (isTransp ? 'transportista' : 'camionero');
        btn.setAttribute('aria-pressed', String(active));
        if (btn.dataset.submode === 'transportista') {
          btn.disabled = !transp;
        }
      });
    }

    els.truckerPanelHeading.textContent = isTransp ? 'Despacho Transportista' : 'Despacho Camionero';
    els.truckerDepotLabel.textContent = isTransp
      ? 'Puntos clave Transportista (LV / SF)'
      : 'Deposito de salida';
    els.truckerVipWrap.hidden = !isTransp;

    // Depots or Transportista key bases
    els.truckerDepotList.textContent = '';
    if (isTransp && transp) {
      const activeBase = getActiveTransportistaBase();
      state.trucker.selectedBaseId = activeBase.id;
      (transp.bases || []).forEach((base) => {
        const btn = document.createElement('button');
        btn.type = 'button';
        btn.className = 'depot-btn';
        btn.textContent = base.nombre;
        btn.title = `${base.region} · ${base.nota || ''}`;
        btn.setAttribute('aria-pressed', String(base.id === state.trucker.selectedBaseId && !state.trucker.customOrigin));
        btn.addEventListener('click', () => {
          state.trucker.selectedBaseId = base.id;
          state.trucker.customOrigin = null;
          renderCamioneroPanel();
          panToWorld(base.x, base.y, 1.35);
        });
        els.truckerDepotList.appendChild(btn);
      });
    } else {
      const activeDep = getActiveDepot();
      state.trucker.depotId = activeDep.id;
      (cam.depositos || []).forEach((dep) => {
        const btn = document.createElement('button');
        btn.type = 'button';
        btn.className = 'depot-btn';
        btn.textContent = dep.nombre;
        btn.setAttribute('aria-pressed', String(dep.id === state.trucker.depotId && !state.trucker.customOrigin));
        btn.addEventListener('click', () => {
          state.trucker.depotId = dep.id;
          state.trucker.customOrigin = null;
          renderCamioneroPanel();
          if (state.trucker.selectedTarget) {
            computeTruckerRoute(true);
          } else {
            panToWorld(dep.x, dep.y, 1.35);
          }
        });
        els.truckerDepotList.appendChild(btn);
      });
    }

    // Filter chips
    const filterList = isTransp
      ? ['Todos', 'Corto', 'Medio', 'Largo']
      : ['Todos', 'Ropa', '24/7', 'Armas', 'Drogas'];
    const activeFilter = isTransp ? state.trucker.transportistaFilter : state.trucker.cargoFilter;
    els.truckerCargoChips.textContent = '';
    filterList.forEach((val) => {
      const chip = document.createElement('button');
      chip.type = 'button';
      chip.className = 'chip chip--trucker';
      chip.dataset.cargo = val;
      chip.setAttribute('aria-pressed', String(activeFilter === val));
      chip.textContent = val;
      els.truckerCargoChips.appendChild(chip);
    });

    // Callout banner (Flint Tunnel vs DFT-30 call cycle)
    if (isTransp && transp) {
      els.tunnelTitle.textContent = 'Llamadas DFT-30 · cada 5 min';
      els.tunnelSaving.textContent = 'Lvl 3 Camio';
      els.tunnelNote.textContent = `${transp.requisito}. ${transp.cadencia_llamadas}`;
    } else if (cam.atajo_troncal) {
      els.tunnelTitle.textContent = cam.atajo_troncal.nombre;
      els.tunnelSaving.textContent = `-${cam.atajo_troncal.ahorro_ida_m} m ida`;
      els.tunnelNote.textContent = cam.atajo_troncal.nota;
    }

    if (!state.trucker.selectedTarget) {
      els.truckerRouteShortcut.textContent = isTransp
        ? 'Elegi un recorrido para trazar punto de carga -> entrega con DFT-30.'
        : 'Elegi una entrega para trazar la salida desde el deposito.';
    }

    // Level selector & table
    const currentLvl = isTransp ? state.trucker.transportistaLevel : state.trucker.level;
    els.truckerLevelBadge.textContent = String(currentLvl);
    els.truckerLevelSelect.textContent = '';
    els.truckerLevelsTbody.textContent = '';

    if (isTransp && transp) {
      els.truckerTableSummaryLabel.textContent = 'Tabla de pagos Transportista S1 (Lvl 1 a 6) y DFT-30';
      renderTableHeaders(['Lvl', 'Viajes', 'Base', '+VIP', 'Total VIP']);
      els.truckerVipToggle.checked = Boolean(state.trucker.transportistaVip);

      (transp.niveles || []).forEach((lvl) => {
        const bonus = Number(lvl.bonus_vip || 0);
        const totalVip = Number(lvl.pago_base) + bonus;
        const optAmount = state.trucker.transportistaVip ? totalVip : lvl.pago_base;
        const opt = document.createElement('option');
        opt.value = String(lvl.nivel);
        opt.textContent = `Lvl ${lvl.nivel} (${fmtCurrency(optAmount)}${state.trucker.transportistaVip ? ' VIP' : ''})`;
        if (Number(lvl.nivel) === Number(currentLvl)) opt.selected = true;
        els.truckerLevelSelect.appendChild(opt);

        const tr = document.createElement('tr');
        if (Number(lvl.nivel) === Number(currentLvl)) {
          tr.className = 'is-current-lvl';
        }
        [
          `Lvl ${lvl.nivel}`,
          String(lvl.viajes_req),
          fmtCurrency(lvl.pago_base),
          `+${fmtCurrency(bonus)}`,
          fmtCurrency(totalVip)
        ].forEach((txt) => {
          const td = document.createElement('td');
          td.textContent = txt;
          tr.appendChild(td);
        });
        els.truckerLevelsTbody.appendChild(tr);
      });

      els.truckerVehicles.textContent = '';
      const row = document.createElement('div');
      row.className = 'vehicle-row';
      const name = document.createElement('strong');
      name.textContent = 'DFT-30 (Requerido)';
      const note = document.createElement('span');
      note.textContent = transp.vehiculo;
      row.appendChild(name);
      row.appendChild(note);
      els.truckerVehicles.appendChild(row);
    } else {
      els.truckerTableSummaryLabel.textContent = 'Tabla de pagos S1 (Lvl 1 a 6) y unidades';
      renderTableHeaders(['Lvl', 'Viajes', 'Pago', 'Drogas', 'Armas']);

      (cam.niveles || []).forEach((lvl) => {
        const opt = document.createElement('option');
        opt.value = String(lvl.nivel);
        opt.textContent = `Lvl ${lvl.nivel} (${fmtCurrency(lvl.pago_base)})`;
        if (Number(lvl.nivel) === Number(currentLvl)) opt.selected = true;
        els.truckerLevelSelect.appendChild(opt);

        const tr = document.createElement('tr');
        if (Number(lvl.nivel) === Number(currentLvl)) {
          tr.className = 'is-current-lvl';
        }
        [
          `Lvl ${lvl.nivel}`,
          String(lvl.viajes_req),
          fmtCurrency(lvl.pago_base),
          String(lvl.drogas || ''),
          String(lvl.armas || '')
        ].forEach((txt) => {
          const td = document.createElement('td');
          td.textContent = txt;
          tr.appendChild(td);
        });
        els.truckerLevelsTbody.appendChild(tr);
      });

      els.truckerVehicles.textContent = '';
      (cam.vehiculos || []).forEach((veh) => {
        const row = document.createElement('div');
        row.className = 'vehicle-row';
        const name = document.createElement('strong');
        name.textContent = `${veh.nombre} (${veh.tipo})`;
        const note = document.createElement('span');
        note.textContent = veh.nota;
        row.appendChild(name);
        row.appendChild(note);
        els.truckerVehicles.appendChild(row);
      });
    }

    // Commands
    const cmds = isTransp && transp ? transp.comandos : cam.comandos;
    if (Array.isArray(cmds) && cmds.length > 0) {
      els.truckerCmdStrip.textContent = '';
      cmds.forEach((c) => {
        const btn = document.createElement('button');
        btn.type = 'button';
        btn.className = 'cmd-btn';
        btn.dataset.copy = c.cmd;
        btn.title = c.desc || c.cmd;
        btn.textContent = c.cmd;
        els.truckerCmdStrip.appendChild(btn);
      });
    }

    renderTruckerSession();
    renderTruckerRoutes();
  }

  function renderTruckerSession() {
    const isTransp = isTransportistaSubmode();
    els.truckerLevelBadge.textContent = String(
      isTransp ? state.trucker.transportistaLevel : state.trucker.level
    );
    els.truckerSessionTrips.textContent = String(
      isTransp ? state.trucker.transportistaSessionTrips : state.trucker.sessionTrips
    );
    els.truckerSessionEarned.textContent = fmtCurrency(
      isTransp ? state.trucker.transportistaSessionEarned : state.trucker.sessionEarned
    );
  }

  function renderTruckerRoutes() {
    const list = els.truckerRoutes;
    list.textContent = '';

    const isTransp = isTransportistaSubmode();
    if (isTransp) {
      const allRoutes = state.camionero?.transportista?.rutas || [];
      const filter = state.trucker.transportistaFilter;
      const filtered = allRoutes.filter((r) => filter === 'Todos' || r.categoria === filter);

      if (filtered.length === 0) {
        const empty = document.createElement('div');
        empty.className = 'results-empty';
        empty.textContent = 'Sin recorridos para esta duracion.';
        list.appendChild(empty);
        return;
      }

      const frag = document.createDocumentFragment();
      filtered.forEach((ruta) => {
        const btn = document.createElement('button');
        btn.type = 'button';
        btn.className = 'result-item result-item--trucker';
        btn.setAttribute('role', 'option');
        btn.setAttribute('aria-selected', String(state.trucker.selectedRouteId === ruta.id));

        const top = document.createElement('div');
        top.className = 'result-item__top';

        const title = document.createElement('span');
        title.className = 'result-item__title';
        title.textContent = ruta.nombre;

        const tier = (ruta.categoria || '').toLowerCase();
        const badge = document.createElement('span');
        badge.className =
          tier === 'corto'
            ? 'tag-badge tag-badge--corto'
            : tier === 'largo'
            ? 'tag-badge tag-badge--largo'
            : 'tag-badge tag-badge--medio';
        badge.textContent = `${ruta.categoria} · ${ruta.tiempo_ref || ''}`;

        top.appendChild(title);
        top.appendChild(badge);

        const sub = document.createElement('div');
        sub.className = 'result-item__sub tabular';

        const cargo = document.createElement('span');
        cargo.textContent = `${ruta.carga} · ${ruta.origen_nombre}`;

        const conv = document.createElement('span');
        conv.textContent = ruta.conviene || '';

        sub.appendChild(cargo);
        sub.appendChild(conv);

        const note = document.createElement('div');
        note.className = 'result-item__note';
        note.textContent = ruta.atajo || '';

        btn.appendChild(top);
        btn.appendChild(sub);
        if (ruta.atajo) btn.appendChild(note);

        btn.addEventListener('click', () => {
          selectTruckerRoute(ruta, true);
        });

        frag.appendChild(btn);
      });

      list.appendChild(frag);
      return;
    }

    const allRoutes = state.camionero?.rutas || [];
    const filter = state.trucker.cargoFilter;
    const filtered = allRoutes.filter((r) => filter === 'Todos' || r.cargo === filter);

    if (filtered.length === 0) {
      const empty = document.createElement('div');
      empty.className = 'results-empty';
      empty.textContent = 'Sin rutas para esta carga.';
      list.appendChild(empty);
      return;
    }

    const frag = document.createDocumentFragment();
    filtered.forEach((ruta) => {
      const btn = document.createElement('button');
      btn.type = 'button';
      btn.className = 'result-item result-item--trucker';
      btn.setAttribute('role', 'option');

      const isSelected = state.trucker.selectedRouteId === ruta.id;
      btn.setAttribute('aria-selected', String(isSelected));

      const top = document.createElement('div');
      top.className = 'result-item__top';

      const title = document.createElement('span');
      title.className = 'result-item__title';
      title.textContent = ruta.nombre;

      const badge = document.createElement('span');
      if (ruta.verified === false) {
        badge.className = 'tag-badge tag-badge--warn';
        badge.textContent = 'Plantilla editable';
      } else {
        badge.className = 'tag-badge';
        badge.textContent = ruta.cargo;
      }

      top.appendChild(title);
      top.appendChild(badge);

      const sub = document.createElement('div');
      sub.className = 'result-item__sub tabular';

      const zone = document.createElement('span');
      zone.textContent = ruta.zona;

      const refKm = document.createElement('span');
      refKm.textContent =
        typeof ruta.distancia_ref_km === 'number'
          ? `Ref. ${ruta.distancia_ref_km.toFixed(2)} km`
          : 'Editar x/y';

      sub.appendChild(zone);
      sub.appendChild(refKm);

      const note = document.createElement('div');
      note.className = 'result-item__note';
      note.textContent = ruta.atajo || '';

      btn.appendChild(top);
      btn.appendChild(sub);
      if (ruta.atajo) btn.appendChild(note);

      btn.addEventListener('click', () => {
        selectTruckerRoute(ruta, true);
      });

      frag.appendChild(btn);
    });

    list.appendChild(frag);
  }

  async function selectTruckerRoute(ruta, frameAfter = true) {
    state.trucker.selectedRouteId = ruta.id;
    if (isTransportistaSubmode()) {
      state.trucker.selectedRouteOrigin = {
        nombre: ruta.origen_nombre,
        x: Number(ruta.origen_x),
        y: Number(ruta.origen_y)
      };
      state.trucker.selectedTarget = {
        nombre: ruta.destino_nombre,
        x: Number(ruta.destino_x),
        y: Number(ruta.destino_y),
        atajo: ruta.atajo || '',
        carga: ruta.carga || '',
        tiempoRef: ruta.tiempo_ref || '',
        conviene: ruta.conviene || '',
        verified: ruta.verified !== false
      };
    } else {
      state.trucker.selectedRouteOrigin = null;
      state.trucker.selectedTarget = {
        nombre: ruta.nombre,
        x: Number(ruta.x),
        y: Number(ruta.y),
        atajo: ruta.atajo || '',
        refKm: ruta.distancia_ref_km,
        verified: ruta.verified !== false
      };
    }
    renderTruckerRoutes();
    await computeTruckerRoute(frameAfter);
  }

  async function computeTruckerRoute(frameAfter = false) {
    const isTransp = isTransportistaSubmode();
    const target = state.trucker.selectedTarget;
    if (!target) {
      state.trucker.route = null;
      els.truckerRouteDist.textContent = '-- km';
      els.truckerRouteEta.textContent = '--';
      els.truckerRouteShortcut.textContent = isTransp
        ? 'Elegi un recorrido para trazar punto de carga -> entrega con DFT-30.'
        : 'Elegi una entrega para trazar la salida desde el deposito.';
      renderMap();
      return;
    }

    const seq = ++state.trucker.routeSeq;
    const origin = getTruckerOrigin();

    try {
      const route = await rpc('compute_route', {
        ox: Number(origin.x),
        oy: Number(origin.y),
        dx: Number(target.x),
        dy: Number(target.y),
        ficha_price: 20
      });
      if (seq !== state.trucker.routeSeq) return;

      state.trucker.route = route;
      const avgKmh = isTransp ? 94 : 76;
      const truckEtaS = Math.round(((Number(route.distancia_m) || 0) / 1000 / avgKmh) * 3600);
      els.truckerRouteDist.textContent = fmtKm(route.distancia_m);
      els.truckerRouteEta.textContent = fmtEta(truckEtaS);

      if (isTransp) {
        const meta = [
          target.tiempoRef ? `Ref. S1: ${target.tiempoRef}` : '',
          target.carga ? `Carga: ${target.carga}` : ''
        ]
          .filter(Boolean)
          .join(' · ');
        els.truckerRouteShortcut.textContent = `${meta ? `${meta}. ` : ''}${target.atajo || 'Ruta vial A* DFT-30.'}`;
      } else {
        const refLabel = typeof target.refKm === 'number' ? `Ref. S1: ${target.refKm.toFixed(2)} km. ` : '';
        els.truckerRouteShortcut.textContent = `${refLabel}${target.atajo || 'Ruta vial A* desde deposito.'}`;
      }

      if (frameAfter) {
        frameActiveRoute();
      } else {
        renderMap();
      }
      syncPulseLoop();
    } catch (err) {
      if (seq !== state.trucker.routeSeq) return;
      showToast('No se pudo calcular la ruta de camion', String(err.message || err), 'err');
    }
  }

  function addTruckerTrip(customAmount = null) {
    if (isTransportistaSubmode()) {
      const lvlInfo = getLevelInfo(state.trucker.transportistaLevel);
      const base = Number(lvlInfo.pago_base || 2150);
      const vipBonus = state.trucker.transportistaVip ? Number(lvlInfo.bonus_vip || 0) : 0;
      const amount = customAmount && customAmount > 0 ? Number(customAmount) : base + vipBonus;
      state.trucker.transportistaSessionTrips += 1;
      state.trucker.transportistaSessionEarned += amount;
    } else {
      const lvlInfo = getLevelInfo(state.trucker.level);
      const amount = customAmount && customAmount > 0 ? Number(customAmount) : Number(lvlInfo.pago_base || 1500);
      state.trucker.sessionTrips += 1;
      state.trucker.sessionEarned += amount;
    }
    renderTruckerSession();
  }

  /* Camera controls */
  let viewportSyncRaf = 0;
  let viewportSyncTimer80 = 0;
  let viewportSyncTimer200 = 0;

  function resizeCanvas() {
    if (!els.mapCanvas || !els.mapStage) return;
    let width = els.mapStage.clientWidth;
    let height = els.mapStage.clientHeight;
    if (!width || !height) {
      const rect = els.mapStage.getBoundingClientRect();
      width = rect.width;
      height = rect.height;
    }
    if (width <= 0 || height <= 0) return;

    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    const targetW = Math.round(width * dpr);
    const targetH = Math.round(height * dpr);

    if (els.mapCanvas.width !== targetW || els.mapCanvas.height !== targetH) {
      els.mapCanvas.width = targetW;
      els.mapCanvas.height = targetH;
    }
  }

  function scheduleViewportSync() {
    if (state.view !== 'workspace') return;
    if (!viewportSyncRaf) {
      viewportSyncRaf = window.requestAnimationFrame(() => {
        viewportSyncRaf = 0;
        resizeCanvas();
        renderMap();
      });
    }
    window.clearTimeout(viewportSyncTimer80);
    window.clearTimeout(viewportSyncTimer200);
    viewportSyncTimer80 = window.setTimeout(() => {
      resizeCanvas();
      renderMap();
    }, 80);
    viewportSyncTimer200 = window.setTimeout(() => {
      resizeCanvas();
      renderMap();
    }, 200);
  }

  function panToWorld(wx, wy, targetZoom = null) {
    const { bx, by } = worldToBase(wx, wy);
    state.camera.cx = clamp(bx, 0, MAP_SIZE);
    state.camera.cy = clamp(by, 0, MAP_SIZE);
    if (typeof targetZoom === 'number') {
      state.camera.zoom = clamp(targetZoom, 0.22, 6.0);
    }
    updateTelemetryStrip();
    renderMap();
  }

  function applyCameraPreset(preset) {
    const rect = els.mapCanvas.getBoundingClientRect();
    const vw = Math.max(rect.width, 320);
    const vh = Math.max(rect.height, 320);
    const fitZoom = Math.min(vw / MAP_SIZE, vh / MAP_SIZE) * 0.96;

    if (preset === 'SA') {
      state.camera.cx = MAP_SIZE / 2;
      state.camera.cy = MAP_SIZE / 2;
      state.camera.zoom = clamp(fitZoom, 0.22, 2.0);
      updateTelemetryStrip();
      renderMap();
      return;
    }
    if (preset === 'LS') {
      panToWorld(1550, -1650, clamp(fitZoom * 2.15, 0.75, 2.8));
      return;
    }
    if (preset === 'SF') {
      panToWorld(-1950, 220, clamp(fitZoom * 2.25, 0.75, 2.8));
      return;
    }
    if (preset === 'LV') {
      panToWorld(2020, 1520, clamp(fitZoom * 2.15, 0.75, 2.8));
      return;
    }
    if (preset === 'ROUTE') {
      frameActiveRoute();
    }
  }

  function getActiveRouteAndEndpoints() {
    if (state.mode === 'taxi') {
      return {
        origin: state.taxi.origin,
        dest: state.taxi.selected,
        route: state.taxi.route,
        accent: getComputedStyle(document.documentElement).getPropertyValue('--accent-taxi').trim() || '#e5a922',
        originTag: 'YO'
      };
    }
    return {
      origin: getTruckerOrigin(),
      dest: state.trucker.selectedTarget,
      route: state.trucker.route,
      accent: getComputedStyle(document.documentElement).getPropertyValue('--accent-trucker').trim() || '#d96b27',
      originTag: 'DEP'
    };
  }

  function frameActiveRoute() {
    const { origin, dest, route } = getActiveRouteAndEndpoints();
    const pts = [];

    if (route && Array.isArray(route.points) && route.points.length > 0) {
      route.points.forEach((p) => {
        if (Array.isArray(p) && p.length >= 2) {
          pts.push(worldToBase(Number(p[0]), Number(p[1])));
        }
      });
    }
    if (origin) pts.push(worldToBase(Number(origin.x), Number(origin.y)));
    if (dest) pts.push(worldToBase(Number(dest.x), Number(dest.y)));

    if (pts.length === 0) {
      applyCameraPreset('SA');
      return;
    }

    let minX = Infinity;
    let maxX = -Infinity;
    let minY = Infinity;
    let maxY = -Infinity;
    pts.forEach((p) => {
      if (p.bx < minX) minX = p.bx;
      if (p.bx > maxX) maxX = p.bx;
      if (p.by < minY) minY = p.by;
      if (p.by > maxY) maxY = p.by;
    });

    const rect = els.mapCanvas.getBoundingClientRect();
    const vw = Math.max(rect.width, 320);
    const vh = Math.max(rect.height, 320);
    const spanX = Math.max(maxX - minX, 90);
    const spanY = Math.max(maxY - minY, 90);

    const zoomX = (vw * 0.76) / spanX;
    const zoomY = (vh * 0.74) / spanY;
    state.camera.cx = (minX + maxX) / 2;
    state.camera.cy = (minY + maxY) / 2;
    state.camera.zoom = clamp(Math.min(zoomX, zoomY), 0.32, 3.2);
    updateTelemetryStrip();
    renderMap();
  }

  function updateTelemetryStrip() {
    const w = state.pointer.cursorWorld;
    els.telemetryCoords.textContent = fmtCoordPair(w.x, w.y);
    els.telemetryRegion.textContent = inferRegion(w.x, w.y);
    els.telemetryZoom.textContent = `${state.camera.zoom.toFixed(2)}x`;
  }

  /* Canvas rendering */
  function getVisiblePins() {
    if (!state.showPins) return [];

    if (state.mode === 'taxi') {
      return state.taxiLocations.map((loc) => ({
        kind: 'taxi',
        id: loc.id,
        nombre: loc.nombre,
        x: Number(loc.x),
        y: Number(loc.y),
        color: CAT_COLORS[loc.categoria] || CAT_COLORS.barrio,
        icono: loc.icono || null,
        featured: Boolean(loc.destacado || loc.user_added || loc.icono),
        raw: loc
      }));
    }

    const pins = [];
    if (isTransportistaSubmode()) {
      const transp = state.camionero?.transportista;
      (transp?.bases || []).forEach((base) => {
        pins.push({
          kind: 'depot',
          id: base.id,
          nombre: base.nombre,
          x: Number(base.x),
          y: Number(base.y),
          color: '#ece9e2',
          featured: true,
          raw: base
        });
      });

      (transp?.rutas || []).forEach((r) => {
        if (state.trucker.transportistaFilter !== 'Todos' && r.categoria !== state.trucker.transportistaFilter) {
          return;
        }
        const tier = (r.categoria || '').toLowerCase();
        const pinColor = tier === 'corto' ? '#5db075' : tier === 'largo' ? '#d85b5b' : '#e09132';
        pins.push({
          kind: 'trucker-route',
          id: r.id,
          nombre: r.nombre,
          x: Number(r.destino_x),
          y: Number(r.destino_y),
          color: pinColor,
          verified: r.verified !== false,
          featured: true,
          raw: r
        });
      });
      return pins;
    }

    (state.camionero?.depositos || []).forEach((dep) => {
      pins.push({
        kind: 'depot',
        id: dep.id,
        nombre: dep.nombre,
        x: Number(dep.x),
        y: Number(dep.y),
        color: '#ece9e2',
        featured: true,
        raw: dep
      });
    });

    (state.camionero?.rutas || []).forEach((r) => {
      if (state.trucker.cargoFilter !== 'Todos' && r.cargo !== state.trucker.cargoFilter) {
        return;
      }
      pins.push({
        kind: 'trucker-route',
        id: r.id,
        nombre: r.nombre,
        x: Number(r.x),
        y: Number(r.y),
        color: r.verified === false ? '#e09132' : '#d96b27',
        verified: r.verified !== false,
        featured: true,
        raw: r
      });
    });

    return pins;
  }

  function findPinAtScreen(sx, sy) {
    const pins = getVisiblePins();
    let best = null;
    let bestDist = 16;

    for (let i = 0; i < pins.length; i += 1) {
      const pin = pins[i];
      const pos = worldToScreen(pin.x, pin.y);
      const dist = Math.hypot(pos.sx - sx, pos.sy - sy);
      if (dist <= bestDist) {
        bestDist = dist;
        best = pin;
      }
    }
    return best;
  }

  function drawMapIcon(ctx, iconKey, sx, sy, scale, isHover) {
    ctx.save();
    ctx.translate(sx, sy);
    ctx.scale(scale, scale);
    ctx.lineJoin = 'round';
    ctx.lineCap = 'round';

    if (isHover) {
      ctx.beginPath();
      ctx.arc(0, 0, 12.5, 0, Math.PI * 2);
      ctx.fillStyle = 'rgba(236, 233, 226, 0.16)';
      ctx.fill();
      ctx.strokeStyle = '#ece9e2';
      ctx.lineWidth = 1.4;
      ctx.stroke();
    }

    switch (iconKey) {
      case 'hospital': {
        roundRectPath(ctx, -9, -9, 18, 18, 3);
        ctx.fillStyle = '#ece9e2';
        ctx.fill();
        ctx.strokeStyle = '#101316';
        ctx.lineWidth = 2;
        ctx.stroke();
        ctx.fillStyle = '#dc2626';
        ctx.fillRect(-6, -2.2, 12, 4.4);
        ctx.fillRect(-2.2, -6, 4.4, 12);
        break;
      }
      case 'trabajo': {
        ctx.fillStyle = '#f59e0b';
        ctx.strokeStyle = '#101316';
        ctx.lineWidth = 2;
        ctx.beginPath();
        ctx.arc(0, -5.5, 3, 0, Math.PI * 2);
        ctx.fill();
        ctx.stroke();
        ctx.beginPath();
        ctx.moveTo(-5.5, 7);
        ctx.lineTo(-4.5, -1);
        ctx.lineTo(4.5, -1);
        ctx.lineTo(5.5, 7);
        ctx.closePath();
        ctx.fill();
        ctx.stroke();
        break;
      }
      case 'camionero': {
        ctx.fillStyle = '#cbd5e1';
        ctx.strokeStyle = '#101316';
        ctx.lineWidth = 2;
        roundRectPath(ctx, -9, -6, 12, 10, 1.5);
        ctx.fill();
        ctx.stroke();
        roundRectPath(ctx, 3, -3, 6, 7, 1.5);
        ctx.fillStyle = '#e2e8f0';
        ctx.fill();
        ctx.stroke();
        ctx.fillStyle = '#38bdf8';
        ctx.fillRect(4.2, -1.6, 3.2, 2.5);
        ctx.fillStyle = '#101316';
        ctx.beginPath();
        ctx.arc(-4.5, 5.5, 2.4, 0, Math.PI * 2);
        ctx.arc(5.5, 5.5, 2.4, 0, Math.PI * 2);
        ctx.fill();
        break;
      }
      case 'mecanico': {
        ctx.rotate(-Math.PI / 4);
        ctx.fillStyle = '#ef4444';
        ctx.strokeStyle = '#101316';
        ctx.lineWidth = 2;
        roundRectPath(ctx, -2.5, -9, 5, 18, 2);
        ctx.fill();
        ctx.stroke();
        ctx.beginPath();
        ctx.arc(0, -7, 4.2, 0.5, Math.PI * 2 - 0.5);
        ctx.fill();
        ctx.stroke();
        break;
      }
      case 'concesionaria': {
        ctx.fillStyle = '#3b82f6';
        ctx.strokeStyle = '#101316';
        ctx.lineWidth = 2;
        ctx.beginPath();
        ctx.moveTo(-9, 3);
        ctx.lineTo(-8, -2);
        ctx.lineTo(-4.5, -6);
        ctx.lineTo(4.5, -6);
        ctx.lineTo(8, -2);
        ctx.lineTo(9, 3);
        ctx.closePath();
        ctx.fill();
        ctx.stroke();
        ctx.fillStyle = '#bae6fd';
        ctx.fillRect(-5, -4.4, 10, 3);
        ctx.fillStyle = '#101316';
        ctx.beginPath();
        ctx.arc(-5, 4.2, 2.3, 0, Math.PI * 2);
        ctx.arc(5, 4.2, 2.3, 0, Math.PI * 2);
        ctx.fill();
        break;
      }
      case 'pizza': {
        ctx.beginPath();
        ctx.moveTo(-8, -7);
        ctx.lineTo(8, -7);
        ctx.lineTo(0, 9);
        ctx.closePath();
        ctx.fillStyle = '#f4b942';
        ctx.fill();
        ctx.strokeStyle = '#101316';
        ctx.lineWidth = 2;
        ctx.stroke();
        ctx.beginPath();
        ctx.moveTo(-7.2, -6.5);
        ctx.lineTo(7.2, -6.5);
        ctx.strokeStyle = '#b45309';
        ctx.lineWidth = 2.6;
        ctx.stroke();
        ctx.fillStyle = '#dc2626';
        ctx.beginPath();
        ctx.arc(-2.2, -2.5, 1.3, 0, Math.PI * 2);
        ctx.arc(2.4, -2.0, 1.3, 0, Math.PI * 2);
        ctx.arc(0, 2.2, 1.3, 0, Math.PI * 2);
        ctx.fill();
        break;
      }
      case 'policia': {
        ctx.fillStyle = '#2563eb';
        ctx.strokeStyle = '#101316';
        ctx.lineWidth = 2;
        ctx.beginPath();
        ctx.arc(0, -1, 6.2, Math.PI, 0);
        ctx.lineTo(6.2, 5);
        ctx.lineTo(-6.2, 5);
        ctx.closePath();
        ctx.fill();
        ctx.stroke();
        ctx.fillStyle = '#1e293b';
        ctx.fillRect(-7.5, 4.5, 15, 3.2);
        ctx.strokeRect(-7.5, 4.5, 15, 3.2);
        ctx.beginPath();
        ctx.arc(-1.8, -2, 1.7, 0, Math.PI * 2);
        ctx.fillStyle = '#93c5fd';
        ctx.fill();
        break;
      }
      case 'banco': {
        ctx.beginPath();
        ctx.arc(0, 0, 8.8, 0, Math.PI * 2);
        ctx.fillStyle = '#14261c';
        ctx.fill();
        ctx.strokeStyle = '#22c55e';
        ctx.lineWidth = 1.8;
        ctx.stroke();
        ctx.fillStyle = '#4ade80';
        ctx.font = '800 12px "Segoe UI", system-ui, sans-serif';
        ctx.textAlign = 'center';
        ctx.textBaseline = 'middle';
        ctx.fillText('$', 0, 0.8);
        break;
      }
      case 'ropa': {
        ctx.fillStyle = '#f8fafc';
        ctx.strokeStyle = '#101316';
        ctx.lineWidth = 2;
        ctx.beginPath();
        ctx.moveTo(-4, -8);
        ctx.lineTo(4, -8);
        ctx.lineTo(9, -4);
        ctx.lineTo(7, 0);
        ctx.lineTo(4.8, -1.2);
        ctx.lineTo(4.8, 8);
        ctx.lineTo(-4.8, 8);
        ctx.lineTo(-4.8, -1.2);
        ctx.lineTo(-7, 0);
        ctx.lineTo(-9, -4);
        ctx.closePath();
        ctx.fill();
        ctx.stroke();
        break;
      }
      case 'taller': {
        ctx.fillStyle = '#22c55e';
        ctx.strokeStyle = '#101316';
        ctx.lineWidth = 2;
        roundRectPath(ctx, -4.5, -3.5, 9, 12, 2);
        ctx.fill();
        ctx.stroke();
        ctx.fillStyle = '#e2e8f0';
        roundRectPath(ctx, -2.5, -7.5, 5, 4, 1);
        ctx.fill();
        ctx.stroke();
        ctx.strokeStyle = '#86efac';
        ctx.lineWidth = 1.4;
        ctx.beginPath();
        ctx.moveTo(3.5, -6);
        ctx.lineTo(9, -8.5);
        ctx.moveTo(3.5, -5.5);
        ctx.lineTo(9, -5.5);
        ctx.moveTo(3.5, -5);
        ctx.lineTo(9, -2.5);
        ctx.stroke();
        break;
      }
      case 'gym': {
        ctx.fillStyle = '#cbd5e1';
        ctx.strokeStyle = '#101316';
        ctx.lineWidth = 1.8;
        ctx.fillRect(-5, -1.5, 10, 3);
        ctx.strokeRect(-5, -1.5, 10, 3);
        ctx.fillStyle = '#94a3b8';
        roundRectPath(ctx, -9, -6, 3.8, 12, 1);
        ctx.fill();
        ctx.stroke();
        roundRectPath(ctx, 5.2, -6, 3.8, 12, 1);
        ctx.fill();
        ctx.stroke();
        break;
      }
      case 'corazon': {
        ctx.fillStyle = '#e11d48';
        ctx.strokeStyle = '#101316';
        ctx.lineWidth = 2;
        ctx.beginPath();
        ctx.moveTo(0, 7.5);
        ctx.bezierCurveTo(-10, 1, -10, -7.5, -4.5, -7.5);
        ctx.bezierCurveTo(-1.5, -7.5, 0, -4.5, 0, -3.2);
        ctx.bezierCurveTo(0, -4.5, 1.5, -7.5, 4.5, -7.5);
        ctx.bezierCurveTo(10, -7.5, 10, 1, 0, 7.5);
        ctx.closePath();
        ctx.fill();
        ctx.stroke();
        break;
      }
      case 'calavera': {
        ctx.fillStyle = '#38bdf8';
        ctx.strokeStyle = '#101316';
        ctx.lineWidth = 2;
        ctx.beginPath();
        ctx.arc(0, -1.5, 7, Math.PI * 0.85, Math.PI * 0.15);
        ctx.lineTo(4.2, 7.2);
        ctx.lineTo(-4.2, 7.2);
        ctx.closePath();
        ctx.fill();
        ctx.stroke();
        ctx.fillStyle = '#0f172a';
        ctx.beginPath();
        ctx.arc(-2.6, -1.2, 1.8, 0, Math.PI * 2);
        ctx.arc(2.6, -1.2, 1.8, 0, Math.PI * 2);
        ctx.fill();
        ctx.fillRect(-1, 2.5, 2, 2);
        break;
      }
      case 'semaforo': {
        roundRectPath(ctx, -4.2, -9.5, 8.4, 19, 2.5);
        ctx.fillStyle = '#181c22';
        ctx.fill();
        ctx.strokeStyle = '#090b0d';
        ctx.lineWidth = 1.6;
        ctx.stroke();
        for (let i = -1; i <= 1; i += 1) {
          ctx.beginPath();
          ctx.arc(0, i * 5.2, 2.1, 0, Math.PI * 2);
          ctx.fillStyle = '#facc15';
          ctx.fill();
        }
        break;
      }
      default: {
        ctx.beginPath();
        ctx.arc(0, 0, 5, 0, Math.PI * 2);
        ctx.fillStyle = '#e5a922';
        ctx.fill();
        ctx.strokeStyle = '#101316';
        ctx.lineWidth = 1.5;
        ctx.stroke();
      }
    }
    ctx.restore();
  }

  function drawFloatingLabel(ctx, sx, sy, text, subtext, accentColor) {
    ctx.save();
    ctx.font = '600 12px "Segoe UI", system-ui, sans-serif';
    const w1 = ctx.measureText(text).width;
    ctx.font = '500 11px "Cascadia Mono", Consolas, monospace';
    const w2 = subtext ? ctx.measureText(subtext).width : 0;

    const padX = 9;
    const boxW = Math.max(w1, w2) + padX * 2;
    const boxH = subtext ? 36 : 24;
    const bx = Math.round(sx - boxW / 2);
    const by = Math.round(sy - boxH - 16);

    ctx.fillStyle = 'rgba(16, 19, 22, 0.94)';
    ctx.strokeStyle = accentColor;
    ctx.lineWidth = 1.25;
    roundRectPath(ctx, bx, by, boxW, boxH, 5);
    ctx.fill();
    ctx.stroke();

    ctx.fillStyle = '#ece9e2';
    ctx.font = '600 12px "Segoe UI", system-ui, sans-serif';
    ctx.textAlign = 'center';
    ctx.textBaseline = 'top';
    ctx.fillText(text, sx, by + 5);

    if (subtext) {
      ctx.fillStyle = accentColor;
      ctx.font = '600 10.5px "Cascadia Mono", Consolas, monospace';
      ctx.fillText(subtext, sx, by + 20);
    }

    ctx.restore();
  }

  function roundRectPath(ctx, x, y, w, h, r) {
    ctx.beginPath();
    ctx.moveTo(x + r, y);
    ctx.lineTo(x + w - r, y);
    ctx.quadraticCurveTo(x + w, y, x + w, y + r);
    ctx.lineTo(x + w, y + h - r);
    ctx.quadraticCurveTo(x + w, y + h, x + w - r, y + h);
    ctx.lineTo(x + r, y + h);
    ctx.quadraticCurveTo(x, y + h, x, y + h - r);
    ctx.lineTo(x, y + r);
    ctx.quadraticCurveTo(x, y, x + r, y);
    ctx.closePath();
  }

  function drawRouteChevrons(ctx, screenPoints, coreColor) {
    if (screenPoints.length < 2) return;
    const spacing = 74;
    let carry = spacing * 0.55;

    ctx.save();
    for (let i = 1; i < screenPoints.length; i += 1) {
      const p0 = screenPoints[i - 1];
      const p1 = screenPoints[i];
      const dx = p1.sx - p0.sx;
      const dy = p1.sy - p0.sy;
      const segLen = Math.hypot(dx, dy);
      if (segLen < 1) continue;

      const angle = Math.atan2(dy, dx);
      let d = carry;
      while (d < segLen) {
        const t = d / segLen;
        const cx = p0.sx + dx * t;
        const cy = p0.sy + dy * t;

        ctx.save();
        ctx.translate(cx, cy);
        ctx.rotate(angle);
        ctx.beginPath();
        ctx.moveTo(5.5, 0);
        ctx.lineTo(-4, -4.5);
        ctx.lineTo(-1.5, 0);
        ctx.lineTo(-4, 4.5);
        ctx.closePath();
        ctx.fillStyle = '#ece9e2';
        ctx.strokeStyle = '#0b0d10';
        ctx.lineWidth = 1.6;
        ctx.stroke();
        ctx.fill();
        ctx.restore();

        d += spacing;
      }
      carry = d - segLen;
    }
    ctx.restore();
  }

  function renderMap(now = performance.now()) {
    if (!els.mapCanvas || state.view !== 'workspace') return;
    const rect = els.mapCanvas.getBoundingClientRect();
    if (rect.width <= 0 || rect.height <= 0) return;

    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    const ctx = els.mapCanvas.getContext('2d');
    if (!ctx) return;

    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.fillStyle = '#101316';
    ctx.fillRect(0, 0, rect.width, rect.height);

    // Draw map image
    const topLeft = baseToScreen(0, 0);
    const drawSize = MAP_SIZE * state.camera.zoom;

    if (state.mapReady && els.mapImg.naturalWidth > 0) {
      ctx.imageSmoothingEnabled = true;
      ctx.imageSmoothingQuality = 'high';
      ctx.drawImage(els.mapImg, topLeft.sx, topLeft.sy, drawSize, drawSize);
    }

    ctx.strokeStyle = '#2b313a';
    ctx.lineWidth = 1;
    ctx.strokeRect(topLeft.sx + 0.5, topLeft.sy + 0.5, drawSize, drawSize);

    // Draw pins
    const pins = getVisiblePins();
    const hovered = state.pointer.hoveredPin;

    for (let i = 0; i < pins.length; i += 1) {
      const pin = pins[i];
      const pos = worldToScreen(pin.x, pin.y);
      if (pos.sx < -24 || pos.sy < -24 || pos.sx > rect.width + 24 || pos.sy > rect.height + 24) {
        continue;
      }

      const isHover = hovered && hovered.id === pin.id && hovered.kind === pin.kind;

      if (pin.kind === 'depot') {
        const s = isHover ? 7 : 5.5;
        ctx.fillStyle = '#121417';
        ctx.strokeStyle = '#ece9e2';
        ctx.lineWidth = 2;
        ctx.fillRect(pos.sx - s, pos.sy - s, s * 2, s * 2);
        ctx.strokeRect(pos.sx - s, pos.sy - s, s * 2, s * 2);
      } else if (pin.kind === 'trucker-route') {
        const r = isHover ? 6.5 : 5;
        ctx.beginPath();
        ctx.arc(pos.sx, pos.sy, r, 0, Math.PI * 2);
        ctx.fillStyle = pin.verified ? pin.color : '#121417';
        ctx.fill();
        ctx.lineWidth = 2;
        ctx.strokeStyle = pin.verified ? '#121417' : '#e09132';
        if (!pin.verified) ctx.setLineDash([3, 2]);
        ctx.stroke();
        ctx.setLineDash([]);
      } else if (pin.kind === 'taxi' && pin.icono) {
        const iconScale = isHover
          ? 1.24
          : clamp(0.76 + state.camera.zoom * 0.16, 0.78, 1.18);
        drawMapIcon(ctx, pin.icono, pos.sx, pos.sy, iconScale, isHover);
      } else {
        const r = isHover ? 6 : pin.featured ? 4.4 : 3;
        ctx.beginPath();
        ctx.arc(pos.sx, pos.sy, r, 0, Math.PI * 2);
        ctx.fillStyle = pin.color;
        ctx.fill();
        ctx.lineWidth = 1.5;
        ctx.strokeStyle = '#101316';
        ctx.stroke();
      }

      if (
        isHover ||
        (pin.kind === 'trucker-route' && state.camera.zoom >= 0.85) ||
        (pin.kind === 'taxi' && pin.featured && state.camera.zoom >= 1.45)
      ) {
        ctx.font = '600 11px "Segoe UI", system-ui, sans-serif';
        ctx.textAlign = 'left';
        ctx.textBaseline = 'middle';
        const label = pin.nombre;
        const lx = pos.sx + (pin.icono ? 13 : 9);
        const ly = pos.sy;
        ctx.lineWidth = 3;
        ctx.strokeStyle = 'rgba(16, 19, 22, 0.92)';
        ctx.strokeText(label, lx, ly);
        ctx.fillStyle = '#ece9e2';
        ctx.fillText(label, lx, ly);
      }
    }

    // Camionero Flint Tunnel shortcut callout
    if (state.mode === 'camionero' && state.camionero?.atajo_troncal) {
      const tun = state.camionero.atajo_troncal;
      const tPos = worldToScreen(Number(tun.x), Number(tun.y));
      ctx.save();
      ctx.translate(tPos.sx, tPos.sy);
      ctx.rotate(Math.PI / 4);
      ctx.fillStyle = '#5db075';
      ctx.strokeStyle = '#101316';
      ctx.lineWidth = 2;
      ctx.fillRect(-5.5, -5.5, 11, 11);
      ctx.strokeRect(-5.5, -5.5, 11, 11);
      ctx.restore();

      const tag = `Tunel de Flint · -${tun.ahorro_ida_m} m`;
      ctx.save();
      ctx.font = '600 11px "Cascadia Mono", Consolas, monospace';
      const tw = ctx.measureText(tag).width + 12;
      const tx = Math.round(tPos.sx + 10);
      const ty = Math.round(tPos.sy - 11);
      ctx.fillStyle = 'rgba(16, 19, 22, 0.92)';
      ctx.strokeStyle = '#5db075';
      ctx.lineWidth = 1.2;
      roundRectPath(ctx, tx, ty, tw, 22, 4);
      ctx.fill();
      ctx.stroke();
      ctx.fillStyle = '#a8e3b8';
      ctx.textAlign = 'left';
      ctx.textBaseline = 'middle';
      ctx.fillText(tag, tx + 6, ty + 11);
      ctx.restore();
    }

    // Active route polyline
    const { origin, dest, route, accent, originTag } = getActiveRouteAndEndpoints();
    if (route && Array.isArray(route.points) && route.points.length > 1) {
      const screenPts = route.points.map((pt) => worldToScreen(Number(pt[0]), Number(pt[1])));

      ctx.save();
      ctx.lineCap = 'round';
      ctx.lineJoin = 'round';

      // Dark asphalt casing (9px)
      ctx.beginPath();
      ctx.moveTo(screenPts[0].sx, screenPts[0].sy);
      for (let i = 1; i < screenPts.length; i += 1) {
        ctx.lineTo(screenPts[i].sx, screenPts[i].sy);
      }
      ctx.strokeStyle = '#0b0d10';
      ctx.lineWidth = 9;
      ctx.stroke();

      // High-contrast core (4.5px)
      ctx.strokeStyle = accent;
      ctx.lineWidth = 4.5;
      ctx.stroke();
      ctx.restore();

      drawRouteChevrons(ctx, screenPts, accent);
    }

    // Origin badge
    if (origin) {
      const oPos = worldToScreen(Number(origin.x), Number(origin.y));
      ctx.save();
      ctx.beginPath();
      ctx.arc(oPos.sx, oPos.sy, 12, 0, Math.PI * 2);
      ctx.fillStyle = '#121417';
      ctx.fill();
      ctx.lineWidth = 2.2;
      ctx.strokeStyle = '#ece9e2';
      ctx.stroke();

      ctx.fillStyle = '#ece9e2';
      ctx.font = '700 9px "Cascadia Mono", Consolas, monospace';
      ctx.textAlign = 'center';
      ctx.textBaseline = 'middle';
      ctx.fillText(originTag, oPos.sx, oPos.sy + 0.5);
      ctx.restore();
    }

    // Destination reticle + floating label
    if (dest) {
      const dPos = worldToScreen(Number(dest.x), Number(dest.y));
      const pulsePhase = REDUCED_MOTION_MQ.matches ? 0.35 : (now % 1600) / 1600;
      const pulseR = 10 + pulsePhase * 14;
      const pulseAlpha = Math.max(0, 0.72 * (1 - pulsePhase));

      ctx.save();
      ctx.beginPath();
      ctx.arc(dPos.sx, dPos.sy, pulseR, 0, Math.PI * 2);
      ctx.strokeStyle = accent;
      ctx.globalAlpha = pulseAlpha;
      ctx.lineWidth = 2;
      ctx.stroke();
      ctx.globalAlpha = 1;

      // Crosshair reticle
      ctx.beginPath();
      ctx.arc(dPos.sx, dPos.sy, 8, 0, Math.PI * 2);
      ctx.fillStyle = accent;
      ctx.fill();
      ctx.lineWidth = 2;
      ctx.strokeStyle = '#0b0d10';
      ctx.stroke();

      ctx.beginPath();
      ctx.arc(dPos.sx, dPos.sy, 2.5, 0, Math.PI * 2);
      ctx.fillStyle = '#0b0d10';
      ctx.fill();
      ctx.restore();

      const sub = route ? fmtKm(route.distancia_m) : fmtCoordPair(dest.x, dest.y);
      drawFloatingLabel(ctx, dPos.sx, dPos.sy, dest.nombre, sub, accent);
    }
  }

  function syncPulseLoop() {
    const { dest } = getActiveRouteAndEndpoints();
    const shouldAnimate =
      state.view === 'workspace' &&
      Boolean(dest) &&
      !REDUCED_MOTION_MQ.matches;

    if (shouldAnimate && !state.timers.rafPulse) {
      const tick = (t) => {
        renderMap(t);
        state.timers.rafPulse = window.requestAnimationFrame(tick);
      };
      state.timers.rafPulse = window.requestAnimationFrame(tick);
    } else if (!shouldAnimate && state.timers.rafPulse) {
      window.cancelAnimationFrame(state.timers.rafPulse);
      state.timers.rafPulse = null;
    }
  }

  /* Map context menu */
  function showContextMenu(clientX, clientY, wx, wy) {
    const stageRect = els.mapStage.getBoundingClientRect();
    state.pointer.contextWorld = { x: Number(wx.toFixed(1)), y: Number(wy.toFixed(1)) };
    els.ctxCoordsLabel.textContent = fmtCoordPair(wx, wy);

    els.mapContextMenu.hidden = false;
    const menuRect = els.mapContextMenu.getBoundingClientRect();
    const left = clamp(clientX - stageRect.left, 8, stageRect.width - menuRect.width - 8);
    const top = clamp(clientY - stageRect.top, 8, stageRect.height - menuRect.height - 46);

    els.mapContextMenu.style.left = `${Math.round(left)}px`;
    els.mapContextMenu.style.top = `${Math.round(top)}px`;
  }

  function hideContextMenu() {
    els.mapContextMenu.hidden = true;
    state.pointer.contextWorld = null;
  }

  function handleContextAction(action) {
    const pt = state.pointer.contextWorld;
    hideContextMenu();
    if (!pt) return;

    if (action === 'set-origin') {
      if (state.mode === 'taxi') {
        state.taxi.origin = {
          nombre: `Punto marcado (${inferRegion(pt.x, pt.y)})`,
          x: pt.x,
          y: pt.y
        };
        state.taxi.originCustomized = true;
        renderTaxiOrigin();
        computeTaxiRoute(false);
      } else {
        state.trucker.customOrigin = {
          nombre: `Salida mapa (${inferRegion(pt.x, pt.y)})`,
          x: pt.x,
          y: pt.y
        };
        renderCamioneroPanel();
        computeTruckerRoute(false);
      }
      renderMap();
      showToast('Origen actualizado', fmtCoordPair(pt.x, pt.y), 'ok');
      return;
    }

    if (action === 'route-here') {
      const region = inferRegion(pt.x, pt.y);
      if (state.mode === 'taxi') {
        selectTaxiDestination(
          {
            id: 'custom-map-target',
            nombre: `Destino en ${region}`,
            categoria: 'custom',
            region,
            x: pt.x,
            y: pt.y,
            nota: 'Marcado con clic derecho en el mapa.'
          },
          true
        );
      } else {
        state.trucker.selectedRouteId = null;
        state.trucker.selectedTarget = {
          nombre: `Punto en ${region}`,
          x: pt.x,
          y: pt.y,
          atajo: 'Destino libre trazado desde el mapa.',
          refKm: null,
          verified: true
        };
        renderTruckerRoutes();
        computeTruckerRoute(true);
      }
      return;
    }

    if (action === 'save-point') {
      openAddPlaceDialog(pt.x, pt.y);
    }
  }

  /* Native <dialog> add / edit / delete place + native validation */
  function openAddPlaceDialog(wx = null, wy = null) {
    state.taxi.editingPlaceId = null;
    els.formAddPlace.reset();
    clearFormValidationState();

    els.dialogAddTitle.textContent = 'Guardar punto en el mapa';
    els.btnSubmitAddPlace.textContent = 'Guardar en data';

    const defaultX = wx !== null ? wx : state.taxi.selected?.x ?? state.taxi.origin.x;
    const defaultY = wy !== null ? wy : state.taxi.selected?.y ?? state.taxi.origin.y;

    els.placeX.value = Number(defaultX).toFixed(1);
    els.placeY.value = Number(defaultY).toFixed(1);
    els.placeRegion.value = inferRegion(Number(defaultX), Number(defaultY));
    els.placeIcono.value = '';
    els.placeDestacado.checked = true;

    els.dialogAddPlace.removeAttribute('data-closing');
    els.dialogAddPlace.showModal();
    els.placeNombre.focus();
  }

  function openEditPlaceDialog(loc) {
    if (!loc || !loc.id) return;
    state.taxi.editingPlaceId = loc.id;
    els.formAddPlace.reset();
    clearFormValidationState();

    els.dialogAddTitle.textContent = 'Editar punto de Taxi';
    els.btnSubmitAddPlace.textContent = 'Guardar cambios';

    els.placeNombre.value = loc.nombre || '';
    const validCats = new Set(['rol', 'trabajo', 'salud', 'pueblo', 'barrio', 'ciudad']);
    els.placeCategoria.value = validCats.has(loc.categoria) ? loc.categoria : 'rol';
    els.placeRegion.value = loc.region || inferRegion(Number(loc.x), Number(loc.y));
    els.placeX.value = Number(loc.x).toFixed(1);
    els.placeY.value = Number(loc.y).toFixed(1);
    els.placeAliases.value = Array.isArray(loc.aliases) ? loc.aliases.join(', ') : '';
    els.placeNota.value = loc.nota || '';
    els.placeIcono.value = loc.icono || '';
    els.placeDestacado.checked = Boolean(loc.destacado);

    els.dialogAddPlace.removeAttribute('data-closing');
    els.dialogAddPlace.showModal();
    els.placeNombre.focus();
    els.placeNombre.select();
  }

  function closeDialogAnimated(dialogEl) {
    if (!dialogEl || !dialogEl.open) return;

    if (!SUPPORTS_OVERLAY && !REDUCED_MOTION_MQ.matches) {
      dialogEl.setAttribute('data-closing', 'true');
      window.setTimeout(() => {
        dialogEl.removeAttribute('data-closing');
        if (dialogEl.open) dialogEl.close();
      }, 150);
    } else {
      dialogEl.close();
    }
  }

  function closeAddPlaceDialog() {
    state.taxi.editingPlaceId = null;
    closeDialogAnimated(els.dialogAddPlace);
  }

  function openDeletePlaceDialog(loc) {
    if (!loc || !loc.id) return;
    state.taxi.deletingPlace = loc;
    els.deletePlaceName.textContent = loc.nombre;
    els.dialogConfirmDelete.removeAttribute('data-closing');
    els.dialogConfirmDelete.showModal();
    els.btnConfirmDeletePlace.focus();
  }

  function closeDeletePlaceDialog() {
    state.taxi.deletingPlace = null;
    closeDialogAnimated(els.dialogConfirmDelete);
  }

  async function handleConfirmDeletePlace() {
    const target = state.taxi.deletingPlace;
    if (!target || !target.id) {
      closeDeletePlaceDialog();
      return;
    }

    try {
      await rpc('delete_taxi_location', { id: target.id });
      closeDeletePlaceDialog();

      if (state.taxi.selected && state.taxi.selected.id === target.id) {
        state.taxi.selected = null;
        state.taxi.route = null;
        renderTaxiSelectedCard();
        recalcTaxiFareFromRoute();
      }

      await refreshBootstrap(false);
      await runTaxiSearch();
      renderMap();
      showToast('Punto eliminado', target.nombre, 'ok');
    } catch (err) {
      showToast('No se pudo borrar el punto', String(err.message || err), 'err');
    }
  }

  function getFieldErrorMessage(field) {
    const v = field.validity;
    if (v.valid) return '';
    if (v.valueMissing) return 'Completa este campo.';
    if (v.tooShort) return `Minimo ${field.minLength} caracteres.`;
    if (v.rangeUnderflow || v.rangeOverflow) return `Valor entre ${field.min} y ${field.max}.`;
    if (v.typeMismatch || v.badInput) return 'Ingresa un valor valido.';
    return field.validationMessage || 'Valor invalido.';
  }

  function syncFieldValidity(field, showErrors = true) {
    if (!field || !field.willValidate) return true;
    const errId = field.getAttribute('aria-describedby');
    const errEl = errId ? document.getElementById(errId) : null;
    const isValid = field.checkValidity();

    if (isValid) {
      field.setAttribute('aria-invalid', 'false');
      if (errEl) errEl.textContent = '';
    } else if (showErrors) {
      field.setAttribute('aria-invalid', 'true');
      if (errEl) errEl.textContent = getFieldErrorMessage(field);
    }
    return isValid;
  }

  function clearFormValidationState() {
    const fields = els.formAddPlace.querySelectorAll('input, select');
    fields.forEach((f) => {
      f.removeAttribute('aria-invalid');
      const errId = f.getAttribute('aria-describedby');
      if (errId) {
        const errEl = document.getElementById(errId);
        if (errEl) errEl.textContent = '';
      }
    });
  }

  async function handleAddPlaceSubmit(event) {
    event.preventDefault();

    const fields = Array.from(els.formAddPlace.querySelectorAll('input, select'));
    let firstInvalid = null;
    fields.forEach((field) => {
      const ok = syncFieldValidity(field, true);
      if (!ok && !firstInvalid) firstInvalid = field;
    });

    if (firstInvalid) {
      firstInvalid.focus();
      return;
    }

    const aliases = els.placeAliases.value
      .split(',')
      .map((s) => s.trim())
      .filter(Boolean);

    const payload = {
      nombre: els.placeNombre.value.trim(),
      categoria: els.placeCategoria.value,
      region: els.placeRegion.value.trim(),
      x: Number(els.placeX.value),
      y: Number(els.placeY.value),
      aliases,
      nota: els.placeNota.value.trim(),
      icono: els.placeIcono.value || ''
    };

    const editingId = state.taxi.editingPlaceId;

    try {
      let saved;
      if (editingId) {
        saved = await rpc('update_taxi_location', {
          id: editingId,
          ...payload,
          destacado: Boolean(els.placeDestacado.checked)
        });
      } else {
        saved = await rpc('save_taxi_location', payload);
      }
      closeAddPlaceDialog();
      await refreshBootstrap(false);
      await runTaxiSearch();
      if (saved && saved.nombre) {
        await selectTaxiDestination(saved, true);
      }
      showToast(editingId ? 'Punto actualizado' : 'Punto guardado en ./data', payload.nombre, 'ok');
    } catch (err) {
      showToast(
        editingId ? 'No se pudo actualizar el punto' : 'No se pudo guardar el punto',
        String(err.message || err),
        'err'
      );
    }
  }

  /* Chatlog passive monitor */
  function handleChatEvent(ev) {
    if (!ev) return;
    if (typeof ev.id === 'number' && ev.id > state.lastChatEventId) {
      state.lastChatEventId = ev.id;
    }

    if (ev.kind === 'camionero_payout') {
      addTruckerTrip(ev.amount);
      showToast(
        ev.title || 'Entrega detectada en chatlog',
        ev.detail || `Total sesion: ${fmtCurrency(state.trucker.sessionEarned)}`,
        'trucker'
      );
      return;
    }

    if (ev.kind === 'taxi_call' || ev.kind === 'taxi_request') {
      const zone = ev.zone || ev.zona || '';
      const action = zone
        ? {
            label: 'Buscar',
            onClick: () => {
              if (state.mode !== 'taxi') switchMode('taxi');
              els.taxiSearch.value = zone;
              state.taxi.query = zone;
              runTaxiSearch();
              els.taxiSearch.focus();
            }
          }
        : null;
      showToast(ev.title || 'Pedido de taxi en chatlog', ev.detail || zone, 'taxi', action);
      return;
    }

    showToast(ev.title || 'Evento chatlog', ev.detail || '', 'ok');
  }

  function syncChatlogPoller() {
    if (IS_TAURI) return;

    if (state.chatlogActive && !state.timers.chatlogPoll) {
      state.timers.chatlogPoll = window.setInterval(async () => {
        if (!state.chatlogActive) return;
        try {
          const events = await rpc('poll_chatlog_events', { since_id: state.lastChatEventId });
          if (Array.isArray(events)) {
            events.forEach((ev) => handleChatEvent(ev));
          }
        } catch (_err) {
          // Silent retry on next tick
        }
      }, 1200);
    } else if (!state.chatlogActive && state.timers.chatlogPoll) {
      window.clearInterval(state.timers.chatlogPoll);
      state.timers.chatlogPoll = null;
    }
  }

  /* Event bindings */
  function bindEvents() {
    // Launcher buttons
    document.querySelectorAll('[data-launch-mode]').forEach((btn) => {
      btn.addEventListener('click', () => {
        openWorkspace(btn.dataset.launchMode);
      });
    });

    // Open data folder actions
    document.querySelectorAll('[data-action="open-data-folder"]').forEach((btn) => {
      btn.addEventListener('click', async () => {
        try {
          await rpc('open_data_folder', {});
          showToast('Carpeta data abierta', state.dataDir || './data', 'ok');
        } catch (err) {
          showToast('No se pudo abrir la carpeta', String(err.message || err), 'err');
        }
      });
    });

    // Topbar
    els.btnGoLauncher.addEventListener('click', returnToLauncher);
    els.btnModeTaxi.addEventListener('click', () => switchMode('taxi'));
    els.btnModeCamionero.addEventListener('click', () => switchMode('camionero'));

    document.querySelectorAll('[data-camera]').forEach((btn) => {
      btn.addEventListener('click', () => applyCameraPreset(btn.dataset.camera));
    });

    els.btnTogglePins.addEventListener('click', () => {
      state.showPins = !state.showPins;
      syncToolbarToggles();
      renderMap();
    });

    els.btnToggleOntop.addEventListener('click', async () => {
      const target = !state.alwaysOnTop;
      try {
        const res = await rpc('toggle_always_on_top', { enabled: target });
        state.alwaysOnTop = Boolean(res);
        syncToolbarToggles();
        showToast(state.alwaysOnTop ? 'Ventana fija encima' : 'Ventana normal', '', 'ok');
      } catch (err) {
        showToast('Error al fijar ventana', String(err.message || err), 'err');
      }
    });

    els.btnToggleChatlog.addEventListener('click', async () => {
      const target = !state.chatlogActive;
      try {
        const res = await rpc('set_chatlog_watch', { enabled: target });
        state.chatlogActive = Boolean(res?.enabled);
        syncToolbarToggles();
        syncChatlogPoller();
        const errMsg = res?.last_error || res?.error || '';
        if (errMsg) {
          showToast('Aviso chatlog', errMsg, 'err');
        } else if (state.chatlogActive && res && res.file_exists === false) {
          showToast('Chatlog activo sin archivo', res?.path || 'No se encontro chatlog.txt todavia', 'err');
        } else {
          showToast(
            state.chatlogActive ? 'Chatlog pasivo activado' : 'Chatlog desactivado',
            res?.path || '',
            'ok'
          );
        }
      } catch (err) {
        showToast('No se pudo cambiar chatlog', String(err.message || err), 'err');
      }
    });

    // Popover aria-expanded sync
    els.popoverCommands.addEventListener('toggle', (event) => {
      const isOpen = event.newState === 'open';
      els.btnCommands.setAttribute('aria-expanded', String(isOpen));
    });

    // Warnings dismiss
    els.btnDismissWarnings.addEventListener('click', () => {
      els.warningsBar.hidden = true;
    });

    // Delegated quick-copy buttons
    document.addEventListener('click', (event) => {
      const copyBtn = event.target.closest('[data-copy]');
      if (copyBtn) {
        copyCommand(copyBtn.dataset.copy, copyBtn);
      }
    });

    // Taxi controls
    els.btnTaxiArrived.addEventListener('click', handleTaxiArrived);
    els.btnTaxiPickOrigin.addEventListener('click', () => {
      setPickOriginMode(!state.taxi.pickOriginMode);
    });
    els.btnCancelPickOrigin.addEventListener('click', () => setPickOriginMode(false));

    els.taxiSearch.addEventListener('input', () => {
      state.taxi.query = els.taxiSearch.value;
      runTaxiSearch();
    });

    els.taxiSearch.addEventListener('keydown', (event) => {
      const hits = state.taxi.results;
      if (event.key === 'ArrowDown') {
        event.preventDefault();
        if (hits.length > 0) {
          state.taxi.highlightIdx = (state.taxi.highlightIdx + 1) % hits.length;
          renderTaxiResults();
          const active = els.taxiResults.children[state.taxi.highlightIdx];
          if (active) active.scrollIntoView({ block: 'nearest' });
        }
      } else if (event.key === 'ArrowUp') {
        event.preventDefault();
        if (hits.length > 0) {
          state.taxi.highlightIdx = (state.taxi.highlightIdx - 1 + hits.length) % hits.length;
          renderTaxiResults();
          const active = els.taxiResults.children[state.taxi.highlightIdx];
          if (active) active.scrollIntoView({ block: 'nearest' });
        }
      } else if (event.key === 'Enter') {
        event.preventDefault();
        if (hits.length > 0) {
          const idx = state.taxi.highlightIdx >= 0 ? state.taxi.highlightIdx : 0;
          const hit = hits[idx];
          selectTaxiDestination(hit.location || hit, true);
        }
      } else if (event.key === 'Escape') {
        event.preventDefault();
        els.taxiSearch.value = '';
        state.taxi.query = '';
        runTaxiSearch();
      }
    });

    els.taxiCategoryChips.addEventListener('click', (event) => {
      const chip = event.target.closest('[data-cat]');
      if (!chip) return;
      state.taxi.category = chip.dataset.cat;
      els.taxiCategoryChips.querySelectorAll('[data-cat]').forEach((c) => {
        c.setAttribute('aria-pressed', String(c === chip));
      });
      runTaxiSearch();
    });

    els.taxiHotspotChips.addEventListener('click', async (event) => {
      const chip = event.target.closest('[data-hotspot]');
      if (!chip) return;
      const q = chip.dataset.hotspot;
      state.taxi.category = 'todos';
      els.taxiCategoryChips.querySelectorAll('[data-cat]').forEach((c) => {
        c.setAttribute('aria-pressed', String(c.dataset.cat === 'todos'));
      });
      els.taxiSearch.value = q;
      state.taxi.query = q;
      await runTaxiSearch();
      if (state.taxi.results.length > 0) {
        const first = state.taxi.results[0];
        selectTaxiDestination(first.location || first, true);
      }
    });

    els.taxiFichaInput.addEventListener('input', () => {
      const raw = Number(els.taxiFichaInput.value);
      if (Number.isFinite(raw) && raw >= 2 && raw <= 50) {
        state.taxi.fichaPrice = Math.round(raw);
        updateFichaCommandButton();
        recalcTaxiFareFromRoute();
      }
    });

    els.taxiFichaInput.addEventListener('blur', () => {
      const clamped = clamp(Math.round(Number(els.taxiFichaInput.value) || 20), 2, 50);
      state.taxi.fichaPrice = clamped;
      els.taxiFichaInput.value = String(clamped);
      updateFichaCommandButton();
      recalcTaxiFareFromRoute();
    });

    els.btnOpenAddPlace.addEventListener('click', () => openAddPlaceDialog());

    // Camionero & Transportista controls
    if (els.truckerSubmodeSwitch) {
      els.truckerSubmodeSwitch.addEventListener('click', (event) => {
        const btn = event.target.closest('[data-submode]');
        if (btn) switchTruckerSubmode(btn.dataset.submode);
      });
    }

    els.truckerCargoChips.addEventListener('click', (event) => {
      const chip = event.target.closest('[data-cargo]');
      if (!chip) return;
      if (isTransportistaSubmode()) {
        state.trucker.transportistaFilter = chip.dataset.cargo;
      } else {
        state.trucker.cargoFilter = chip.dataset.cargo;
      }
      els.truckerCargoChips.querySelectorAll('[data-cargo]').forEach((c) => {
        c.setAttribute('aria-pressed', String(c === chip));
      });
      renderTruckerRoutes();
      renderMap();
    });

    els.btnFocusTunnel.addEventListener('click', () => {
      if (isTransportistaSubmode()) {
        const base = getActiveTransportistaBase();
        panToWorld(Number(base.x), Number(base.y), 1.45);
        return;
      }
      const tun = state.camionero?.atajo_troncal;
      if (tun) {
        panToWorld(Number(tun.x), Number(tun.y), 1.65);
      }
    });

    els.truckerLevelSelect.addEventListener('change', () => {
      const nextLvl = clamp(Number(els.truckerLevelSelect.value) || 1, 1, 6);
      if (isTransportistaSubmode()) {
        state.trucker.transportistaLevel = nextLvl;
      } else {
        state.trucker.level = nextLvl;
      }
      renderCamioneroPanel();
    });

    els.truckerVipToggle.addEventListener('change', () => {
      state.trucker.transportistaVip = Boolean(els.truckerVipToggle.checked);
      renderCamioneroPanel();
    });

    els.btnTruckerAddTrip.addEventListener('click', () => {
      addTruckerTrip();
    });

    els.btnTruckerReset.addEventListener('click', () => {
      if (isTransportistaSubmode()) {
        state.trucker.transportistaSessionTrips = 0;
        state.trucker.transportistaSessionEarned = 0;
      } else {
        state.trucker.sessionTrips = 0;
        state.trucker.sessionEarned = 0;
      }
      renderTruckerSession();
    });

    // Map canvas pointer & wheel interaction
    els.mapCanvas.addEventListener(
      'wheel',
      (event) => {
        event.preventDefault();
        hideContextMenu();
        const rect = els.mapCanvas.getBoundingClientRect();
        const mx = event.clientX - rect.left;
        const my = event.clientY - rect.top;

        const before = screenToBase(mx, my);
        const factor = event.deltaY < 0 ? 1.18 : 1 / 1.18;
        const nextZoom = clamp(state.camera.zoom * factor, 0.22, 6.0);
        state.camera.zoom = nextZoom;

        state.camera.cx = before.bx - (mx - rect.width / 2) / nextZoom;
        state.camera.cy = before.by - (my - rect.height / 2) / nextZoom;
        updateTelemetryStrip();
        renderMap();
      },
      { passive: false }
    );

    els.mapCanvas.addEventListener('pointerdown', (event) => {
      if (event.button !== 0) return;
      hideContextMenu();
      state.pointer.dragging = true;
      state.pointer.dragMoved = false;
      state.pointer.downX = event.clientX;
      state.pointer.downY = event.clientY;
      state.pointer.lastX = event.clientX;
      state.pointer.lastY = event.clientY;
      els.mapCanvas.setPointerCapture(event.pointerId);
    });

    els.mapCanvas.addEventListener('pointermove', (event) => {
      const rect = els.mapCanvas.getBoundingClientRect();
      const sx = event.clientX - rect.left;
      const sy = event.clientY - rect.top;
      const world = screenToWorld(sx, sy);
      state.pointer.cursorWorld = { x: world.wx, y: world.wy };
      updateTelemetryStrip();

      if (state.pointer.dragging) {
        const dx = event.clientX - state.pointer.lastX;
        const dy = event.clientY - state.pointer.lastY;
        state.pointer.lastX = event.clientX;
        state.pointer.lastY = event.clientY;

        if (Math.hypot(event.clientX - state.pointer.downX, event.clientY - state.pointer.downY) > 4) {
          state.pointer.dragMoved = true;
        }

        state.camera.cx -= dx / state.camera.zoom;
        state.camera.cy -= dy / state.camera.zoom;
        renderMap();
        return;
      }

      const hit = findPinAtScreen(sx, sy);
      const prev = state.pointer.hoveredPin;
      if ((hit?.id || null) !== (prev?.id || null) || (hit?.kind || null) !== (prev?.kind || null)) {
        state.pointer.hoveredPin = hit;
        els.mapCanvas.style.cursor = state.taxi.pickOriginMode
          ? 'crosshair'
          : hit
          ? 'pointer'
          : 'grab';
        renderMap();
      }
    });

    els.mapCanvas.addEventListener('pointerup', (event) => {
      if (event.button !== 0 || !state.pointer.dragging) return;
      state.pointer.dragging = false;
      if (els.mapCanvas.hasPointerCapture(event.pointerId)) {
        els.mapCanvas.releasePointerCapture(event.pointerId);
      }

      if (state.pointer.dragMoved) return;

      const rect = els.mapCanvas.getBoundingClientRect();
      const sx = event.clientX - rect.left;
      const sy = event.clientY - rect.top;
      const world = screenToWorld(sx, sy);

      if (state.mode === 'taxi' && state.taxi.pickOriginMode) {
        state.taxi.origin = {
          nombre: `Posicion marcada (${inferRegion(world.wx, world.wy)})`,
          x: Number(world.wx.toFixed(1)),
          y: Number(world.wy.toFixed(1))
        };
        state.taxi.originCustomized = true;
        setPickOriginMode(false);
        renderTaxiOrigin();
        computeTaxiRoute(false);
        renderMap();
        showToast('Origen fijado', fmtCoordPair(world.wx, world.wy), 'ok');
        return;
      }

      const hit = findPinAtScreen(sx, sy);
      if (!hit) return;

      if (hit.kind === 'taxi') {
        selectTaxiDestination(hit.raw, false);
      } else if (hit.kind === 'trucker-route') {
        selectTruckerRoute(hit.raw, false);
      } else if (hit.kind === 'depot') {
        if (isTransportistaSubmode()) {
          state.trucker.selectedBaseId = hit.raw.id;
          state.trucker.customOrigin = null;
          renderCamioneroPanel();
          panToWorld(hit.raw.x, hit.raw.y, 1.35);
        } else {
          state.trucker.depotId = hit.raw.id;
          state.trucker.customOrigin = null;
          renderCamioneroPanel();
          if (state.trucker.selectedTarget) computeTruckerRoute(false);
        }
      }
    });

    els.mapCanvas.addEventListener('contextmenu', (event) => {
      event.preventDefault();
      const rect = els.mapCanvas.getBoundingClientRect();
      const world = screenToWorld(event.clientX - rect.left, event.clientY - rect.top);
      showContextMenu(event.clientX, event.clientY, world.wx, world.wy);
    });

    els.mapContextMenu.addEventListener('click', (event) => {
      const btn = event.target.closest('[data-ctx-action]');
      if (btn) handleContextAction(btn.dataset.ctxAction);
    });

    document.addEventListener('pointerdown', (event) => {
      if (!els.mapContextMenu.hidden && !els.mapContextMenu.contains(event.target)) {
        hideContextMenu();
      }
    });

    // Native dialog close & validation
    els.btnEditSelectedPlace.addEventListener('click', () => {
      if (state.taxi.selected) openEditPlaceDialog(state.taxi.selected);
    });
    els.btnDeleteSelectedPlace.addEventListener('click', () => {
      if (state.taxi.selected) openDeletePlaceDialog(state.taxi.selected);
    });

    els.btnCloseAddDialog.addEventListener('click', closeAddPlaceDialog);
    els.btnCancelAddPlace.addEventListener('click', closeAddPlaceDialog);

    els.btnCloseDeleteDialog.addEventListener('click', closeDeletePlaceDialog);
    els.btnCancelDeletePlace.addEventListener('click', closeDeletePlaceDialog);
    els.btnConfirmDeletePlace.addEventListener('click', handleConfirmDeletePlace);

    if (!SUPPORTS_CLOSED_BY) {
      const bindOutsideClose = (dialogEl, onClose) => {
        let downOutside = false;
        dialogEl.addEventListener('pointerdown', (event) => {
          const rect = dialogEl.getBoundingClientRect();
          downOutside =
            event.clientX < rect.left ||
            event.clientX > rect.right ||
            event.clientY < rect.top ||
            event.clientY > rect.bottom;
        });
        dialogEl.addEventListener('pointerup', (event) => {
          if (!downOutside) return;
          const rect = dialogEl.getBoundingClientRect();
          const upOutside =
            event.clientX < rect.left ||
            event.clientX > rect.right ||
            event.clientY < rect.top ||
            event.clientY > rect.bottom;
          downOutside = false;
          if (upOutside) onClose();
        });
      };
      bindOutsideClose(els.dialogAddPlace, closeAddPlaceDialog);
      bindOutsideClose(els.dialogConfirmDelete, closeDeletePlaceDialog);
    }

    els.formAddPlace.addEventListener(
      'invalid',
      (event) => {
        event.preventDefault();
        syncFieldValidity(event.target, true);
      },
      true
    );

    els.formAddPlace.addEventListener('input', (event) => {
      syncFieldValidity(event.target, true);
    });

    els.formAddPlace.addEventListener('submit', handleAddPlaceSubmit);

    // Global keyboard shortcuts
    document.addEventListener('keydown', (event) => {
      if (els.dialogAddPlace.open || els.dialogConfirmDelete.open) return;

      const key = event.key.toLowerCase();
      if ((event.ctrlKey || event.metaKey) && (key === 'k' || key === 'f')) {
        event.preventDefault();
        if (state.view !== 'workspace' || state.mode !== 'taxi') {
          openWorkspace('taxi');
        }
        window.requestAnimationFrame(() => {
          els.taxiSearch.focus();
          els.taxiSearch.select();
        });
        return;
      }

      if (event.key === 'Escape') {
        if (!els.mapContextMenu.hidden) hideContextMenu();
        if (state.taxi.pickOriginMode) setPickOriginMode(false);
        return;
      }

      const tag = event.target?.tagName;
      const isEditing =
        tag === 'INPUT' ||
        tag === 'TEXTAREA' ||
        tag === 'SELECT' ||
        Boolean(event.target?.isContentEditable);

      if (isEditing || event.ctrlKey || event.altKey || event.metaKey) return;

      if (event.key === '1') {
        event.preventDefault();
        switchMode('taxi');
      } else if (event.key === '2') {
        event.preventDefault();
        switchMode('camionero');
      }
    });

    // ResizeObserver & viewport listeners for crisp HiDPI canvas across Windows maximize transitions
    if (typeof ResizeObserver === 'function') {
      const ro = new ResizeObserver(() => {
        scheduleViewportSync();
      });
      ro.observe(els.mapStage);
      ro.observe(document.documentElement);
    }
    window.addEventListener('resize', scheduleViewportSync);
    if (window.visualViewport && typeof window.visualViewport.addEventListener === 'function') {
      window.visualViewport.addEventListener('resize', scheduleViewportSync);
    }
    document.addEventListener('visibilitychange', () => {
      if (!document.hidden) scheduleViewportSync();
    });

    REDUCED_MOTION_MQ.addEventListener('change', syncPulseLoop);
  }

  /* Hot-reload & Tauri event listeners */
  async function initLiveSync() {
    if (IS_TAURI && window.__TAURI__.event && typeof window.__TAURI__.event.listen === 'function') {
      try {
        await window.__TAURI__.event.listen('data-reloaded', () => {
          refreshBootstrap(true);
        });
        await window.__TAURI__.event.listen('chatlog-event', (event) => {
          handleChatEvent(event.payload);
        });
        await window.__TAURI__.event.listen('window-resized', () => {
          scheduleViewportSync();
        });
      } catch (_err) {
        // Fallback harmless if event plugin is unavailable
      }
    } else {
      state.timers.bootstrapPoll = window.setInterval(() => {
        refreshBootstrap(true);
      }, 4000);
    }
  }

  async function init() {
    cacheElements();
    bindEvents();
    syncViewDom();

    await Promise.all([loadMapImage(), refreshBootstrap(false)]);
    await initLiveSync();
  }

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', init, { once: true });
  } else {
    init();
  }
})();
