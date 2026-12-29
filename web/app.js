(() => {
  "use strict";

  const SVG_NS = "http://www.w3.org/2000/svg";
  const I18N = window.ThreadAtlasI18n;
  const KIND_LABEL_KEYS = {
    entry: "kind.entry",
    exit: "kind.exit",
    process: "kind.process",
    router: "kind.router",
    tool: "kind.tool",
    agent: "kind.agent",
    subgraph: "kind.subgraph",
    dynamic: "kind.dynamic",
    missing: "kind.missing",
  };
  const FILTER_LABEL_KEYS = {
    all: "filters.all",
    process: "filters.process",
    router: "filters.router",
    tool: "filters.tool",
    agent: "filters.agent",
    subgraph: "filters.subgraph",
    "entry-exit": "filters.entryExit",
  };
  const KIND_COLORS = {
    all: "var(--ta-muted)",
    process: "var(--ta-indigo)",
    router: "var(--ta-amber)",
    tool: "var(--ta-cyan)",
    agent: "var(--ta-indigo)",
    subgraph: "var(--ta-cyan)",
    "entry-exit": "var(--ta-rose)",
  };

  const $ = (id) => document.getElementById(id);
  const refs = {
    documentLabel: $("documentLabel"),
    graphSelect: $("graphSelect"),
    summaryStats: $("summaryStats"),
    pinButton: $("pinButton"),
    pinButtonLabel: $("pinButtonLabel"),
    catalogButton: $("catalogButton"),
    catalogPanel: $("catalogPanel"),
    catalogCloseButton: $("catalogCloseButton"),
    catalogRefreshButton: $("catalogRefreshButton"),
    catalogSearchInput: $("catalogSearchInput"),
    catalogStatus: $("catalogStatus"),
    catalogResults: $("catalogResults"),
    refreshButton: $("refreshButton"),
    exportButton: $("exportButton"),
    exportMenu: $("exportMenu"),
    searchInput: $("searchInput"),
    searchHint: $("searchHint"),
    clearSearchButton: $("clearSearchButton"),
    kindFilters: $("kindFilters"),
    layoutButton: $("layoutButton"),
    focusButton: $("focusButton"),
    fitButton: $("fitButton"),
    compareButton: $("compareButton"),
    traceButton: $("traceButton"),
    stage: $("stage"),
    graphSvg: $("graphSvg"),
    viewport: $("viewport"),
    edgesLayer: $("edgesLayer"),
    nodesLayer: $("nodesLayer"),
    stageNote: $("stageNote"),
    zoomOutButton: $("zoomOutButton"),
    zoomInButton: $("zoomInButton"),
    zoomOutput: $("zoomOutput"),
    loadingState: $("loadingState"),
    emptyState: $("emptyState"),
    emptyTitle: $("emptyTitle"),
    emptyMessage: $("emptyMessage"),
    emptyExample: $("emptyExample"),
    toastStack: $("toastStack"),
    rehearsalStatus: $("rehearsalStatus"),
    rehearsalBackButton: $("rehearsalBackButton"),
    rehearsalStepButton: $("rehearsalStepButton"),
    rehearsalResetButton: $("rehearsalResetButton"),
    rehearsalOptions: $("rehearsalOptions"),
    rehearsalTrail: $("rehearsalTrail"),
    healthButton: $("healthButton"),
    healthPulse: $("healthPulse"),
    healthTitle: $("healthTitle"),
    healthSubtitle: $("healthSubtitle"),
    tabFocus: $("tabFocus"),
    tabState: $("tabState"),
    tabHealth: $("tabHealth"),
    stateCount: $("stateCount"),
    healthCount: $("healthCount"),
    tabReview: $("tabReview"),
    reviewCount: $("reviewCount"),
    focusPanel: $("focusPanel"),
    statePanel: $("statePanel"),
    healthPanel: $("healthPanel"),
    reviewPanel: $("reviewPanel"),
    languageSwitch: $("languageSwitch"),
    analysisFileInput: $("analysisFileInput"),
    traceFileInput: $("traceFileInput"),
  };

  const state = {
    locale: I18N.normalizeLocale(navigator.language),
    localePreference: "auto",
    error: null,
    analysis: null,
    analysisKey: "",
    graphId: null,
    selectedNodeId: null,
    activeTab: "focus",
    search: "",
    searchMatches: [],
    searchMatchIndex: 0,
    kindFilter: "all",
    focusMode: false,
    lensField: null,
    viewport: { x: 0, y: 0, scale: 1 },
    positions: new Map(),
    manualPositions: new Set(),
    layoutSignature: "",
    graphStructureSignature: "",
    layoutDirection: "vertical",
    backEdges: new Set(),
    rehearsal: {
      active: false,
      current: null,
      path: [],
      edgeHistory: [],
      status: null,
    },
    pendingRequestId: null,
    requestCounter: 0,
    loading: false,
    drag: null,
    pan: null,
    toastTimer: null,
    pinned: false,
    pinnedPath: null,
    pinnedWorkflowId: null,
    pinnedVariable: null,
    preferredWorkflowId: null,
    preferredWorkflowVariable: null,
    graphStack: [],
    catalogOpen: false,
    catalog: null,
    catalogRequestId: null,
    catalogQuery: "",
    recentWorkflows: [],
    baseline: null,
    comparison: null,
    trace: null,
    traceFileName: "",
    pathExplorer: {
      start: "",
      end: "",
      routes: [],
      cycles: [],
      index: 0,
      nodes: new Set(),
      edges: new Set(),
    },
  };

  function escapeHtml(value) {
    return String(value ?? "")
      .replaceAll("&", "&amp;")
      .replaceAll("<", "&lt;")
      .replaceAll(">", "&gt;")
      .replaceAll('"', "&quot;")
      .replaceAll("'", "&#039;");
  }

  function truncate(value, max) {
    const text = String(value ?? "");
    return text.length > max ? `${text.slice(0, Math.max(1, max - 1))}…` : text;
  }

  function basename(path) {
    return String(path || "").replaceAll("\\", "/").split("/").filter(Boolean).pop() || "";
  }

  function t(key, params = {}) {
    return I18N.translate(state.locale, key, params);
  }

  function normalizeLocale(tag) {
    return I18N.normalizeLocale(tag);
  }

  function countText(count, oneKey, manyKey) {
    return t(count === 1 ? oneKey : manyKey, { count });
  }

  function kindLabel(kind) {
    return t(KIND_LABEL_KEYS[kind] || "kind.process");
  }

  function filterLabel(filter) {
    return t(FILTER_LABEL_KEYS[filter] || "filters.all");
  }

  function displayNodeLabel(node, fallback = "") {
    if (node?.id === "__start__") return t("node.start");
    if (node?.id === "__end__") return t("node.end");
    return node?.label || fallback;
  }

  function stateStyleLabel(style) {
    const mapping = {
      messages_state: "state.styleMessagesState",
      typed_dict: "state.styleTypedDict",
      dataclass: "state.styleDataclass",
      pydantic: "state.stylePydantic",
      "built-in messages_state": "state.styleMessagesState",
    };
    return style && mapping[style] ? t(mapping[style]) : t("state.styleNotParsed");
  }

  function createSvg(tag, attrs = {}) {
    const element = document.createElementNS(SVG_NS, tag);
    for (const [key, value] of Object.entries(attrs)) {
      if (value !== null && value !== undefined) {
        element.setAttribute(key, String(value));
      }
    }
    return element;
  }

  function currentGraph() {
    if (!state.analysis || !state.analysis.graphs.length) return null;
    return (
      state.analysis.graphs.find((graph) => graph.id === state.graphId) ||
      state.analysis.graphs[0] ||
      null
    );
  }

  function nodeSize(node) {
    if (node.kind === "entry" || node.kind === "exit") return { w: 132, h: 54 };
    if (node.kind === "dynamic" || node.kind === "missing") return { w: 180, h: 66 };
    return { w: 198, h: 78 };
  }

  function getGraphDiagnostics(graph = currentGraph()) {
    if (!graph || !state.analysis) return [];
    const severityRank = { error: 0, warning: 1, info: 2 };
    return state.analysis.diagnostics
      .filter((item) => item.graphId === graph.id || !item.graphId)
      .slice()
      .sort((a, b) => (severityRank[a.severity] ?? 9) - (severityRank[b.severity] ?? 9));
  }

  function outgoingEdges(graph, nodeId) {
    return graph.edges.filter((edge) => edge.from === nodeId);
  }

  function incomingEdges(graph, nodeId) {
    return graph.edges.filter((edge) => edge.to === nodeId);
  }

  function dedupeEdges(edges) {
    const seen = new Set();
    return edges.filter((edge) => {
      const key = `${edge.to}|${edge.kind}|${edge.label || ""}`;
      if (seen.has(key)) return false;
      seen.add(key);
      return true;
    });
  }

  function shortestRoute(graph, start, end) {
    if (!start || !end) return null;
    if (start === end) return { nodes: [start], edges: [] };
    const queue = [[start]];
    const visited = new Set([start]);
    while (queue.length) {
      const path = queue.shift();
      const current = path[path.length - 1];
      for (const edge of outgoingEdges(graph, current)) {
        if (visited.has(edge.to)) continue;
        const next = [...path, edge.to];
        if (edge.to === end) return routeFromNodes(graph, next);
        visited.add(edge.to);
        queue.push(next);
      }
    }
    return null;
  }

  function routeFromNodes(graph, nodes) {
    const edges = [];
    for (let index = 0; index < nodes.length - 1; index += 1) {
      const edge = graph.edges.find(
        (candidate) => candidate.from === nodes[index] && candidate.to === nodes[index + 1],
      );
      if (edge) edges.push(edge.id);
    }
    return { nodes, edges };
  }

  function enumerateSimpleRoutes(graph, start, end, limit = 24) {
    if (!start || !end) return [];
    const routes = [];
    const visiting = new Set();
    const path = [];
    let visits = 0;
    const visit = (node) => {
      if (routes.length >= limit || visits >= 12000) return;
      visits += 1;
      visiting.add(node);
      path.push(node);
      if (node === end) {
        routes.push(routeFromNodes(graph, [...path]));
      } else {
        for (const edge of outgoingEdges(graph, node)) {
          if (!visiting.has(edge.to)) visit(edge.to);
          if (routes.length >= limit) break;
        }
      }
      path.pop();
      visiting.delete(node);
    };
    visit(start);
    return routes.sort((left, right) => left.nodes.length - right.nodes.length);
  }

  function findCycleRoutes(graph) {
    const cycles = [];
    const seen = new Set();
    for (const edge of graph.edges.filter((candidate) => state.backEdges.has(candidate.id))) {
      const stem = shortestRoute(graph, edge.to, edge.from);
      if (!stem) continue;
      const nodes = [...stem.nodes];
      const edges = [...stem.edges, edge.id];
      const signature = [...new Set(nodes)].sort().join("|");
      if (seen.has(signature)) continue;
      seen.add(signature);
      cycles.push({ nodes, edges });
    }
    return cycles;
  }

  function pathLabel(route, graph) {
    return route.nodes
      .map((id) => {
        const node = graph.nodes.find((candidate) => candidate.id === id);
        return displayNodeLabel(node, id);
      })
      .join(" → ");
  }

  function cloneAnalysis(analysis) {
    if (typeof structuredClone === "function") return structuredClone(analysis);
    return JSON.parse(JSON.stringify(analysis));
  }

  function graphComparableData(graph) {
    const nodes = new Map(
      (graph.nodes || [])
        .filter((node) => !["entry", "exit"].includes(node.kind))
        .map((node) => [node.id, node]),
    );
    const edges = new Map();
    for (const edge of graph.edges || []) {
      const key = `${edge.from}|${edge.to}|${edge.kind}|${edge.label || ""}`;
      edges.set(key, edge);
    }
    const stateFields = new Map(
      (graph.stateFields || []).map((field) => [field.name, field]),
    );
    return { nodes, edges, stateFields };
  }

  function nodeComparisonLabel(node) {
    return [
      node.callable || "",
      node.kind || "",
      `reads:${(node.reads || []).join(",")}`,
      `writes:${(node.writes || []).join(",")}`,
      node.subgraph?.variable || "",
    ].join("|");
  }

  function fieldComparisonLabel(field) {
    return [
      field.typeName || "",
      field.baseType || "",
      field.default ?? "",
      field.reducer || "",
    ].join("|");
  }

  function compareAnalyses(beforeAnalysis, afterAnalysis, afterGraph) {
    const beforeGraphs = beforeAnalysis?.graphs || [];
    const beforeGraph =
      beforeGraphs.find((graph) => graph.workflowId === afterGraph.workflowId) ||
      beforeGraphs.find((graph) => graph.variable === afterGraph.variable);
    if (!beforeGraph) {
      return {
        status: "workflow-added",
        addedNodes: [],
        removedNodes: [],
        changedNodes: [],
        addedEdges: [],
        removedEdges: [],
        addedFields: [],
        removedFields: [],
        changedFields: [],
      };
    }
    const before = graphComparableData(beforeGraph);
    const after = graphComparableData(afterGraph);
    const addedNodes = [...after.nodes.keys()].filter((id) => !before.nodes.has(id));
    const removedNodes = [...before.nodes.keys()].filter((id) => !after.nodes.has(id));
    const changedNodes = [...after.nodes.keys()].filter(
      (id) =>
        before.nodes.has(id) &&
        nodeComparisonLabel(before.nodes.get(id)) !==
          nodeComparisonLabel(after.nodes.get(id)),
    );
    const addedEdges = [...after.edges.keys()].filter((key) => !before.edges.has(key));
    const removedEdges = [...before.edges.keys()].filter((key) => !after.edges.has(key));
    const addedFields = [...after.stateFields.keys()].filter(
      (name) => !before.stateFields.has(name),
    );
    const removedFields = [...before.stateFields.keys()].filter(
      (name) => !after.stateFields.has(name),
    );
    const changedFields = [...after.stateFields.keys()].filter(
      (name) =>
        before.stateFields.has(name) &&
        fieldComparisonLabel(before.stateFields.get(name)) !==
          fieldComparisonLabel(after.stateFields.get(name)),
    );
    const changed =
      addedNodes.length +
      removedNodes.length +
      changedNodes.length +
      addedEdges.length +
      removedEdges.length +
      addedFields.length +
      removedFields.length +
      changedFields.length;
    return {
      status: changed ? "changed" : "unchanged",
      addedNodes,
      removedNodes,
      changedNodes,
      addedEdges,
      removedEdges,
      addedFields,
      removedFields,
      changedFields,
      changed,
    };
  }

  function graphStructureSignature(graph) {
    return JSON.stringify({
      id: graph.id,
      nodes: graph.nodes.map((node) => [node.id, node.kind, node.callable]),
      edges: graph.edges.map((edge) => [edge.id, edge.from, edge.to, edge.kind, edge.label]),
    });
  }

  function findBackEdges(graph) {
    const adjacency = new Map(graph.nodes.map((node) => [node.id, []]));
    for (const edge of graph.edges) {
      if (!adjacency.has(edge.from)) adjacency.set(edge.from, []);
      adjacency.get(edge.from).push(edge);
    }
    const color = new Map();
    const back = new Set();
    const visit = (id) => {
      color.set(id, 1);
      for (const edge of adjacency.get(id) || []) {
        const targetColor = color.get(edge.to) || 0;
        if (targetColor === 1) {
          back.add(edge.id);
        } else if (targetColor === 0) {
          visit(edge.to);
        }
      }
      color.set(id, 2);
    };
    for (const node of graph.nodes) {
      if (!color.get(node.id)) visit(node.id);
    }
    return back;
  }

  function computeLayout(graph) {
    const nodes = graph.nodes;
    const nodeMap = new Map(nodes.map((node) => [node.id, node]));
    const order = new Map(nodes.map((node, index) => [node.id, index]));
    const backEdges = findBackEdges(graph);
    const forwardEdges = graph.edges.filter((edge) => !backEdges.has(edge.id));
    const incoming = new Map(nodes.map((node) => [node.id, []]));
    const outgoing = new Map(nodes.map((node) => [node.id, []]));
    const indegree = new Map(nodes.map((node) => [node.id, 0]));

    for (const edge of forwardEdges) {
      if (!indegree.has(edge.to)) continue;
      indegree.set(edge.to, indegree.get(edge.to) + 1);
      incoming.get(edge.to)?.push(edge.from);
      outgoing.get(edge.from)?.push(edge.to);
    }

    const queue = nodes
      .filter((node) => (indegree.get(node.id) || 0) === 0)
      .map((node) => node.id)
      .sort((a, b) => (order.get(a) ?? 0) - (order.get(b) ?? 0));
    const topo = [];
    while (queue.length) {
      const id = queue.shift();
      topo.push(id);
      for (const target of outgoing.get(id) || []) {
        indegree.set(target, indegree.get(target) - 1);
        if (indegree.get(target) === 0) {
          queue.push(target);
          queue.sort((a, b) => (order.get(a) ?? 0) - (order.get(b) ?? 0));
        }
      }
    }
    for (const node of nodes) {
      if (!topo.includes(node.id)) topo.push(node.id);
    }

    const rank = new Map(nodes.map((node) => [node.id, 0]));
    for (const id of topo) {
      const nextRank = (rank.get(id) || 0) + 1;
      for (const target of outgoing.get(id) || []) {
        if ((rank.get(target) || 0) < nextRank) rank.set(target, nextRank);
      }
    }

    const layers = new Map();
    for (const node of nodes) {
      const r = rank.get(node.id) || 0;
      if (!layers.has(r)) layers.set(r, []);
      layers.get(r).push(node.id);
    }
    const layerKeys = [...layers.keys()].sort((a, b) => a - b);
    let previousOrder = new Map();
    for (const layerKey of layerKeys) {
      const ids = layers.get(layerKey);
      ids.sort((a, b) => {
        const parentsA = (incoming.get(a) || []).map((id) => previousOrder.get(id)).filter(Number.isFinite);
        const parentsB = (incoming.get(b) || []).map((id) => previousOrder.get(id)).filter(Number.isFinite);
        const avgA = parentsA.length ? parentsA.reduce((sum, value) => sum + value, 0) / parentsA.length : 0;
        const avgB = parentsB.length ? parentsB.reduce((sum, value) => sum + value, 0) / parentsB.length : 0;
        return avgA - avgB || (order.get(a) ?? 0) - (order.get(b) ?? 0);
      });
      ids.forEach((id, index) => previousOrder.set(id, index));
    }

    const stageRect = refs.stage.getBoundingClientRect();
    const direction =
      layerKeys.length <= 4 && stageRect.width >= 980 ? "horizontal" : "vertical";
    state.layoutDirection = direction;
    const columnGap = direction === "vertical" ? 68 : 70;
    const rowGap = direction === "vertical" ? 42 : 46;
    const marginX = 86;
    const marginY = 84;
    const layerMetrics = layerKeys.map((layerKey) => {
      const ids = layers.get(layerKey);
      const sizes = ids.map((id) => nodeSize(nodeMap.get(id)));
      const totalWidth =
        sizes.reduce((sum, size) => sum + size.w, 0) +
        columnGap * Math.max(0, ids.length - 1);
      const totalHeight =
        sizes.reduce((sum, size) => sum + size.h, 0) +
        rowGap * Math.max(0, ids.length - 1);
      return { layerKey, ids, sizes, totalWidth, totalHeight };
    });
    const positions = new Map();

    if (direction === "vertical") {
      const maxRowWidth = Math.max(...layerMetrics.map((layer) => layer.totalWidth), 220);
      const rowPitch = Math.max(78, ...nodes.map((node) => nodeSize(node).h)) + rowGap;
      layerMetrics.forEach((layer, rowIndex) => {
        let x = marginX + (maxRowWidth - layer.totalWidth) / 2;
        const rowHeight = Math.max(...layer.sizes.map((size) => size.h));
        for (let index = 0; index < layer.ids.length; index += 1) {
          const id = layer.ids[index];
          const size = layer.sizes[index];
          positions.set(id, {
            x,
            y: marginY + rowIndex * rowPitch + (rowHeight - size.h) / 2,
            w: size.w,
            h: size.h,
          });
          x += size.w + columnGap;
        }
      });
    } else {
      const maxLayerHeight = Math.max(...layerMetrics.map((layer) => layer.totalHeight), 100);
      const maxNodeWidth = Math.max(...nodes.map((node) => nodeSize(node).w), 180);
      layerMetrics.forEach((layer, columnIndex) => {
        let y = marginY + (maxLayerHeight - layer.totalHeight) / 2;
        const x = marginX + columnIndex * (maxNodeWidth + columnGap);
        for (let index = 0; index < layer.ids.length; index += 1) {
          const id = layer.ids[index];
          const size = layer.sizes[index];
          positions.set(id, {
            x: x + (maxNodeWidth - size.w) / 2,
            y,
            w: size.w,
            h: size.h,
          });
          y += size.h + rowGap;
        }
      });
    }
    return positions;
  }

  function setLoading(isLoading) {
    state.loading = isLoading;
    refs.loadingState.hidden = !isLoading;
    refs.refreshButton.classList.toggle("spinning", isLoading);
  }

  function showToast(message, tone = "info") {
    const toast = document.createElement("div");
    toast.className = `toast ${tone === "error" ? "error" : ""}`;
    toast.textContent = message;
    refs.toastStack.append(toast);
    window.setTimeout(() => toast.remove(), 3200);
  }

  function postToHost(payload) {
    if (!window.openidea?.postMessage) return false;
    window.openidea.postMessage(JSON.stringify(payload));
    return true;
  }

  function applyStaticTranslations() {
    document.documentElement.lang = state.locale === "zh-CN" ? "zh-CN" : "en";
    document.querySelectorAll("[data-i18n]").forEach((element) => {
      element.textContent = t(element.dataset.i18n);
    });
    document.querySelectorAll("[data-i18n-html]").forEach((element) => {
      element.innerHTML = t(element.dataset.i18nHtml);
    });
    document.querySelectorAll("[data-i18n-title]").forEach((element) => {
      element.title = t(element.dataset.i18nTitle);
    });
    document.querySelectorAll("[data-i18n-aria-label]").forEach((element) => {
      element.setAttribute("aria-label", t(element.dataset.i18nAriaLabel));
    });
    document.querySelectorAll("[data-i18n-placeholder]").forEach((element) => {
      element.placeholder = t(element.dataset.i18nPlaceholder);
    });
    refs.languageSwitch?.querySelectorAll("[data-locale]").forEach((button) => {
      const active = normalizeLocale(button.dataset.locale) === state.locale;
      button.setAttribute("aria-pressed", String(active));
    });
  }

  function refreshLocalizedView() {
    applyStaticTranslations();
    if (state.analysis) {
      if (!state.analysis.graphs?.length) {
        showEmptyForNoGraph();
      }
      renderHeader();
      renderKindFilters();
      renderGraph({ animate: false });
      renderInspector();
      renderRehearsal();
      renderHealthSummary();
      if (state.catalogOpen) renderCatalog();
    } else if (state.error) {
      showAnalysisError(state.error.code, state.error.message);
    } else {
      renderInspector();
      renderRehearsal();
      renderHealthSummary();
    }
  }

  function chooseLocale(locale, options = {}) {
    const normalized = normalizeLocale(locale);
    if (options.fromHost && state.localePreference !== "auto") return;
    const wasManual = state.localePreference === "manual";
    if (!options.fromHost) state.localePreference = "manual";
    if (state.locale === normalized) {
      applyStaticTranslations();
      if (!options.fromHost && !wasManual && window.openidea?.postMessage) {
        requestAnalyze("locale", { silent: true, skipIfPending: false });
      }
      return;
    }
    state.locale = normalized;
    refreshLocalizedView();
    if (!options.fromHost && window.openidea?.postMessage) {
      requestAnalyze("locale", { silent: true, skipIfPending: false });
    }
  }

  function requestAnalyze(reason = "manual", options = {}) {
    if (!window.openidea?.postMessage) return;
    if (state.pendingRequestId && options.skipIfPending !== false) return;
    if (reason === "poll" && document.visibilityState === "hidden") return;
    const requestId = `atlas-${Date.now()}-${++state.requestCounter}`;
    state.pendingRequestId = requestId;
    if (!options.silent) {
      setLoading(true);
      if (!state.analysis) {
        refs.emptyState.hidden = true;
      }
    }
    const payload = { op: "analyze", requestId };
    if (options.path) {
      payload.path = options.path;
    } else if (state.pinned && state.pinnedPath) {
      payload.path = state.pinnedPath;
    }
    if (state.localePreference === "manual") payload.locale = state.locale;
    postToHost(payload);
  }

  function handleBackendMessage(raw) {
    let message;
    try {
      message = JSON.parse(raw);
    } catch {
      return;
    }
    if (message.op === "refresh") {
      requestAnalyze("refresh");
      return;
    }
    if (message.op === "command") {
      if (message.name === "browse") openCatalog();
      if (message.name === "compare") compareOrSnapshot();
      if (message.name === "trace") {
        setActiveTab("review", false);
        refs.traceFileInput.click();
      }
      if (message.name === "pin") togglePinned();
      return;
    }
    if (message.op === "catalog") {
      if (
        message.requestId &&
        state.catalogRequestId &&
        message.requestId !== state.catalogRequestId
      ) {
        return;
      }
      state.catalogRequestId = null;
      acceptCatalog(message.catalog, message.error);
      return;
    }
    if (message.op !== "analysis") return;
    if (message.requestId && state.pendingRequestId && message.requestId !== state.pendingRequestId) {
      return;
    }
    state.pendingRequestId = null;
    setLoading(false);
    if (message.locale) {
      const nextLocale = normalizeLocale(message.locale);
      if (state.localePreference === "auto" && nextLocale !== state.locale) {
        state.locale = nextLocale;
        applyStaticTranslations();
      }
    }
    if (!message.analysis) {
      if (state.pinned && state.analysis) {
        showToast(
          message.error || t("error.pinnedRefreshFailed"),
          "error",
        );
        return;
      }
      showAnalysisError(
        message.errorCode || "analysis_error",
        message.error || t("error.analysisFallback"),
      );
      return;
    }
    acceptAnalysis(message.analysis);
  }

  function acceptCatalog(catalog, error = "") {
    if (!catalog) {
      refs.catalogStatus.textContent = error || t("catalog.loadFailed");
      refs.catalogResults.innerHTML = "";
      return;
    }
    state.catalog = catalog;
    renderCatalog();
  }

  function acceptAnalysis(analysis) {
    state.error = null;
    const nextKey = `${analysis.document?.path || ""}#${analysis.document?.version ?? ""}#${analysis.graphs?.length ?? 0}#${analysis.diagnostics?.length ?? 0}#${state.locale}`;
    if (nextKey === state.analysisKey && state.analysis && !state.preferredWorkflowId) {
      state.analysis = analysis;
      return;
    }
    const hadAnalysis = Boolean(state.analysis);
    const previousGraphId = state.graphId;
    const previousDocumentPath = state.analysis?.document?.path;
    const previousSignature = state.graphStructureSignature;
    const previousSelection = state.selectedNodeId;
    const previousLens = state.lensField;
    state.analysis = analysis;
    state.analysisKey = nextKey;
    const graphs = analysis.graphs || [];
    if (!graphs.length) {
      state.graphId = null;
      state.selectedNodeId = null;
      state.positions.clear();
      clearGraphLayers();
      showEmptyForNoGraph();
      renderHeader();
      renderInspector();
      renderRehearsal();
      renderHealthSummary();
      return;
    }
    const preferred =
      state.preferredWorkflowId ||
      (state.pinned ? state.pinnedWorkflowId : null);
    const preferredVariable =
      state.preferredWorkflowVariable ||
      (state.pinned ? state.pinnedVariable : null);
    state.preferredWorkflowId = null;
    state.preferredWorkflowVariable = null;
    state.graphId =
      graphs.find((graph) => graph.workflowId === preferred)?.id ||
      graphs.find((graph) => graph.variable === preferredVariable)?.id ||
      graphs.find((graph) => graph.id === previousGraphId)?.id ||
      graphs[0].id;
    const selectedGraph = graphs.find((graph) => graph.id === state.graphId);
    const workflowChanged =
      previousDocumentPath !== analysis.document?.path ||
      state.graphId !== previousGraphId;
    state.selectedNodeId =
      selectedGraph?.nodes.some((node) => node.id === previousSelection) ? previousSelection : null;
    state.lensField =
      selectedGraph?.stateFields.some((field) => field.name === previousLens) ? previousLens : null;
    state.searchMatches = [];
    state.backEdges = new Set();
    if (workflowChanged) {
      state.graphStack = [];
      state.pathExplorer = {
        start: "",
        end: "",
        routes: [],
        cycles: [],
        index: 0,
        nodes: new Set(),
        edges: new Set(),
      };
      if (state.trace?.workflowId && state.trace.workflowId !== selectedGraph?.workflowId) {
        state.trace = null;
        state.traceFileName = "";
      }
    }
    state.comparison = state.baseline
      ? compareAnalyses(state.baseline.analysis, analysis, selectedGraph)
      : null;
    const structureChanged =
      state.graphId !== previousGraphId ||
      graphStructureSignature(selectedGraph) !== previousSignature;
    if (structureChanged) {
      state.pathExplorer = {
        start: "",
        end: "",
        routes: [],
        cycles: [],
        index: 0,
        nodes: new Set(),
        edges: new Set(),
      };
    }
    attachGraph({
      resetLayout: false,
      animate: structureChanged,
      fit: !hadAnalysis || structureChanged,
    });
    renderReviewPanel();
  }

  function showAnalysisError(code, message) {
    state.error = { code, message };
    state.analysis = null;
    state.analysisKey = "";
    state.graphId = null;
    state.selectedNodeId = null;
    state.positions.clear();
    clearGraphLayers();
    refs.emptyState.hidden = false;
    refs.stageNote.hidden = true;
    refs.documentLabel.textContent = code === "no_editor" ? t("header.waitingEditor") : "";
    if (code === "unsupported_language") {
      refs.emptyTitle.textContent = t("error.unsupportedTitle");
      refs.emptyMessage.textContent = t("error.unsupportedMessage");
      refs.emptyExample.hidden = false;
    } else if (code === "no_editor") {
      refs.emptyTitle.textContent = t("error.noEditorTitle");
      refs.emptyMessage.textContent = t("error.noEditorMessage");
      refs.emptyExample.hidden = false;
    } else {
      refs.emptyTitle.textContent = t("error.editorUnavailableTitle");
      refs.emptyMessage.textContent =
        code === "editor_unavailable"
          ? t("error.editorUnavailableMessage")
          : message || t("error.analysisFallback");
      refs.emptyExample.hidden = true;
    }
    refs.graphSelect.innerHTML = "";
    refs.graphSelect.disabled = true;
    refs.summaryStats.innerHTML = "";
    refs.healthPulse.className = "health-pulse";
    refs.healthTitle.textContent = t("health.waitingTitle");
    refs.healthSubtitle.textContent = t("health.waitingSubtitle");
    refs.stateCount.textContent = "0";
    refs.healthCount.textContent = "0";
    renderInspector();
    renderRehearsal();
  }

  function showEmptyForNoGraph() {
    refs.emptyState.hidden = false;
    refs.emptyTitle.textContent = t("empty.title");
    refs.emptyMessage.innerHTML = t("empty.message");
    refs.emptyExample.hidden = false;
    refs.stageNote.hidden = true;
  }

  function clearGraphLayers() {
    refs.edgesLayer.innerHTML = "";
    refs.nodesLayer.innerHTML = "";
    refs.graphSvg.classList.remove("has-graph");
  }

  function attachGraph({ resetLayout = false, animate = true, fit = true } = {}) {
    const graph = currentGraph();
    if (!graph) return;
    const previousRehearsal = state.rehearsal;
    refs.emptyState.hidden = true;
    refs.stageNote.hidden = true;
    refs.graphSvg.classList.add("has-graph");
    const signature = graphStructureSignature(graph);
    const structureChanged = signature !== state.graphStructureSignature;
    state.graphStructureSignature = signature;
    state.backEdges = findBackEdges(graph);

    if (resetLayout || structureChanged || state.positions.size === 0) {
      state.positions = computeLayout(graph);
      state.manualPositions = new Set();
    } else {
      const existing = new Map(state.positions);
      const next = computeLayout(graph);
      for (const node of graph.nodes) {
        if (existing.has(node.id) && state.manualPositions.has(node.id)) {
          next.set(node.id, existing.get(node.id));
        }
      }
      state.positions = next;
    }

    state.rehearsal =
      !structureChanged &&
      previousRehearsal.current &&
      graph.nodes.some((node) => node.id === previousRehearsal.current)
        ? previousRehearsal
        : buildInitialRehearsal(graph);
    renderHeader();
    renderKindFilters();
    renderGraph({ animate: animate && structureChanged });
    if (fit) {
      fitGraph({ animate: false });
      requestAnimationFrame(() => fitGraph({ animate: false }));
      window.setTimeout(() => fitGraph({ animate: false }), 80);
    }
    renderInspector();
    renderRehearsal();
    renderHealthSummary();
  }

  function buildInitialRehearsal(graph) {
    const start =
      graph.nodes.find((node) => node.kind === "entry")?.id ||
      graph.entryPoint ||
      graph.nodes[0]?.id ||
      null;
    return {
      active: false,
      current: start,
      path: start ? [start] : [],
      edgeHistory: [],
      status: null,
    };
  }

  function renderHeader() {
    const analysis = state.analysis;
    const graph = currentGraph();
    if (!analysis || !graph) return;
    refs.documentLabel.textContent = `${basename(analysis.document.path)} · ${t("header.version", {
      version: analysis.document.version,
    })}`;
    refs.documentLabel.title = analysis.document.path;
    refs.graphSelect.disabled = analysis.graphs.length <= 1;
    refs.graphSelect.innerHTML = analysis.graphs
      .map(
        (item) =>
          `<option value="${escapeHtml(item.id)}" ${item.id === graph.id ? "selected" : ""}>${escapeHtml(item.variable)} · ${escapeHtml(item.kind)}${item.parentGraphId ? ` · ${escapeHtml(t("header.subgraphOption"))}` : ""}</option>`,
      )
      .join("");
    renderPinState();

    const realNodes = graph.nodes.filter((node) => !["entry", "exit"].includes(node.kind));
    const conditional = graph.edges.filter((edge) => edge.kind === "conditional").length;
    const direct = graph.edges.filter((edge) => edge.kind === "direct").length;
    const loopCount = state.backEdges.size;
    const stats = [
      [t("stats.nodes"), realNodes.length],
      [t("stats.edges"), direct + conditional],
      [t("stats.conditionalEdges"), conditional],
      [t("stats.stateFields"), graph.stateFields?.length || 0],
    ];
    if (loopCount) stats.push([t("stats.loops"), loopCount]);
    refs.summaryStats.innerHTML = stats
      .map(
        ([label, value]) =>
          `<span class="stat-pill"><strong>${escapeHtml(value)}</strong>${escapeHtml(label)}</span>`,
      )
      .join("");
  }

  function renderPinState() {
    const graph = currentGraph();
    refs.pinButton.disabled = !graph;
    refs.pinButton.setAttribute("aria-pressed", String(state.pinned));
    refs.pinButton.classList.toggle("active", state.pinned);
    refs.pinButtonLabel.textContent = state.pinned
      ? t("pin.unpin")
      : t("pin.pin");
    refs.pinButton.title = state.pinned
      ? t("pin.pinnedTitle", {
          file: basename(state.pinnedPath || ""),
          graph: graph?.variable || "",
        })
      : t("pin.pinTitle");
  }

  function togglePinned() {
    const graph = currentGraph();
    if (!state.pinned) {
      if (!graph || !state.analysis?.document?.path) return;
      state.pinned = true;
      state.pinnedPath = state.analysis.document.path;
      state.pinnedWorkflowId = graph.workflowId || null;
      state.pinnedVariable = graph.variable;
      renderPinState();
      showToast(t("pin.pinnedToast", { graph: graph.variable }));
      return;
    }
    state.pinned = false;
    state.pinnedPath = null;
    state.pinnedWorkflowId = null;
    state.pinnedVariable = null;
    renderPinState();
    showToast(t("pin.followToast"));
    requestAnalyze("unpin", { silent: true, skipIfPending: false });
  }

  function openCatalog() {
    if (state.catalogOpen) return;
    state.catalogOpen = true;
    refs.catalogPanel.hidden = false;
    refs.catalogButton.setAttribute("aria-expanded", "true");
    refs.catalogSearchInput.value = state.catalogQuery;
    renderCatalog();
    requestCatalog();
    refs.catalogSearchInput.focus();
  }

  function closeCatalog() {
    state.catalogOpen = false;
    refs.catalogPanel.hidden = true;
    refs.catalogButton.setAttribute("aria-expanded", "false");
  }

  function requestCatalog() {
    if (!window.openidea?.postMessage) {
      refs.catalogStatus.textContent = t("catalog.hostUnavailable");
      return;
    }
    const requestId = `catalog-${Date.now()}-${++state.requestCounter}`;
    state.catalogRequestId = requestId;
    refs.catalogStatus.textContent = t("catalog.loading");
    refs.catalogResults.innerHTML = "";
    const payload = { op: "catalog", requestId };
    if (state.localePreference === "manual") payload.locale = state.locale;
    postToHost(payload);
  }

  function renderCatalog() {
    if (!state.catalogOpen) return;
    const catalog = state.catalog;
    if (!catalog) {
      if (!state.catalogRequestId) {
        refs.catalogStatus.textContent = t("catalog.emptyHint");
      }
      return;
    }
    const query = state.catalogQuery.trim().toLowerCase();
    const visible = catalog.workflows.filter((item) =>
      [
        item.fileName,
        item.path,
        item.variable,
        item.title,
        item.kind,
        item.state,
      ]
        .filter(Boolean)
        .join(" ")
        .toLowerCase()
        .includes(query),
    );
    const recentRank = new Map(
      state.recentWorkflows.map((item, index) => [item.workflowId, index]),
    );
    visible.sort((left, right) => {
      const leftRank = recentRank.get(left.workflowId);
      const rightRank = recentRank.get(right.workflowId);
      if (leftRank !== undefined || rightRank !== undefined) {
        return (leftRank ?? Number.MAX_SAFE_INTEGER) - (rightRank ?? Number.MAX_SAFE_INTEGER);
      }
      return 0;
    });
    state.catalogRendered = visible;
    const statusParts = [
      t("catalog.count", { count: visible.length }),
      t("catalog.scanned", { count: catalog.scannedFiles }),
    ];
    if (catalog.truncated) statusParts.push(t("catalog.truncated"));
    refs.catalogStatus.textContent = statusParts.join(" · ");
    refs.catalogResults.innerHTML = visible.length
      ? `<ul class="catalog-list">${visible
          .map((item, index) => {
            const active =
              state.pinned &&
              state.pinnedPath === item.path &&
              state.pinnedWorkflowId === item.workflowId;
            const recent = recentRank.has(item.workflowId);
            return `
              <li>
                <button type="button" class="catalog-item ${active ? "active" : ""} ${recent ? "recent" : ""}" data-workflow-index="${index}">
                  <span class="catalog-item-main">
                    <strong>${escapeHtml(item.variable)}</strong>
                    <small>${recent ? `${escapeHtml(t("catalog.recent"))} · ` : ""}${escapeHtml(item.fileName)}:${item.line + 1}</small>
                  </span>
                  <span class="catalog-item-meta">
                    <span>${escapeHtml(item.kind)}${item.state ? ` · ${escapeHtml(item.state)}` : ""}</span>
                    <span>${escapeHtml(t("catalog.nodes", { count: item.nodeCount }))}</span>
                    ${
                      item.warningCount
                        ? `<span class="catalog-warning">${escapeHtml(t("catalog.warnings", { count: item.warningCount }))}</span>`
                        : ""
                    }
                  </span>
                </button>
              </li>`;
          })
          .join("")}</ul>`
      : `<p class="catalog-empty">${escapeHtml(t("catalog.noResults"))}</p>`;
  }

  function openCatalogWorkflow(index) {
    const item = state.catalogRendered?.[index];
    if (!item) return;
    state.pinned = true;
    state.pinnedPath = item.path;
    state.pinnedWorkflowId = item.workflowId;
    state.pinnedVariable = item.variable;
    state.preferredWorkflowId = item.workflowId;
    state.preferredWorkflowVariable = item.variable;
    state.graphStack = [];
    state.recentWorkflows = [
      item,
      ...state.recentWorkflows.filter((entry) => entry.workflowId !== item.workflowId),
    ].slice(0, 8);
    try {
      window.localStorage.setItem(
        "threadAtlas.recentWorkflows",
        JSON.stringify(state.recentWorkflows),
      );
    } catch {
      // Recent history is optional; the catalog still works without storage.
    }
    closeCatalog();
    renderPinState();
    requestAnalyze("catalog", {
      path: item.path,
      silent: false,
      skipIfPending: false,
    });
  }

  function renderKindFilters() {
    const graph = currentGraph();
    if (!graph) return;
    const kinds = new Set(graph.nodes.map((node) => node.kind));
    const filters = [
      { id: "all", label: filterLabel("all") },
      { id: "process", label: filterLabel("process") },
      { id: "router", label: filterLabel("router") },
      { id: "tool", label: filterLabel("tool") },
      { id: "agent", label: filterLabel("agent") },
      { id: "subgraph", label: filterLabel("subgraph") },
      { id: "entry-exit", label: filterLabel("entry-exit") },
    ].filter((filter) => {
      if (filter.id === "all") return true;
      if (filter.id === "entry-exit") return kinds.has("entry") || kinds.has("exit");
      return kinds.has(filter.id);
    });
    if (state.kindFilter !== "all" && !filters.some((filter) => filter.id === state.kindFilter)) {
      state.kindFilter = "all";
    }
    refs.kindFilters.innerHTML = filters
      .map(
        (filter) => `
          <button type="button" class="filter-chip ${state.kindFilter === filter.id ? "active" : ""}" data-filter="${escapeHtml(filter.id)}" aria-pressed="${state.kindFilter === filter.id}">
            <i style="--kind-color:${KIND_COLORS[filter.id] || "var(--ta-muted)"}"></i>${escapeHtml(filter.label)}
          </button>`,
      )
      .join("");
  }

  const NODE_GLYPHS = {
    process: ["M3 8h8", "m8.5 5 3 3-3 3"],
    router: ["M3 8h3c4 0 3-4 7-4", "M6 8c4 0 3 4 7 4", "m10.5 2 2.5 2-2.5 2", "m10.5 10 2.5 2-2.5 2"],
    tool: ["M4 12l5-5", "M8.5 4.5a3 3 0 0 0 4 4L8 13H4v-4z"],
    agent: ["M8 2v2", "M8 12v2", "M4.2 4.2l1.4 1.4", "M10.4 10.4l1.4 1.4", "M2 8h2", "M12 8h2", "M4.2 11.8l1.4-1.4", "M10.4 5.6l1.4-1.4"],
    subgraph: ["M2 3h5v4H2z", "M9 9h5v4H9z", "M7 5h2v4H9"],
    entry: ["M5 3l7 5-7 5z"],
    exit: ["M5 4h6v8H5z"],
    dynamic: ["M5 6a3 3 0 0 1 6 0c0 2-3 2-3 4", "M8 12.2v.6"],
    missing: ["M8 3l6 10H2z", "M8 7v3", "M8 11.5v.5"],
  };

  function nodeGlyph(node) {
    const group = createSvg("g", { class: "node-kind-glyph" });
    const paths = NODE_GLYPHS[node.kind] || NODE_GLYPHS.process;
    for (const d of paths) {
      group.append(createSvg("path", { d }));
    }
    return group;
  }

  function nodePills(node, graph) {
    if (node.kind === "entry" || node.kind === "exit") return [];
    if (node.kind === "dynamic") return [t("pill.runtimeTarget")];
    if (node.kind === "missing") return [t("pill.notDeclared")];
    const pills = [];
    if (node.kind === "subgraph") {
      pills.push(t("pill.subgraph", { name: node.subgraph?.variable || "" }));
    }
    if (node.kind === "router") {
      const targets = new Set(
        outgoingEdges(graph, node.id)
          .filter((edge) => edge.kind === "conditional")
          .map((edge) => edge.to),
      );
      pills.push(countText(targets.size, "pill.branchOne", "pill.branchMany"));
    }
    if (node.reads?.length) pills.push(t("pill.read", { count: node.reads.length }));
    if (node.writes?.length) pills.push(t("pill.write", { count: node.writes.length }));
    return pills.slice(0, 2);
  }

  function renderNode(node, nodePos, graph, sequence, animate) {
    const { w, h } = nodePos;
    const isSynthetic = node.kind === "entry" || node.kind === "exit";
    const nodeLabel = displayNodeLabel(node, node.id);
    const group = createSvg("g", {
      class: "node-group",
      "data-id": node.id,
      "data-kind": node.kind,
      transform: `translate(${nodePos.x} ${nodePos.y})`,
      tabindex: "0",
      role: "button",
      "aria-label": `${kindLabel(node.kind)}: ${nodeLabel}`,
    });
    if (animate) {
      group.classList.add("entering");
      group.style.animationDelay = `${Math.min(sequence * 32, 420)}ms`;
    }
    const title = createSvg("title");
    title.textContent = node.callable
      ? `${nodeLabel}\n${node.callable}`
      : nodeLabel;
    group.append(title);
    group.append(
      createSvg("rect", {
        class: "node-card",
        width: w,
        height: h,
        rx: isSynthetic ? 18 : 14,
      }),
    );
    group.append(
      createSvg("rect", {
        class: "node-stripe",
        x: 0,
        y: isSynthetic ? 9 : 11,
        width: 5,
        height: h - (isSynthetic ? 18 : 22),
        rx: 2.5,
      }),
    );

    const badgeText = isSynthetic
      ? node.kind === "entry"
        ? "S"
        : "E"
      : node.kind === "dynamic"
        ? "?"
        : node.kind === "missing"
          ? "!"
          : String(sequence + 1).padStart(2, "0");
    group.append(
      createSvg("circle", {
        class: "node-index-bg",
        cx: isSynthetic ? 20 : 22,
        cy: isSynthetic ? h / 2 : 21,
        r: 10,
      }),
    );
    const indexText = createSvg("text", {
      class: "node-index-text",
      x: isSynthetic ? 20 : 22,
      y: isSynthetic ? h / 2 + 3.2 : 24.2,
      "text-anchor": "middle",
    });
    indexText.textContent = badgeText;
    group.append(indexText);

    const labelX = isSynthetic ? 36 : 40;
    const labelMax = isSynthetic ? 10 : 18;
    const label = createSvg("text", {
      class: "node-label",
      x: labelX,
      y: isSynthetic ? h / 2 + 4.6 : 25,
    });
    label.textContent = truncate(nodeLabel, labelMax);
    group.append(label);

    if (!isSynthetic) {
      const callable = createSvg("text", {
        class: "node-callable",
        x: 40,
        y: 43,
      });
      callable.textContent = truncate(node.callable || node.id, 24);
      group.append(callable);
    }

    const glyph = nodeGlyph(node);
    glyph.setAttribute("transform", `translate(${w - 27} ${isSynthetic ? (h - 16) / 2 : 7})`);
    group.append(glyph);

    const pills = nodePills(node, graph);
    let pillX = 40;
    const pillY = h - 22;
    for (const text of pills) {
      const width = Math.max(31, text.length * 5.3 + 12);
      if (pillX + width > w - 10) break;
      group.append(
        createSvg("rect", {
          class: "node-pill-bg",
          x: pillX,
          y: pillY,
          width,
          height: 15,
          rx: 5,
        }),
      );
      const pillText = createSvg("text", {
        class: "node-pill-text",
        x: pillX + width / 2,
        y: pillY + 10.4,
        "text-anchor": "middle",
      });
      pillText.textContent = text;
      group.append(pillText);
      pillX += width + 5;
    }
    return group;
  }

  function edgeLabelText(edge) {
    if (edge.label) return edge.label;
    if (edge.kind !== "conditional") return "";
    const router = (edge.router || "").replace(/^.*\./, "");
    return router ? truncate(router, 16) : t("edge.conditional");
  }

  function edgeDisplayLabel(edge) {
    return edge.label || (edge.kind === "conditional" ? t("edge.conditional") : t("edge.direct"));
  }

  function edgeGeometry(edge, occurrence, pairCount) {
    const source = state.positions.get(edge.from);
    const target = state.positions.get(edge.to);
    if (!source || !target) return null;
    const centerOffset = occurrence - (pairCount - 1) / 2;
    const vertical = state.layoutDirection === "vertical";

    if (edge.from === edge.to) {
      if (vertical) {
        const x1 = source.x + source.w;
        const y1 = source.y + source.h * 0.35;
        const right = x1 + 70 + Math.abs(centerOffset) * 16;
        const path = [
          `M ${x1} ${y1}`,
          `C ${right} ${y1}, ${right} ${y1 - 54}, ${source.x + source.w / 2} ${source.y}`,
          `S ${source.x + 42} ${y1}, ${x1} ${source.y + source.h * 0.65}`,
        ].join(" ");
        return {
          path,
          labelX: right + 4,
          labelY: source.y + 10,
        };
      }
      const x1 = source.x + source.w;
      const y1 = source.y + source.h / 2;
      const top = source.y - 70 - Math.abs(centerOffset) * 12;
      const path = [
        `M ${x1} ${y1}`,
        `C ${x1 + 76} ${y1}, ${x1 + 68} ${top}, ${source.x + source.w / 2} ${top}`,
        `S ${source.x - 66} ${y1}, ${source.x} ${y1}`,
      ].join(" ");
      return {
        path,
        labelX: source.x + source.w / 2,
        labelY: top - 4,
      };
    }

    if (vertical) {
      const isBack = state.backEdges.has(edge.id) || target.y + 10 < source.y;
      if (isBack) {
        const sx = source.x + source.w;
        const sy = source.y + source.h / 2;
        const tx = target.x + target.w;
        const ty = target.y + target.h / 2;
        const bend = 82 + Math.abs(centerOffset) * 24;
        const path = [
          `M ${sx} ${sy}`,
          `C ${sx + bend} ${sy}, ${tx + bend} ${ty}, ${tx} ${ty}`,
        ].join(" ");
        return {
          path,
          labelX: Math.max(sx, tx) + bend * 0.68,
          labelY: (sy + ty) / 2,
        };
      }
      const x1 = source.x + source.w / 2;
      const y1 = source.y + source.h;
      const x2 = target.x + target.w / 2;
      const y2 = target.y;
      const dy = Math.max(42, Math.abs(y2 - y1) * 0.42);
      const horizontalOffset = centerOffset * 22;
      const path = [
        `M ${x1} ${y1}`,
        `C ${x1 + horizontalOffset} ${y1 + dy}, ${x2 + horizontalOffset} ${y2 - dy}, ${x2} ${y2}`,
      ].join(" ");
      return {
        path,
        labelX: (x1 + x2) / 2 + horizontalOffset * 0.7,
        labelY: (y1 + y2) / 2,
      };
    }

    const isBack = state.backEdges.has(edge.id) || target.x + 10 < source.x;
    if (isBack) {
      const sx = source.x + source.w / 2;
      const sy = source.y + source.h;
      const tx = target.x + target.w / 2;
      const ty = target.y + target.h;
      const bend = 92 + Math.abs(centerOffset) * 22;
      const path = [
        `M ${sx} ${sy}`,
        `C ${sx} ${sy + bend}, ${tx} ${ty + bend}, ${tx} ${ty}`,
      ].join(" ");
      return {
        path,
        labelX: (sx + tx) / 2,
        labelY: Math.max(sy, ty) + bend * 0.72,
      };
    }

    const x1 = source.x + source.w;
    const y1 = source.y + source.h / 2;
    const x2 = target.x;
    const y2 = target.y + target.h / 2;
    const dx = Math.max(54, Math.abs(x2 - x1) * 0.44);
    const verticalOffset = centerOffset * 17;
    const path = [
      `M ${x1} ${y1}`,
      `C ${x1 + dx} ${y1 + verticalOffset}, ${x2 - dx} ${y2 + verticalOffset}, ${x2} ${y2}`,
    ].join(" ");
    return {
      path,
      labelX: (x1 + x2) / 2,
      labelY: (y1 + y2) / 2 + verticalOffset * 0.68,
    };
  }

  function renderEdges() {
    const graph = currentGraph();
    if (!graph) return;
    refs.edgesLayer.innerHTML = "";
    const pairTotals = new Map();
    for (const edge of graph.edges) {
      const key = `${edge.from}|${edge.to}`;
      pairTotals.set(key, (pairTotals.get(key) || 0) + 1);
    }
    const seen = new Map();
    for (const edge of graph.edges) {
      const key = `${edge.from}|${edge.to}`;
      const occurrence = seen.get(key) || 0;
      seen.set(key, occurrence + 1);
      const geometry = edgeGeometry(edge, occurrence, pairTotals.get(key) || 1);
      if (!geometry) continue;
      const group = createSvg("g", {
        class: "edge-group",
        "data-id": edge.id,
        "data-from": edge.from,
        "data-to": edge.to,
        "data-kind": edge.kind,
      });
      const title = createSvg("title");
      title.textContent = `${edge.from} → ${edge.to}${edge.label ? ` · ${edge.label}` : ""}`;
      group.append(title);
      group.append(
        createSvg("path", {
          class: "edge-path",
          d: geometry.path,
        }),
      );
      const label = edgeLabelText(edge);
      if (label) {
        const width = Math.max(30, label.length * 6 + 18);
        const height = 20;
        const labelGroup = createSvg("g", {
          class: "edge-label",
          transform: `translate(${geometry.labelX - width / 2} ${geometry.labelY - height / 2})`,
        });
        labelGroup.append(
          createSvg("rect", {
            class: "edge-label-bg",
            width,
            height,
            rx: 10,
          }),
        );
        const text = createSvg("text", {
          class: "edge-label-text",
          x: width / 2,
          y: 13.4,
          "text-anchor": "middle",
        });
        text.textContent = label;
        labelGroup.append(text);
        group.append(labelGroup);
      }
      refs.edgesLayer.append(group);
    }
  }

  function renderGraph({ animate = false } = {}) {
    const graph = currentGraph();
    if (!graph) return;
    refs.nodesLayer.innerHTML = "";
    renderEdges();
    let sequence = 0;
    for (const node of graph.nodes) {
      const position = state.positions.get(node.id);
      if (!position) continue;
      const synthetic = node.kind === "entry" || node.kind === "exit";
      refs.nodesLayer.append(renderNode(node, position, graph, synthetic ? 0 : sequence, animate));
      if (!synthetic) sequence += 1;
    }
    applyVisibilityClasses();
    updateViewportTransform();
  }

  function updateViewportTransform() {
    const { x, y, scale } = state.viewport;
    refs.viewport.setAttribute("transform", `translate(${x} ${y}) scale(${scale})`);
    refs.zoomOutput.textContent = `${Math.round(scale * 100)}%`;
  }

  function graphBounds() {
    if (!state.positions.size) return null;
    let minX = Infinity;
    let minY = Infinity;
    let maxX = -Infinity;
    let maxY = -Infinity;
    for (const position of state.positions.values()) {
      minX = Math.min(minX, position.x);
      minY = Math.min(minY, position.y);
      maxX = Math.max(maxX, position.x + position.w);
      maxY = Math.max(maxY, position.y + position.h);
    }
    return { minX, minY, maxX, maxY, width: maxX - minX, height: maxY - minY };
  }

  function fitGraph({ animate = true } = {}) {
    const bounds = graphBounds();
    if (!bounds) return;
    const rect = refs.stage.getBoundingClientRect();
    if (rect.width < 10 || rect.height < 10) return;
    const paddingX = Math.max(64, rect.width * 0.08);
    const paddingTop = 74;
    const paddingBottom = 64;
    const availableWidth = Math.max(100, rect.width - paddingX * 2);
    const availableHeight = Math.max(100, rect.height - paddingTop - paddingBottom);
    const scale = Math.min(
      1.25,
      Math.max(0.34, Math.min(availableWidth / bounds.width, availableHeight / bounds.height)),
    );
    state.viewport = {
      scale,
      x: paddingX - bounds.minX * scale + (availableWidth - bounds.width * scale) / 2,
      y: paddingTop - bounds.minY * scale + (availableHeight - bounds.height * scale) / 2,
    };
    if (animate) {
      refs.viewport.style.transition = "transform 220ms ease";
      window.setTimeout(() => {
        refs.viewport.style.transition = "";
      }, 240);
    }
    updateViewportTransform();
  }

  function zoomAt(factor, clientX, clientY, stage = refs.stage) {
    const rect = stage.getBoundingClientRect();
    const localX = clientX - rect.left;
    const localY = clientY - rect.top;
    const old = state.viewport;
    const nextScale = Math.min(2.6, Math.max(0.28, old.scale * factor));
    const ratio = nextScale / old.scale;
    state.viewport = {
      scale: nextScale,
      x: localX - (localX - old.x) * ratio,
      y: localY - (localY - old.y) * ratio,
    };
    updateViewportTransform();
  }

  function centerOnPosition(position, targetScale) {
    if (!position) return;
    const rect = refs.stage.getBoundingClientRect();
    const scale = targetScale || Math.max(0.72, Math.min(1.12, state.viewport.scale));
    state.viewport = {
      scale,
      x: rect.width / 2 - (position.x + position.w / 2) * scale,
      y: rect.height / 2 - (position.y + position.h / 2) * scale - 12,
    };
    updateViewportTransform();
  }

  function visibleNeighborhood(graph, nodeId) {
    const set = new Set([nodeId]);
    for (const edge of graph.edges) {
      if (edge.from === nodeId) set.add(edge.to);
      if (edge.to === nodeId) set.add(edge.from);
    }
    return set;
  }

  function matchesKind(node, filter = state.kindFilter) {
    if (filter === "all") return true;
    if (filter === "entry-exit") return node.kind === "entry" || node.kind === "exit";
    return node.kind === filter;
  }

  function searchMatchedStateFields(graph, query) {
    if (!query) return new Set();
    return new Set(
      (graph.stateFields || [])
        .filter((field) => field.name.toLowerCase().includes(query))
        .map((field) => field.name),
    );
  }

  function nodeMatchesSearch(node, query, matchedFields) {
    if (!query) return true;
    const haystack = [
      node.id,
      node.label,
      displayNodeLabel(node),
      node.callable,
      node.doc,
      ...(node.reads || []),
      ...(node.writes || []),
    ]
      .filter(Boolean)
      .join(" ")
      .toLowerCase();
    if (haystack.includes(query)) return true;
    return [...matchedFields].some(
      (field) => (node.reads || []).includes(field) || (node.writes || []).includes(field),
    );
  }

  function applyVisibilityClasses() {
    const graph = currentGraph();
    if (!graph) return;
    const query = state.search.trim().toLowerCase();
    const matchedFields = searchMatchedStateFields(graph, query);
    const matchedIds = new Set();
    if (query) {
      for (const node of graph.nodes) {
        if (nodeMatchesSearch(node, query, matchedFields)) matchedIds.add(node.id);
      }
    }
    state.searchMatches = [...matchedIds];

    const selected = state.selectedNodeId;
    const neighborhood = selected ? visibleNeighborhood(graph, selected) : null;
    const lensActive = Boolean(state.lensField);
    const lensNodes = new Set();
    if (lensActive) {
      for (const node of graph.nodes) {
        if ((node.reads || []).includes(state.lensField) || (node.writes || []).includes(state.lensField)) {
          lensNodes.add(node.id);
        }
      }
    }

    const visibility = new Map();
    for (const node of graph.nodes) {
      let visible = true;
      if (!matchesKind(node)) visible = false;
      if (query && !matchedIds.has(node.id)) visible = false;
      if (state.focusMode && selected && !neighborhood.has(node.id)) visible = false;
      if (lensActive && !lensNodes.has(node.id)) visible = false;
      visibility.set(node.id, visible);
    }

    for (const element of refs.nodesLayer.querySelectorAll(".node-group")) {
      const id = element.dataset.id;
      element.classList.remove(
        "dimmed",
        "match",
        "selected",
        "rehearsal-current",
        "lens-read",
        "lens-write",
        "path-node",
        "trace-visited",
        "trace-error",
      );
      if (id === selected) element.classList.add("selected");
      if (query && matchedIds.has(id)) element.classList.add("match");
      if (lensActive && lensNodes.has(id)) {
        const node = graph.nodes.find((item) => item.id === id);
        if ((node?.reads || []).includes(state.lensField)) element.classList.add("lens-read");
        if ((node?.writes || []).includes(state.lensField)) element.classList.add("lens-write");
      }
      if (state.rehearsal.active && id === state.rehearsal.current) {
        element.classList.add("rehearsal-current");
      }
      if (state.pathExplorer.nodes.has(id)) element.classList.add("path-node");
      if (state.trace?.nodes?.has(id)) element.classList.add("trace-visited");
      if (state.trace?.errorNodes?.has(id)) element.classList.add("trace-error");
      if (!visibility.get(id)) element.classList.add("dimmed");
    }

    const visitedEdges = new Set(state.rehearsal.active ? state.rehearsal.edgeHistory : []);
    for (const element of refs.edgesLayer.querySelectorAll(".edge-group")) {
      element.classList.remove("dimmed", "visited", "lens", "related", "path-edge", "trace-edge");
      const from = element.dataset.from;
      const to = element.dataset.to;
      let visible =
        visibility.get(from) !== false &&
        visibility.get(to) !== false &&
        (visibility.has(from) || from === "__start__") &&
        (visibility.has(to) || to === "__end__");
      if (lensActive) {
        if (lensNodes.has(from) && lensNodes.has(to)) {
          element.classList.add("lens");
        } else {
          visible = false;
        }
      }
      if (selected && (from === selected || to === selected)) {
        element.classList.add("related");
        if (state.focusMode) visible = true;
      }
      if (state.focusMode && selected && from !== selected && to !== selected) {
        visible = false;
      }
      if (visitedEdges.has(element.dataset.id)) {
        element.classList.add("visited");
        visible = true;
      }
      if (state.pathExplorer.edges.has(element.dataset.id)) {
        element.classList.add("path-edge");
      }
      if (state.trace?.edges?.has(element.dataset.id)) {
        element.classList.add("trace-edge");
      }
      if (!visible) element.classList.add("dimmed");
    }

    const noteParts = [];
    if (lensActive) {
      const readers = graph.nodes.filter((node) => (node.reads || []).includes(state.lensField)).length;
      const writers = graph.nodes.filter((node) => (node.writes || []).includes(state.lensField)).length;
      noteParts.push(
        t("stage.lensNote", {
          field: state.lensField,
          readers,
          writers,
        }),
      );
    } else if (query) {
      noteParts.push(
        state.searchMatches.length
          ? t(
              state.searchMatches.length === 1 ? "stage.searchOne" : "stage.searchMany",
              { query: state.search, count: state.searchMatches.length },
            )
          : t("stage.searchNone", { query: state.search }),
      );
    } else if (state.kindFilter !== "all") {
      noteParts.push(t("stage.filterNote", { filter: filterLabel(state.kindFilter) }));
    }
    if (state.pathExplorer.routes.length) {
      noteParts.push(t("stage.pathNote", { count: state.pathExplorer.routes.length }));
    }
    if (state.trace) {
      noteParts.push(t("stage.traceNote", { count: state.trace.matchedSteps }));
    }
    if (noteParts.length) {
      refs.stageNote.textContent = noteParts.join(" · ");
      refs.stageNote.hidden = false;
    } else {
      refs.stageNote.hidden = true;
    }
  }

  function selectNode(nodeId, options = {}) {
    const graph = currentGraph();
    if (!graph || !graph.nodes.some((node) => node.id === nodeId)) return;
    state.selectedNodeId = nodeId;
    state.lensField = options.keepLens ? state.lensField : null;
    if (state.rehearsal.active && !options.keepRehearsal) {
      state.rehearsal = buildInitialRehearsal(graph);
    }
    if (options.tab) setActiveTab(options.tab, false);
    applyVisibilityClasses();
    renderInspector();
    renderRehearsal();
    if (options.center !== false) {
      centerOnPosition(state.positions.get(nodeId));
    }
  }

  function clearSelection() {
    state.selectedNodeId = null;
    state.lensField = null;
    applyVisibilityClasses();
    renderInspector();
  }

  function openSubgraph(graphId) {
    const target = state.analysis?.graphs?.find((graph) => graph.id === graphId);
    if (!target || target.id === state.graphId) return;
    state.graphStack.push(state.graphId);
    state.graphId = target.id;
    state.selectedNodeId = null;
    state.lensField = null;
    state.pathExplorer = {
      start: "",
      end: "",
      routes: [],
      cycles: [],
      index: 0,
      nodes: new Set(),
      edges: new Set(),
    };
    syncGraphContext();
    attachGraph({ resetLayout: true, animate: true, fit: true });
  }

  function returnToParentGraph() {
    const graphId = state.graphStack.pop();
    if (!graphId) return;
    if (!state.analysis?.graphs?.some((graph) => graph.id === graphId)) return;
    state.graphId = graphId;
    state.selectedNodeId = null;
    state.lensField = null;
    state.pathExplorer = {
      start: "",
      end: "",
      routes: [],
      cycles: [],
      index: 0,
      nodes: new Set(),
      edges: new Set(),
    };
    syncGraphContext();
    attachGraph({ resetLayout: false, animate: true, fit: true });
  }

  function syncGraphContext() {
    const graph = currentGraph();
    if (!graph) return;
    state.comparison = state.baseline
      ? compareAnalyses(state.baseline.analysis, state.analysis, graph)
      : null;
    if (state.trace?.workflowId && state.trace.workflowId !== graph.workflowId) {
      state.trace = null;
      state.traceFileName = "";
    }
    renderReviewPanel();
  }

  function showPathRoute(route) {
    state.pathExplorer.nodes = new Set(route?.nodes || []);
    state.pathExplorer.edges = new Set(route?.edges || []);
    applyVisibilityClasses();
    renderFocusPanel();
  }

  function findExplorerPaths() {
    const graph = currentGraph();
    if (!graph) return;
    const start = state.pathExplorer.start;
    const end = state.pathExplorer.end;
    const routes = enumerateSimpleRoutes(graph, start, end);
    state.pathExplorer.searched = true;
    state.pathExplorer.routes = routes;
    state.pathExplorer.cycles = findCycleRoutes(graph);
    state.pathExplorer.index = 0;
    showPathRoute(routes[0] || null);
  }

  function setLens(field) {
    const next = state.lensField === field ? null : field;
    state.lensField = next;
    if (next) {
      state.focusMode = false;
      refs.focusButton.setAttribute("aria-pressed", "false");
    }
    applyVisibilityClasses();
    renderInspector();
  }

  function runSearch() {
    const graph = currentGraph();
    if (!graph) return;
    state.search = refs.searchInput.value;
    refs.clearSearchButton.hidden = !state.search;
    refs.searchHint.hidden = Boolean(state.search);
    applyVisibilityClasses();
    if (state.searchMatches.length) {
      state.searchMatchIndex = Math.min(state.searchMatchIndex, state.searchMatches.length - 1);
      const id = state.searchMatches[state.searchMatchIndex];
      selectNode(id, { center: true });
    } else if (state.selectedNodeId) {
      state.selectedNodeId = null;
      renderInspector();
    }
  }

  function clearSearch() {
    refs.searchInput.value = "";
    state.search = "";
    state.searchMatches = [];
    state.searchMatchIndex = 0;
    refs.clearSearchButton.hidden = true;
    refs.searchHint.hidden = false;
    applyVisibilityClasses();
  }

  function advanceSearch() {
    if (!state.searchMatches.length) return;
    state.searchMatchIndex = (state.searchMatchIndex + 1) % state.searchMatches.length;
    const id = state.searchMatches[state.searchMatchIndex];
    selectNode(id, { center: true });
  }

  function setActiveTab(tab, updateFocus = true) {
    state.activeTab = tab;
    const mapping = {
      focus: [refs.tabFocus, refs.focusPanel],
      state: [refs.tabState, refs.statePanel],
      health: [refs.tabHealth, refs.healthPanel],
      review: [refs.tabReview, refs.reviewPanel],
    };
    for (const [name, [button, panel]] of Object.entries(mapping)) {
      const active = name === tab;
      button.setAttribute("aria-selected", String(active));
      button.tabIndex = active ? 0 : -1;
      panel.hidden = !active;
      if (active && updateFocus) button.focus({ preventScroll: true });
    }
  }

  function edgeRow(edge, graph, direction) {
    const otherId = direction === "out" ? edge.to : edge.from;
    const other = graph.nodes.find((node) => node.id === otherId);
    const label = displayNodeLabel(other, otherId);
    const edgeLabel =
      edge.label ||
      (edge.kind === "conditional"
        ? truncate(edge.router || t("edge.route"), 14)
        : t("edge.direct"));
    return `
      <li>
        <button type="button" class="edge-row ${edge.kind === "conditional" ? "conditional" : ""}" data-select-node="${escapeHtml(otherId)}">
          <span class="edge-direction">${direction === "out" ? "→" : "←"}</span>
          <strong>${escapeHtml(label)}</strong>
          <small>${escapeHtml(edgeLabel)}</small>
        </button>
      </li>`;
  }

  function pathExplorerMarkup(graph) {
    const nodes = graph.nodes || [];
    const entry =
      nodes.find((node) => node.kind === "entry")?.id ||
      graph.entryPoint ||
      nodes[0]?.id ||
      "";
    const exit = nodes.find((node) => node.kind === "exit")?.id || nodes.at(-1)?.id || "";
    if (!nodes.some((node) => node.id === state.pathExplorer.start)) {
      state.pathExplorer.start = entry;
    }
    if (!nodes.some((node) => node.id === state.pathExplorer.end)) {
      state.pathExplorer.end = exit;
    }
    const options = (selected) =>
      nodes
        .map(
          (node) =>
            `<option value="${escapeHtml(node.id)}" ${node.id === selected ? "selected" : ""}>${escapeHtml(displayNodeLabel(node, node.id))}</option>`,
        )
        .join("");
    const routes = state.pathExplorer.routes || [];
    const routeMarkup = routes.length
      ? routes
          .map(
            (route, index) => `
              <button type="button" class="path-route ${index === state.pathExplorer.index ? "active" : ""}" data-path-route="${index}">
                <span>${index === 0 ? escapeHtml(t("paths.shortest")) : escapeHtml(t("paths.route", { number: index + 1 }))}</span>
                <small>${escapeHtml(pathLabel(route, graph))}</small>
              </button>`,
          )
          .join("")
      : `<p class="path-empty">${escapeHtml(t(state.pathExplorer.searched ? "paths.empty" : "paths.hint"))}</p>`;
    const cycles = findCycleRoutes(graph);
    const cycleMarkup = cycles.length
      ? cycles
          .slice(0, 6)
          .map(
            (route, index) => `
              <button type="button" class="path-route cycle" data-cycle-route="${index}">
                <span>${escapeHtml(t("paths.cycle"))}</span>
                <small>${escapeHtml(pathLabel(route, graph))}</small>
              </button>`,
          )
          .join("")
      : "";
    state.pathExplorer.cycles = cycles;
    return `
      <section class="inspector-section path-explorer">
        <h3 class="section-label">${escapeHtml(t("paths.title"))}</h3>
        <div class="path-selectors">
          <label><span>${escapeHtml(t("paths.from"))}</span><select data-path-start>${options(state.pathExplorer.start)}</select></label>
          <label><span>${escapeHtml(t("paths.to"))}</span><select data-path-end>${options(state.pathExplorer.end)}</select></label>
        </div>
        <button type="button" class="button secondary compact" data-find-paths>${escapeHtml(t("paths.find"))}</button>
        <div class="path-results">${routeMarkup}</div>
        ${
          cycleMarkup
            ? `<h4 class="path-subtitle">${escapeHtml(t("paths.cyclesTitle"))}</h4><div class="path-results">${cycleMarkup}</div>`
            : ""
        }
      </section>`;
  }

  function renderFocusPanel() {
    const graph = currentGraph();
    if (!graph) {
      refs.focusPanel.innerHTML = `
        <div class="empty-inspector">
          <p>${escapeHtml(t("focus.empty"))}</p>
        </div>`;
      return;
    }
    if (!state.selectedNodeId) {
      const incoming = graph.edges.filter((edge) => edge.to === "__start__").length;
      const outgoing = graph.edges.filter((edge) => edge.from === "__start__").length;
      const branching = graph.nodes.filter((node) => node.kind === "router").length;
      refs.focusPanel.innerHTML = `
        <div class="focus-hero">
          <p class="inspector-kicker">${escapeHtml(t("focus.kicker"))}</p>
          <h2 class="inspector-title">${escapeHtml(graph.variable)}</h2>
          <p class="inspector-subtitle">${escapeHtml(graph.kind)}${graph.state ? escapeHtml(t("focus.stateSuffix", { state: graph.state })) : ""}</p>
        </div>
        <section class="inspector-section">
          <h3 class="section-label">${escapeHtml(t("focus.structure"))}</h3>
          <dl class="info-grid">
            <dt>${escapeHtml(t("focus.entryPoint"))}</dt><dd>${escapeHtml(graph.entryPoint || t("focus.notDeclared"))}</dd>
            <dt>${escapeHtml(t("focus.state"))}</dt><dd>${escapeHtml(graph.state || t("focus.mapping"))}${graph.implementedState ? "" : escapeHtml(t("focus.notParsedInFileSuffix"))}</dd>
            <dt>${escapeHtml(t("focus.compiledVars"))}</dt><dd>${escapeHtml(graph.compiledVariables?.join(", ") || t("focus.notCompiled"))}</dd>
            <dt>${escapeHtml(t("focus.nodes"))}</dt><dd>${graph.nodes.filter((node) => !["entry", "exit"].includes(node.kind)).length}</dd>
            <dt>${escapeHtml(t("focus.edges"))}</dt><dd>${graph.edges.length}</dd>
            <dt>${escapeHtml(t("focus.routerNodes"))}</dt><dd>${branching}</dd>
            <dt>${escapeHtml(t("focus.loops"))}</dt><dd>${state.backEdges.size}</dd>
          </dl>
          ${
            graph.builder
              ? `<p class="build-origin">${escapeHtml(t("focus.builder", { name: graph.builder }))}</p>`
              : ""
          }
          ${
            state.graphStack.length
              ? `<button type="button" class="button secondary compact" data-back-graph>${escapeHtml(t("focus.backToParent"))}</button>`
              : ""
          }
        </section>
        ${pathExplorerMarkup(graph)}
        <section class="inspector-section">
          <h3 class="section-label">${escapeHtml(t("focus.howToRead"))}</h3>
          <ul class="note-list">
            <li>${escapeHtml(t("focus.tip1"))}</li>
            <li>${escapeHtml(t("focus.tip2"))}</li>
            <li>${escapeHtml(t("focus.tip3"))}</li>
            <li>${escapeHtml(t("focus.tip4"))}</li>
          </ul>
        </section>`;
      return;
    }
    const node = graph.nodes.find((item) => item.id === state.selectedNodeId);
    if (!node) {
      state.selectedNodeId = null;
      renderFocusPanel();
      return;
    }
    const incoming = incomingEdges(graph, node.id);
    const outgoing = outgoingEdges(graph, node.id);
    const source = node.source;
    const sourceName = source ? basename(source.path) : "";
    const kindClass = escapeHtml(node.kind);
    const nodeLabel = displayNodeLabel(node, node.id);
    const reads = node.reads || [];
    const writes = node.writes || [];
    const connectionRows = [
      ...incoming.map((edge) => edgeRow(edge, graph, "in")),
      ...outgoing.map((edge) => edgeRow(edge, graph, "out")),
    ].join("");

    refs.focusPanel.innerHTML = `
      <div class="focus-hero">
        <span class="kind-badge ${kindClass}">${escapeHtml(kindLabel(node.kind))}</span>
        <h2 class="inspector-title">${escapeHtml(nodeLabel)}</h2>
        ${node.callable ? `<div class="callable-block">${escapeHtml(node.callable)}</div>` : ""}
        ${node.doc ? `<p class="focus-doc">${escapeHtml(node.doc)}</p>` : ""}
        ${
          node.subgraph
            ? `<button type="button" class="button secondary reveal-button" data-open-subgraph="${escapeHtml(node.subgraph.graphId)}">${escapeHtml(t("focus.expandSubgraph", { name: node.subgraph.variable }))}</button>`
            : ""
        }
        ${
          source
            ? `<button type="button" class="button secondary reveal-button" data-reveal-path="${escapeHtml(source.path)}" data-reveal-line="${source.line}" data-reveal-column="${source.column}">
                <svg viewBox="0 0 20 20" aria-hidden="true"><path d="M7 4H4v12h12v-3M10 4h6v6M16 4l-8 8"/></svg>
                ${escapeHtml(source.symbol ? t("focus.revealFunction") : t("focus.revealConstruction"))}
              </button>`
            : ""
        }
      </div>
      <section class="inspector-section">
        <h3 class="section-label">${escapeHtml(t("focus.definition"))}</h3>
        <dl class="info-grid">
          <dt>${escapeHtml(t("node.nodeId"))}</dt><dd>${escapeHtml(node.id)}</dd>
          <dt>${escapeHtml(t("node.source"))}</dt><dd>${escapeHtml(source ? `${sourceName}:${source.line + 1}:${source.column + 1}` : t("focus.sourceUnavailable"))}</dd>
          <dt>${escapeHtml(t("node.resolution"))}</dt><dd>${escapeHtml(t(`resolution.${node.resolution || "unresolved"}`))}</dd>
          <dt>${escapeHtml(t("node.reads"))}</dt><dd>${reads.length ? escapeHtml(reads.join(", ")) : escapeHtml(t("focus.noReads"))}</dd>
          <dt>${escapeHtml(t("node.writes"))}</dt><dd>${writes.length ? escapeHtml(writes.join(", ")) : escapeHtml(t("focus.noWrites"))}</dd>
        </dl>
      </section>
      <section class="inspector-section">
        <h3 class="section-label">${escapeHtml(t("focus.adjacency", { count: incoming.length + outgoing.length }))}</h3>
        ${
          connectionRows
            ? `<ul class="edge-list">${connectionRows}</ul>`
            : `<p class="empty-inspector"><span>${escapeHtml(t("focus.noConnections"))}</span></p>`
        }
      </section>
      <section class="inspector-section">
        <h3 class="section-label">${escapeHtml(t("focus.stateFootprint"))}</h3>
        <div class="footprint">
          <div class="footprint-row">
            <span>${escapeHtml(t("focus.readFields"))}</span>
            <div class="chip-wrap">
              ${
                reads.length
                  ? reads
                      .map(
                        (field) =>
                          `<button type="button" class="field-chip read" data-lens-field="${escapeHtml(field)}">${escapeHtml(field)}</button>`,
                      )
                      .join("")
                  : `<span class="field-chip">${escapeHtml(t("focus.notDetected"))}</span>`
              }
            </div>
          </div>
          <div class="footprint-row">
            <span>${escapeHtml(t("focus.writeFields"))}</span>
            <div class="chip-wrap">
              ${
                writes.length
                  ? writes
                      .map(
                        (field) =>
                          `<button type="button" class="field-chip write" data-lens-field="${escapeHtml(field)}">${escapeHtml(field)}</button>`,
                      )
                      .join("")
                  : `<span class="field-chip">${escapeHtml(t("focus.notDetected"))}</span>`
              }
            </div>
          </div>
        </div>
      </section>
      ${
        node.notes?.length
          ? `<section class="inspector-section">
              <h3 class="section-label">${escapeHtml(t("focus.notes"))}</h3>
              <ul class="note-list">${node.notes.map((note) => `<li>${escapeHtml(note)}</li>`).join("")}</ul>
            </section>`
          : ""
      }`;
  }

  function renderStatePanel() {
    const graph = currentGraph();
    if (!graph) {
      refs.statePanel.innerHTML = `<p class="state-message">${escapeHtml(t("state.emptyNoGraph"))}</p>`;
      return;
    }
    if (!graph.state) {
      refs.statePanel.innerHTML = `<p class="state-message">${escapeHtml(t("state.noSchema"))}</p>`;
      return;
    }
    const definition = state.analysis?.states?.find((item) => item.name === graph.state);
    const fields = graph.stateFields || definition?.fields || [];
    const styleValue =
      definition?.style ||
      (graph.state === "MessagesState"
        ? "messages_state"
        : graph.implementedState
          ? "typed_dict"
          : "not_parsed");
    const styleLabel = stateStyleLabel(styleValue);
    const fieldCards = fields
      .map((field) => {
        const readers = graph.nodes.filter((node) => (node.reads || []).includes(field.name)).length;
        const writers = graph.nodes.filter((node) => (node.writes || []).includes(field.name)).length;
        return `
          <li class="field-card ${state.lensField === field.name ? "lens-active" : ""}">
            <div class="field-card-head">
              <strong>${escapeHtml(field.name)}</strong>
              <button type="button" data-lens-field="${escapeHtml(field.name)}">${escapeHtml(state.lensField === field.name ? t("state.cancelLens") : t("state.lens"))}</button>
            </div>
            <div class="field-type">${escapeHtml(field.typeName || field.type_name || "Any")}</div>
            <div class="field-meta">
              ${field.reducer ? `<span class="meta-tag reducer">${escapeHtml(t("state.reducer", { name: field.reducer }))}</span>` : ""}
              ${field.default !== null && field.default !== undefined ? `<span class="meta-tag">${escapeHtml(t("state.default", { value: field.default }))}</span>` : ""}
              <span class="meta-tag read">${escapeHtml(t("state.read", { count: readers }))}</span>
              <span class="meta-tag write">${escapeHtml(t("state.write", { count: writers }))}</span>
            </div>
          </li>`;
      })
      .join("");
    refs.statePanel.innerHTML = `
      <div class="state-head">
        <h3>${escapeHtml(graph.state)}</h3>
        <p>${escapeHtml(countText(fields.length, "state.fieldCountOne", "state.fieldCountMany"))}${graph.implementedState ? "" : escapeHtml(t("state.notInFileSuffix"))}</p>
        <span class="state-style">${escapeHtml(styleLabel)}</span>
      </div>
      ${
        state.lensField
          ? `<button type="button" class="button ghost compact" data-clear-lens style="margin-bottom:10px">${escapeHtml(t("state.clearLens", { field: state.lensField }))}</button>`
          : ""
      }
      ${
        fieldCards
          ? `<ul class="field-list">${fieldCards}</ul>`
          : `<p class="state-message">${escapeHtml(t("state.emptyFields"))}</p>`
      }`;
  }

  function renderHealthPanel() {
    const graph = currentGraph();
    const diagnostics = getGraphDiagnostics(graph);
    if (!graph) {
      refs.healthPanel.innerHTML = `<p class="state-message">${escapeHtml(t("health.empty"))}</p>`;
      return;
    }
    const errors = diagnostics.filter((item) => item.severity === "error").length;
    const warnings = diagnostics.filter((item) => item.severity === "warning").length;
    const notes = diagnostics.filter((item) => item.severity === "info").length;
    const coverage = graph.coverage || {};
    const siteMap = new Map();
    for (const source of [
      graph.source,
      ...(graph.nodes || []).map((node) => node.source),
      ...(graph.edges || []).map((edge) => edge.source),
    ].filter(Boolean)) {
      siteMap.set(`${source.path}:${source.line}:${source.column}`, source);
    }
    const sites = [...siteMap.values()].slice(0, 12);
    const items = diagnostics
      .map((item) => {
        const source = item.source;
        const clickable = item.nodeId || source;
        const attrs = item.nodeId
          ? `data-diagnostic-node="${escapeHtml(item.nodeId)}"`
          : source
            ? `data-reveal-path="${escapeHtml(source.path)}" data-reveal-line="${source.line}" data-reveal-column="${source.column}"`
            : "";
        return `
          <li class="diagnostic-item ${escapeHtml(item.severity)}">
            ${
              clickable
                ? `<button type="button" class="diagnostic-button" ${attrs}>${diagnosticCopy(item)}</button>`
                : `<div class="diagnostic-button">${diagnosticCopy(item)}</div>`
            }
          </li>`;
      })
      .join("");
    refs.healthPanel.innerHTML = `
      <section class="coverage-card">
        <div class="coverage-head">
          <strong>${escapeHtml(t("coverage.title"))}</strong>
          <small>${escapeHtml(t("coverage.subtitle"))}</small>
        </div>
        <div class="coverage-grid">
          <span><strong>${coverage.constructionSites || 0}</strong>${escapeHtml(t("coverage.sites"))}</span>
          <span><strong>${coverage.resolvedNodes || 0}</strong>${escapeHtml(t("coverage.resolved"))}</span>
          <span><strong>${coverage.inferredNodes || 0}</strong>${escapeHtml(t("coverage.inferred"))}</span>
          <span><strong>${coverage.unresolvedNodes || 0}</strong>${escapeHtml(t("coverage.unresolved"))}</span>
          <span><strong>${coverage.dynamicRoutes || 0}</strong>${escapeHtml(t("coverage.dynamic"))}</span>
          <span><strong>${coverage.subgraphs || 0}</strong>${escapeHtml(t("coverage.subgraphs"))}</span>
        </div>
        ${
          sites.length
            ? `<div class="coverage-sites"><span>${escapeHtml(t("coverage.sources"))}</span>${sites
                .map(
                  (source) =>
                    `<button type="button" data-reveal-path="${escapeHtml(source.path)}" data-reveal-line="${source.line}" data-reveal-column="${source.column}">${escapeHtml(basename(source.path))}:${source.line + 1}</button>`,
                )
                .join("")}</div>`
            : ""
        }
      </section>
      <div class="health-overview">
        <div class="health-metric ${errors ? "bad" : ""}"><strong>${errors}</strong><span>${escapeHtml(t("health.errors"))}</span></div>
        <div class="health-metric ${warnings ? "warn" : ""}"><strong>${warnings}</strong><span>${escapeHtml(t("health.warnings"))}</span></div>
        <div class="health-metric"><strong>${notes}</strong><span>${escapeHtml(t("health.notes"))}</span></div>
      </div>
      ${
        items
          ? `<ul class="diagnostic-list">${items}</ul>`
          : `<p class="state-message">${escapeHtml(t("health.clean"))}</p>`
      }`;
  }

  function captureSnapshot() {
    if (!state.analysis || !currentGraph()) return;
    state.baseline = {
      analysis: cloneAnalysis(state.analysis),
      capturedAt: Date.now(),
      label: t("review.snapshotLabel", {
        file: basename(state.analysis.document?.path || ""),
        graph: currentGraph().variable,
      }),
    };
    state.comparison = compareAnalyses(
      state.baseline.analysis,
      state.analysis,
      currentGraph(),
    );
    renderReviewPanel();
    renderHeader();
    showToast(t("review.snapshotSaved"));
  }

  function compareOrSnapshot() {
    if (!currentGraph()) return;
    if (!state.baseline) {
      captureSnapshot();
    }
    setActiveTab("review", false);
    renderReviewPanel();
  }

  function clearSnapshot() {
    state.baseline = null;
    state.comparison = null;
    renderReviewPanel();
    renderHeader();
    showToast(t("review.snapshotCleared"));
  }

  function traceAttribute(record, key) {
    if (!record || typeof record !== "object") return undefined;
    if (record[key] !== undefined) return record[key];
    if (record.attributes && !Array.isArray(record.attributes)) {
      if (record.attributes[key] !== undefined) return record.attributes[key];
    }
    if (Array.isArray(record.attributes)) {
      const item = record.attributes.find(
        (attribute) => attribute.key === key || attribute.name === key,
      );
      return item?.value?.stringValue ?? item?.value?.intValue ?? item?.value?.doubleValue ?? item?.value;
    }
    return undefined;
  }

  function collectTraceRecords(payload) {
    const records = [];
    const visit = (value, depth = 0) => {
      if (!value || depth > 8) return;
      if (Array.isArray(value)) {
        for (const item of value) visit(item, depth + 1);
        return;
      }
      if (typeof value !== "object") return;
      const looksLikeStep =
        value.node !== undefined ||
        value.nodeId !== undefined ||
        value.node_id !== undefined ||
        value.currentNode !== undefined ||
        value.current_node !== undefined ||
        value.step !== undefined ||
        value.event !== undefined ||
        (value.name !== undefined &&
          (value.start_time !== undefined ||
            value.startTimeUnixNano !== undefined ||
            value.run_type !== undefined ||
            value.runType !== undefined ||
            value.status !== undefined));
      if (looksLikeStep) records.push(value);
      for (const key of ["steps", "events", "trace", "runs", "child_runs", "childRuns", "spans", "items"]) {
        if (value[key]) visit(value[key], depth + 1);
      }
      if (value.resourceSpans) {
        for (const resource of value.resourceSpans || []) {
          for (const scope of resource.scopeSpans || resource.instrumentationLibrarySpans || []) {
            for (const span of scope.spans || []) visit(span, depth + 1);
          }
        }
      }
    };
    visit(payload);
    if (!records.length) {
      for (const key of ["logs", "records", "data"]) {
        if (Array.isArray(payload?.[key])) records.push(...payload[key]);
      }
    }
    return records;
  }

  function traceTimestamp(record) {
    const raw =
      traceAttribute(record, "timestamp") ??
      traceAttribute(record, "time") ??
      traceAttribute(record, "start_time") ??
      traceAttribute(record, "startTime") ??
      traceAttribute(record, "startTimeUnixNano");
    if (typeof raw === "number") return raw > 1e15 ? raw / 1e6 : raw;
    const parsed = Date.parse(raw || "");
    return Number.isFinite(parsed) ? parsed : Number.MAX_SAFE_INTEGER;
  }

  function traceDuration(record) {
    const explicit =
      traceAttribute(record, "durationMs") ??
      traceAttribute(record, "duration_ms") ??
      traceAttribute(record, "latencyMs") ??
      traceAttribute(record, "duration");
    if (typeof explicit === "number" && Number.isFinite(explicit)) return explicit;
    const start =
      traceAttribute(record, "start_time") ??
      traceAttribute(record, "startTimeUnixNano") ??
      traceAttribute(record, "startTime");
    const end =
      traceAttribute(record, "end_time") ??
      traceAttribute(record, "endTimeUnixNano") ??
      traceAttribute(record, "endTime");
    if (start !== undefined && end !== undefined) {
      const left = typeof start === "number" ? start : Date.parse(start);
      const right = typeof end === "number" ? end : Date.parse(end);
      if (Number.isFinite(left) && Number.isFinite(right)) {
        const scale = String(start).length > 15 ? 1e6 : 1;
        return Math.max(0, (right - left) / scale);
      }
    }
    return null;
  }

  function rawTraceNodeName(record) {
    return String(
      traceAttribute(record, "node") ??
        traceAttribute(record, "nodeId") ??
        traceAttribute(record, "node_id") ??
        traceAttribute(record, "currentNode") ??
        traceAttribute(record, "current_node") ??
        traceAttribute(record, "name") ??
        traceAttribute(record, "event") ??
        traceAttribute(record, "step") ??
        "",
    ).trim();
  }

  function matchTraceNode(graph, rawName) {
    const normalized = rawName
      .replace(/^.*[./]/, "")
      .trim()
      .toLowerCase();
    if (!normalized) return null;
    return (
      graph.nodes.find((node) => {
        const callable = String(node.callable || "")
          .replace(/^.*[./]/, "")
          .split("(")[0]
          .toLowerCase();
        return (
          String(node.id).toLowerCase() === normalized ||
          String(node.label || "").toLowerCase() === normalized ||
          callable === normalized
        );
      }) || null
    );
  }

  function findTraceEdge(graph, from, to) {
    return (
      graph.edges.find(
        (edge) =>
          edge.from === from &&
          edge.to === to &&
          edge.kind === "conditional",
      ) ||
      graph.edges.find((edge) => edge.from === from && edge.to === to) ||
      null
    );
  }

  function buildTraceOverlay(payload, fileName, graph) {
    const records = collectTraceRecords(payload).sort(
      (left, right) => traceTimestamp(left) - traceTimestamp(right),
    );
    const steps = [];
    const nodeCounts = new Map();
    const edgeCounts = new Map();
    const nodes = new Set();
    const edges = new Set();
    const errorNodes = new Set();
    const unmatchedEdges = [];
    let previousNodeId = null;
    let totalDuration = 0;
    for (const record of records) {
      const rawName = rawTraceNodeName(record);
      const node = matchTraceNode(graph, rawName);
      const explicitFromRaw =
        traceAttribute(record, "from") ??
        traceAttribute(record, "source") ??
        traceAttribute(record, "sourceNode");
      const explicitToRaw =
        traceAttribute(record, "to") ??
        traceAttribute(record, "target") ??
        traceAttribute(record, "targetNode");
      const explicitFrom = explicitFromRaw
        ? matchTraceNode(graph, String(explicitFromRaw))
        : null;
      const explicitTo = explicitToRaw
        ? matchTraceNode(graph, String(explicitToRaw))
        : node;
      const durationMs = traceDuration(record);
      if (durationMs !== null) totalDuration += durationMs;
      const errorValue =
        traceAttribute(record, "error") ??
        traceAttribute(record, "exception") ??
        traceAttribute(record, "status");
      const hasError =
        Boolean(errorValue) &&
        ![false, "ok", "OK", "STATUS_CODE_OK", "success"].includes(errorValue);
      let edge = null;
      const fromId = explicitFrom?.id || previousNodeId;
      const toId = explicitTo?.id || node?.id || null;
      if (node) {
        nodes.add(node.id);
        nodeCounts.set(node.id, (nodeCounts.get(node.id) || 0) + 1);
        if (hasError) errorNodes.add(node.id);
      }
      if (fromId && toId && fromId !== toId) {
        edge = findTraceEdge(graph, fromId, toId);
        if (edge) {
          edges.add(edge.id);
          edgeCounts.set(edge.id, (edgeCounts.get(edge.id) || 0) + 1);
        } else {
          unmatchedEdges.push({ from: fromId, to: toId });
        }
      }
      steps.push({
        rawName,
        nodeId: node?.id || null,
        fromId: fromId || null,
        toId,
        edgeId: edge?.id || null,
        durationMs,
        error: hasError,
      });
      previousNodeId = node?.id || null;
    }
    return {
      fileName,
      workflowId: graph.workflowId,
      steps,
      totalSteps: records.length,
      matchedSteps: steps.filter((step) => step.nodeId || step.edgeId).length,
      unknownSteps: steps.filter((step) => !step.nodeId && !step.edgeId).length,
      nodes,
      nodeCounts,
      edges,
      edgeCounts,
      errorNodes,
      unmatchedEdges,
      totalDuration,
    };
  }

  function parseTraceText(text) {
    try {
      return JSON.parse(text);
    } catch (error) {
      const lines = text
        .split(/\r?\n/)
        .map((line) => line.trim())
        .filter(Boolean);
      if (!lines.length) throw error;
      return lines.map((line) => JSON.parse(line));
    }
  }

  function renderReviewPanel() {
    const graph = currentGraph();
    const baseline = state.baseline;
    const comparison = state.comparison;
    const trace = state.trace;
    const diffCount = comparison?.changed || 0;
    const traceIssues = trace
      ? trace.unknownSteps + trace.unmatchedEdges.length + trace.errorNodes.size
      : 0;
    refs.reviewCount.textContent = String(diffCount + traceIssues);
    refs.compareButton.classList.toggle("active", Boolean(baseline));
    refs.traceButton.classList.toggle("active", Boolean(trace));
    if (!graph) {
      refs.reviewPanel.innerHTML = `<p class="state-message">${escapeHtml(t("review.empty"))}</p>`;
      return;
    }
    const renderChanges = () => {
      if (!baseline) {
        return `<p class="state-message">${escapeHtml(t("review.snapshotHint"))}</p>`;
      }
      if (comparison?.status === "workflow-added") {
        return `<p class="review-clear">${escapeHtml(t("review.workflowAdded"))}</p>`;
      }
      if (!comparison?.changed) {
        return `<p class="review-clear">${escapeHtml(t("review.unchanged"))}</p>`;
      }
      const rows = [
        ["added", "review.addedNodes", comparison.addedNodes],
        ["removed", "review.removedNodes", comparison.removedNodes],
        ["changed", "review.changedNodes", comparison.changedNodes],
        ["added", "review.addedEdges", comparison.addedEdges],
        ["removed", "review.removedEdges", comparison.removedEdges],
        ["changed", "review.changedFields", comparison.changedFields],
        ["added", "review.addedFields", comparison.addedFields],
        ["removed", "review.removedFields", comparison.removedFields],
      ]
        .filter(([, , values]) => values.length)
        .map(
          ([tone, key, values]) => `
            <li class="change-row ${tone}">
              <strong>${escapeHtml(t(key, { count: values.length }))}</strong>
              <code>${escapeHtml(values.join(", "))}</code>
            </li>`,
        )
        .join("");
      return `<ul class="change-list">${rows}</ul>`;
    };
    const renderTrace = () => {
      if (!trace) {
        return `<p class="state-message">${escapeHtml(t("review.traceHint"))}</p>`;
      }
      const durations = trace.steps
        .filter((step) => step.durationMs !== null)
        .sort((left, right) => right.durationMs - left.durationMs)
        .slice(0, 5);
      const errorNames = [...trace.errorNodes].map((id) => {
        const node = graph.nodes.find((candidate) => candidate.id === id);
        return displayNodeLabel(node, id);
      });
      const unmatched = trace.unmatchedEdges.slice(0, 6);
      return `
        <div class="trace-summary">
          <div class="trace-file"><strong>${escapeHtml(trace.fileName || t("review.traceSource"))}</strong><small>${escapeHtml(t("review.traceMatched", { matched: trace.matchedSteps, total: trace.totalSteps }))}</small></div>
          <div class="trace-metrics">
            <span><strong>${trace.matchedSteps}</strong>${escapeHtml(t("review.matched"))}</span>
            <span><strong>${trace.unknownSteps}</strong>${escapeHtml(t("review.unknown"))}</span>
            <span><strong>${trace.unmatchedEdges.length}</strong>${escapeHtml(t("review.unmatchedEdges"))}</span>
            <span><strong>${Math.round(trace.totalDuration)}ms</strong>${escapeHtml(t("review.duration"))}</span>
          </div>
        </div>
        ${
          errorNames.length
            ? `<div class="review-alert"><strong>${escapeHtml(t("review.errorNodes"))}</strong><span>${escapeHtml(errorNames.join(", "))}</span></div>`
            : ""
        }
        ${
          unmatched.length
            ? `<div class="review-alert possible"><strong>${escapeHtml(t("review.unmatchedTitle"))}</strong>${unmatched
                .map((edge) => `<code>${escapeHtml(edge.from)} → ${escapeHtml(edge.to)}</code>`)
                .join("")}</div>`
            : ""
        }
        ${
          durations.length
            ? `<div class="trace-slowest"><strong>${escapeHtml(t("review.slowest"))}</strong>${durations
                .map((step) => {
                  const node = graph.nodes.find((candidate) => candidate.id === step.nodeId);
                  return `<span><b>${escapeHtml(displayNodeLabel(node, step.rawName || step.nodeId))}</b><code>${Math.round(step.durationMs)}ms</code></span>`;
                })
                .join("")}</div>`
            : ""
        }`;
    };
    refs.reviewPanel.innerHTML = `
      <section class="review-section">
        <div class="review-heading">
          <div>
            <h3>${escapeHtml(t("review.snapshotTitle"))}</h3>
            <p>${escapeHtml(baseline?.label || t("review.snapshotHint"))}</p>
          </div>
        </div>
        <div class="review-actions">
          <button type="button" class="button secondary compact" data-capture-snapshot>${escapeHtml(baseline ? t("review.recapture") : t("review.capture"))}</button>
          <button type="button" class="button ghost compact" data-load-baseline>${escapeHtml(t("review.compareJson"))}</button>
          ${baseline ? `<button type="button" class="button ghost compact" data-clear-baseline>${escapeHtml(t("review.clear"))}</button>` : ""}
        </div>
        ${renderChanges()}
      </section>
      <section class="review-section trace-section">
        <div class="review-heading">
          <div>
            <h3>${escapeHtml(t("review.traceSection"))}</h3>
            <p>${escapeHtml(t("review.localOnly"))}</p>
          </div>
        </div>
        <div class="review-actions">
          <button type="button" class="button secondary compact" data-import-trace>${escapeHtml(t("review.importTrace"))}</button>
          ${trace ? `<button type="button" class="button ghost compact" data-clear-trace>${escapeHtml(t("review.clear"))}</button>` : ""}
        </div>
        ${renderTrace()}
      </section>`;
  }

  function diagnosticCopy(item) {
    return `
      <span class="diagnostic-dot"></span>
      <span class="diagnostic-copy">
        <strong>${escapeHtml(item.message)}</strong>
        <code>${escapeHtml(item.certainty === "possible" ? t("coverage.possible") : item.code)}${item.certainty === "possible" ? ` · ${escapeHtml(item.code)}` : ""}${item.source ? ` · ${escapeHtml(basename(item.source.path))}:${item.source.line + 1}` : ""}</code>
      </span>`;
  }

  function renderInspector() {
    const graph = currentGraph();
    const diagnostics = getGraphDiagnostics(graph);
    refs.stateCount.textContent = String(graph?.stateFields?.length || 0);
    refs.healthCount.textContent = String(diagnostics.length);
    renderFocusPanel();
    renderStatePanel();
    renderHealthPanel();
    renderReviewPanel();
    setActiveTab(state.activeTab, false);
  }

  function rehearsalOptions() {
    const graph = currentGraph();
    const rehearsal = state.rehearsal;
    if (!graph || !rehearsal.current) return [];
    return dedupeEdges(outgoingEdges(graph, rehearsal.current));
  }

  function resetRehearsal(render = true) {
    const graph = currentGraph();
    if (!graph) return;
    state.rehearsal = buildInitialRehearsal(graph);
    applyVisibilityClasses();
    if (render) renderRehearsal();
  }

  function moveRehearsal(edge) {
    const graph = currentGraph();
    if (!graph) return;
    const rehearsal = state.rehearsal;
    rehearsal.active = true;
    rehearsal.current = edge.to;
    rehearsal.path.push(edge.to);
    rehearsal.edgeHistory.push(edge.id);
    const target = graph.nodes.find((node) => node.id === edge.to);
    rehearsal.status =
      target?.kind === "exit"
        ? { key: "rehearsal.reachedEnd" }
        : target?.kind === "dynamic"
          ? { key: "rehearsal.dynamicNode" }
          : {
              key: "rehearsal.reachedNode",
              params: { node: displayNodeLabel(target, edge.to) },
            };
    applyVisibilityClasses();
    renderRehearsal();
  }

  function stepRehearsal() {
    const rehearsal = state.rehearsal;
    if (!rehearsal.current) return;
    if (!rehearsal.active) {
      rehearsal.active = true;
      rehearsal.status = { key: "rehearsal.started" };
      applyVisibilityClasses();
      renderRehearsal();
      return;
    }
    const options = rehearsalOptions();
    if (options.length === 1) {
      moveRehearsal(options[0]);
    } else if (options.length > 1) {
      rehearsal.status = { key: "rehearsal.multipleOutgoing" };
      renderRehearsal();
    } else {
      rehearsal.status = { key: "rehearsal.noOutgoing" };
      renderRehearsal();
    }
  }

  function backRehearsal() {
    const rehearsal = state.rehearsal;
    if (rehearsal.path.length <= 1) return;
    rehearsal.path.pop();
    rehearsal.edgeHistory.pop();
    rehearsal.current = rehearsal.path[rehearsal.path.length - 1];
    rehearsal.active = true;
    rehearsal.status = { key: "rehearsal.stepBack" };
    applyVisibilityClasses();
    renderRehearsal();
  }

  function jumpRehearsal(index) {
    const rehearsal = state.rehearsal;
    if (index < 0 || index >= rehearsal.path.length) return;
    rehearsal.path = rehearsal.path.slice(0, index + 1);
    rehearsal.edgeHistory = rehearsal.edgeHistory.slice(0, index);
    rehearsal.current = rehearsal.path[index];
    rehearsal.active = true;
    rehearsal.status =
      index === 0
        ? { key: "rehearsal.backAtEntry" }
        : {
            key: "rehearsal.atNode",
            params: {
              node: displayNodeLabel(
                graph.nodes.find((node) => node.id === rehearsal.current),
                rehearsal.current,
              ),
            },
          };
    applyVisibilityClasses();
    renderRehearsal();
  }

  function renderRehearsal() {
    const graph = currentGraph();
    if (!graph) {
      refs.rehearsalStatus.textContent = t("rehearsal.waiting");
      refs.rehearsalBackButton.disabled = true;
      refs.rehearsalStepButton.disabled = true;
      refs.rehearsalResetButton.disabled = true;
      refs.rehearsalOptions.innerHTML = "";
      refs.rehearsalTrail.innerHTML = "";
      return;
    }
    const rehearsal = state.rehearsal;
    const options = rehearsal.active ? rehearsalOptions() : [];
    const current = graph.nodes.find((node) => node.id === rehearsal.current);
    const statusText =
      rehearsal.active && rehearsal.status
        ? t(rehearsal.status.key, rehearsal.status.params || {})
        : t("rehearsal.idle");
    refs.rehearsalStatus.textContent = statusText;
    refs.rehearsalBackButton.disabled = rehearsal.path.length <= 1;
    refs.rehearsalResetButton.disabled = !rehearsal.current;
    refs.rehearsalStepButton.textContent = t(
      rehearsal.active ? "rehearsal.stepActive" : "rehearsal.stepIdle",
    );
    const canStep =
      Boolean(rehearsal.current) &&
      (!rehearsal.active ||
        (current?.kind !== "exit" && current?.kind !== "dynamic" && options.length === 1));
    refs.rehearsalStepButton.disabled = !canStep;

    refs.rehearsalOptions.innerHTML =
      rehearsal.active && options.length > 1
        ? `<span class="route-option-label">${escapeHtml(t("rehearsal.chooseNext"))}</span>${options
            .map(
              (edge) => `
                <button type="button" class="route-option" data-route-edge="${escapeHtml(edge.id)}">
                  ${escapeHtml(edgeDisplayLabel(edge))}
                  <code>→ ${escapeHtml(edge.to === "__end__" ? t("node.end") : edge.to)}</code>
                </button>`,
            )
            .join("")}`
        : "";

    if (!rehearsal.path.length) {
      refs.rehearsalTrail.innerHTML = `<li class="route-empty">${escapeHtml(t("rehearsal.emptyTrail"))}</li>`;
      return;
    }
    refs.rehearsalTrail.innerHTML = rehearsal.path
      .map((nodeId, index) => {
        const node = graph.nodes.find((item) => item.id === nodeId);
        const edgeId = rehearsal.edgeHistory[index - 1];
        const edge = edgeId ? graph.edges.find((item) => item.id === edgeId) : null;
        return `
          <li class="route-step ${index === rehearsal.path.length - 1 ? "current" : ""}">
            ${index > 0 ? `<span class="route-arrow" title="${escapeHtml(edge?.label || edge?.kind || "")}">→</span>` : ""}
            <button type="button" data-route-jump="${index}">${escapeHtml(displayNodeLabel(node, nodeId))}</button>
          </li>`;
      })
      .join("");
  }

  function renderHealthSummary() {
    const graph = currentGraph();
    const diagnostics = getGraphDiagnostics(graph);
    const errors = diagnostics.filter((item) => item.severity === "error").length;
    const warnings = diagnostics.filter((item) => item.severity === "warning").length;
    const notes = diagnostics.filter((item) => item.severity === "info").length;
    refs.healthPulse.className = `health-pulse ${errors ? "error" : warnings ? "warning" : ""}`;
    if (!graph) {
      refs.healthTitle.textContent = t("health.waitingTitle");
      refs.healthSubtitle.textContent = t("health.waitingSubtitle");
      return;
    }
    refs.healthTitle.textContent = errors
      ? countText(errors, "health.errorsOne", "health.errorsMany")
      : warnings
        ? countText(warnings, "health.warningsOne", "health.warningsMany")
        : t("health.defaultTitle");
    refs.healthSubtitle.textContent = notes
      ? countText(notes, "health.notesOne", "health.notesMany")
      : diagnostics.length
        ? t("health.clickForDetails")
        : t("health.noIssues");
  }

  function exportBaseName() {
    const graph = currentGraph();
    const doc = basename(state.analysis?.document?.path || "thread-atlas").replace(/\.[^.]+$/, "");
    const workflow = String(graph?.variable || "workflow").replace(/[^a-z0-9_-]+/gi, "-");
    return `${doc}-${workflow}`.replace(/-+/g, "-").replace(/^-|-$/g, "") || "thread-atlas";
  }

  function buildExportSvg() {
    const graph = currentGraph();
    const bounds = graphBounds();
    if (!graph || !bounds) throw new Error(t("export.emptyGraph"));
    const styles = getComputedStyle(document.documentElement);
    const color = (name) => styles.getPropertyValue(name).trim();
    const padX = 82;
    const padTop = 112;
    const padBottom = 78;
    const x = bounds.minX - padX;
    const y = bounds.minY - padTop;
    const width = bounds.width + padX * 2;
    const height = bounds.height + padTop + padBottom;
    const clone = refs.viewport.cloneNode(true);
    clone.removeAttribute("transform");
    for (const element of clone.querySelectorAll(".node-group")) {
      element.classList.remove(
        "selected",
        "dimmed",
        "match",
        "entering",
        "rehearsal-current",
        "lens-read",
        "lens-write",
      );
      element.removeAttribute("style");
    }
    for (const element of clone.querySelectorAll(".edge-group")) {
      element.classList.remove("dimmed", "visited", "lens", "related");
    }
    const inner = new XMLSerializer().serializeToString(clone);
    const fontUi = color("--ta-font-ui") || "sans-serif";
    const fontDisplay = color("--ta-font-display") || "serif";
    const fontMono = color("--ta-font-mono") || "monospace";
    const style = `
      .dot-grid { display:none }
      .node-card { fill:${color("--ta-panel-strong")}; stroke:${color("--ta-border")}; stroke-width:1.5; }
      .node-group[data-kind="entry"] .node-card { fill:${color("--ta-teal")}; stroke:${color("--ta-teal")}; }
      .node-group[data-kind="exit"] .node-card { fill:${color("--ta-rose")}; stroke:${color("--ta-rose")}; }
      .node-group[data-kind="missing"] .node-card { fill:${color("--ta-red-soft")}; stroke:${color("--ta-red")}; stroke-dasharray:5 4; }
      .node-group[data-kind="dynamic"] .node-card { stroke-dasharray:5 4; }
      .node-stripe { fill:${color("--ta-indigo")}; }
      .node-group[data-kind="router"] .node-stripe { fill:${color("--ta-amber")}; }
      .node-group[data-kind="tool"] .node-stripe { fill:${color("--ta-cyan")}; }
      .node-group[data-kind="dynamic"] .node-stripe { fill:${color("--ta-amber")}; opacity:.55; }
      .node-group[data-kind="missing"] .node-stripe { fill:${color("--ta-red")}; }
      .node-index-bg { fill:${color("--ta-panel-muted")}; stroke:${color("--ta-border")}; }
      .node-group[data-kind="entry"] .node-index-bg,.node-group[data-kind="exit"] .node-index-bg { fill:rgba(255,255,255,.16); stroke:rgba(255,255,255,.28); }
      .node-index-text { fill:${color("--ta-muted")}; font:700 9px ${fontMono}; }
      .node-group[data-kind="entry"] .node-index-text,.node-group[data-kind="exit"] .node-index-text { fill:#fff; }
      .node-label { fill:${color("--ta-ink")}; font:700 12.5px ${fontUi}; }
      .node-group[data-kind="entry"] .node-label,.node-group[data-kind="exit"] .node-label { fill:#fff; }
      .node-callable { fill:${color("--ta-muted")}; font:9.4px ${fontMono}; }
      .node-group[data-kind="entry"] .node-callable,.node-group[data-kind="exit"] .node-callable { fill:#fff; }
      .node-pill-bg { fill:${color("--ta-panel-muted")}; }
      .node-pill-text { fill:${color("--ta-muted")}; font:600 8.2px ${fontMono}; }
      .node-kind-glyph { fill:none; stroke:${color("--ta-ink-soft")}; stroke-width:1.5; stroke-linecap:round; stroke-linejoin:round; }
      .node-group[data-kind="router"] .node-kind-glyph { stroke:${color("--ta-amber")}; }
      .node-group[data-kind="tool"] .node-kind-glyph { stroke:${color("--ta-cyan")}; }
      .node-group[data-kind="dynamic"] .node-kind-glyph,.node-group[data-kind="missing"] .node-kind-glyph { stroke:${color("--ta-red")}; }
      .node-group[data-kind="entry"] .node-kind-glyph,.node-group[data-kind="exit"] .node-kind-glyph { stroke:#fff; }
      .edge-path { fill:none; stroke-width:1.8; stroke-linecap:round; }
      .edge-group[data-kind="direct"] .edge-path { stroke:${color("--ta-teal")}; marker-end:url(#arrowDirect); }
      .edge-group[data-kind="conditional"] .edge-path { stroke:${color("--ta-amber")}; stroke-dasharray:6 5; marker-end:url(#arrowConditional); }
      .edge-label-bg { fill:${color("--ta-panel-strong")}; stroke:${color("--ta-border")}; }
      .edge-label-text { fill:${color("--ta-ink-soft")}; font:600 9.5px ${fontMono}; }
      .arrow-direct { fill:${color("--ta-teal")}; }
      .arrow-conditional { fill:${color("--ta-amber")}; }
      .arrow-visited,.arrow-lens { display:none; }
    `;
    const heading = `${state.analysis?.document?.name || "LangGraph"} / ${graph.variable}`;
    const subtitle = t("export.subtitle", {
      kind: graph.kind,
      state: graph.state ? ` · ${graph.state}` : "",
      nodes: graph.nodes.filter((node) => !["entry", "exit"].includes(node.kind)).length,
      edges: graph.edges.length,
    });
    return `<svg xmlns="${SVG_NS}" width="${Math.ceil(width)}" height="${Math.ceil(height)}" viewBox="${x} ${y} ${width} ${height}">
      <style>${style}</style>
      <defs>
        <marker id="arrowDirect" viewBox="0 0 10 10" refX="8.6" refY="5" markerWidth="7" markerHeight="7" orient="auto-start-reverse"><path d="M1 1.5 8.8 5 1 8.5Z" fill="${color("--ta-teal")}"/></marker>
        <marker id="arrowConditional" viewBox="0 0 10 10" refX="8.6" refY="5" markerWidth="7" markerHeight="7" orient="auto-start-reverse"><path d="M1 1.5 8.8 5 1 8.5Z" fill="${color("--ta-amber")}"/></marker>
      </defs>
      <rect x="${x}" y="${y}" width="${width}" height="${height}" fill="${color("--ta-bg")}"/>
      <text x="${x + 30}" y="${y + 38}" fill="${color("--ta-ink")}" font-family="${fontDisplay}" font-size="24" font-weight="600">${escapeHtml(heading)}</text>
      <text x="${x + 30}" y="${y + 61}" fill="${color("--ta-muted")}" font-family="${fontMono}" font-size="11">${escapeHtml(subtitle)}</text>
      <g>${inner}</g>
    </svg>`;
  }

  async function saveBlob(name, data) {
    if (!window.openidea?.saveFile) {
      showToast(t("export.unsupportedSave"), "error");
      return null;
    }
    try {
      return await window.openidea.saveFile({ name, data });
    } catch (error) {
      showToast(t("export.saveFailed", { message: error.message || error }), "error");
      return null;
    }
  }

  async function exportSvg() {
    try {
      const svg = buildExportSvg();
      const path = await saveBlob(`${exportBaseName()}.svg`, svg);
      if (path) showToast(t("export.svgSaved"));
    } catch (error) {
      showToast(error.message || t("export.svgFailed"), "error");
    }
  }

  async function exportJson() {
    if (!state.analysis) return;
    const path = await saveBlob(
      `${exportBaseName()}.json`,
      JSON.stringify(state.analysis, null, 2),
    );
    if (path) showToast(t("export.jsonSaved"));
  }

  async function exportPng() {
    try {
      const svg = buildExportSvg();
      const parsed = new DOMParser().parseFromString(svg, "image/svg+xml");
      const root = parsed.documentElement;
      const originalWidth = Number(root.getAttribute("width")) || 1200;
      const originalHeight = Number(root.getAttribute("height")) || 800;
      const ratio = Math.min(2, 4096 / originalWidth, 4096 / originalHeight);
      const width = Math.max(1, Math.round(originalWidth * ratio));
      const height = Math.max(1, Math.round(originalHeight * ratio));
      root.setAttribute("width", String(width));
      root.setAttribute("height", String(height));
      const serialized = new XMLSerializer().serializeToString(root);
      const image = new Image();
      const ready = new Promise((resolve, reject) => {
        image.onload = resolve;
        image.onerror = () => reject(new Error(t("export.rasterFailed")));
      });
      image.src = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(serialized)}`;
      await ready;
      const canvas = document.createElement("canvas");
      canvas.width = width;
      canvas.height = height;
      const context = canvas.getContext("2d");
      context.drawImage(image, 0, 0, width, height);
      const blob = await new Promise((resolve) => canvas.toBlob(resolve, "image/png"));
      if (!blob) throw new Error(t("export.pngFailed"));
      const path = await saveBlob(`${exportBaseName()}.png`, blob);
      if (path) showToast(t("export.pngSaved"));
    } catch (error) {
      showToast(t("export.pngExportFailed", { message: error.message || error }), "error");
    }
  }

  async function runExport(format) {
    refs.exportMenu.hidden = true;
    refs.exportButton.setAttribute("aria-expanded", "false");
    if (format === "svg") return exportSvg();
    if (format === "json") return exportJson();
    if (format === "png") return exportPng();
  }

  function eventToWorld(clientX, clientY) {
    const rect = refs.graphSvg.getBoundingClientRect();
    return {
      x: (clientX - rect.left - state.viewport.x) / state.viewport.scale,
      y: (clientY - rect.top - state.viewport.y) / state.viewport.scale,
    };
  }

  function updateNodeElementPosition(nodeId) {
    const position = state.positions.get(nodeId);
    const element = refs.nodesLayer.querySelector(`.node-group[data-id="${CSS.escape(nodeId)}"]`);
    if (position && element) {
      element.setAttribute("transform", `translate(${position.x} ${position.y})`);
    }
  }

  function bindGraphPointerEvents() {
    refs.graphSvg.addEventListener("pointerdown", (event) => {
      if (event.button !== 0) return;
      if (!currentGraph()) return;
      const nodeElement = event.target.closest?.(".node-group");
      if (nodeElement) {
        const nodeId = nodeElement.dataset.id;
        const position = state.positions.get(nodeId);
        if (!position) return;
        state.drag = {
          pointerId: event.pointerId,
          nodeId,
          startX: event.clientX,
          startY: event.clientY,
          originalX: position.x,
          originalY: position.y,
          moved: false,
        };
        refs.graphSvg.classList.add("dragging-node");
      } else {
        state.pan = {
          pointerId: event.pointerId,
          startX: event.clientX,
          startY: event.clientY,
          originalX: state.viewport.x,
          originalY: state.viewport.y,
          moved: false,
        };
        refs.graphSvg.classList.add("panning");
      }
      refs.graphSvg.setPointerCapture?.(event.pointerId);
      event.preventDefault();
    });

    refs.graphSvg.addEventListener("pointermove", (event) => {
      if (state.drag && state.drag.pointerId === event.pointerId) {
        const drag = state.drag;
        const dxScreen = event.clientX - drag.startX;
        const dyScreen = event.clientY - drag.startY;
        if (!drag.moved && Math.hypot(dxScreen, dyScreen) > 3) drag.moved = true;
        if (drag.moved) {
          const position = state.positions.get(drag.nodeId);
          if (!position) return;
          position.x = drag.originalX + dxScreen / state.viewport.scale;
          position.y = drag.originalY + dyScreen / state.viewport.scale;
          updateNodeElementPosition(drag.nodeId);
          renderEdges();
          applyVisibilityClasses();
        }
        return;
      }
      if (state.pan && state.pan.pointerId === event.pointerId) {
        const pan = state.pan;
        const dx = event.clientX - pan.startX;
        const dy = event.clientY - pan.startY;
        if (!pan.moved && Math.hypot(dx, dy) > 3) pan.moved = true;
        state.viewport.x = pan.originalX + dx;
        state.viewport.y = pan.originalY + dy;
        updateViewportTransform();
      }
    });

    const endPointer = (event) => {
      if (state.drag && state.drag.pointerId === event.pointerId) {
        const drag = state.drag;
        if (drag.moved) {
          state.manualPositions.add(drag.nodeId);
        } else {
          selectNode(drag.nodeId, { center: false });
        }
        state.drag = null;
        refs.graphSvg.classList.remove("dragging-node");
      }
      if (state.pan && state.pan.pointerId === event.pointerId) {
        const pan = state.pan;
        if (!pan.moved) {
          clearSelection();
        }
        state.pan = null;
        refs.graphSvg.classList.remove("panning");
      }
      refs.graphSvg.releasePointerCapture?.(event.pointerId);
    };
    refs.graphSvg.addEventListener("pointerup", endPointer);
    refs.graphSvg.addEventListener("pointercancel", endPointer);
    refs.graphSvg.addEventListener("wheel", (event) => {
      if (!currentGraph()) return;
      event.preventDefault();
      const factor = Math.exp(-event.deltaY * 0.0014);
      zoomAt(factor, event.clientX, event.clientY);
    }, { passive: false });

    refs.graphSvg.addEventListener("keydown", (event) => {
      const nodeElement = event.target.closest?.(".node-group");
      if (nodeElement && (event.key === "Enter" || event.key === " ")) {
        event.preventDefault();
        selectNode(nodeElement.dataset.id, { center: true });
      }
    });

    refs.graphSvg.addEventListener("dblclick", (event) => {
      const nodeElement = event.target.closest?.(".node-group");
      if (!nodeElement) return;
      const graph = currentGraph();
      const node = graph?.nodes.find((item) => item.id === nodeElement.dataset.id);
      if (node?.subgraph?.graphId) {
        openSubgraph(node.subgraph.graphId);
        return;
      }
      if (node?.source) {
        postToHost({
          op: "reveal",
          path: node.source.path,
          line: node.source.line,
          column: node.source.column,
        });
      }
    });
  }

  function cycleTab(direction) {
    const tabs = ["focus", "state", "health", "review"];
    const current = tabs.indexOf(state.activeTab);
    const next = (current + direction + tabs.length) % tabs.length;
    setActiveTab(tabs[next], true);
  }

  function bindControls() {
    refs.graphSelect.addEventListener("change", () => {
      state.graphId = refs.graphSelect.value;
      if (state.pinned) {
        state.pinnedWorkflowId = currentGraph()?.workflowId || null;
        state.pinnedVariable = currentGraph()?.variable || null;
      }
      state.selectedNodeId = null;
      state.lensField = null;
      state.searchMatches = [];
      state.searchMatchIndex = 0;
      state.graphStack = [];
      state.pathExplorer = {
        start: "",
        end: "",
        routes: [],
        cycles: [],
        index: 0,
        nodes: new Set(),
        edges: new Set(),
      };
      syncGraphContext();
      attachGraph({ resetLayout: true, animate: true, fit: true });
    });
    refs.refreshButton.addEventListener("click", () => requestAnalyze("manual"));
    refs.pinButton.addEventListener("click", togglePinned);
    refs.catalogButton.addEventListener("click", () => {
      if (state.catalogOpen) closeCatalog();
      else openCatalog();
    });
    refs.catalogCloseButton.addEventListener("click", closeCatalog);
    refs.catalogRefreshButton.addEventListener("click", requestCatalog);
    refs.catalogSearchInput.addEventListener("input", () => {
      state.catalogQuery = refs.catalogSearchInput.value;
      renderCatalog();
    });
    refs.catalogResults.addEventListener("click", (event) => {
      const button = event.target.closest("[data-workflow-index]");
      if (button) openCatalogWorkflow(Number(button.dataset.workflowIndex));
    });
    refs.compareButton.addEventListener("click", compareOrSnapshot);
    refs.traceButton.addEventListener("click", () => {
      setActiveTab("review", false);
      refs.traceFileInput.value = "";
      refs.traceFileInput.click();
    });
    refs.searchInput.addEventListener("input", () => {
      state.searchMatchIndex = 0;
      runSearch();
    });
    refs.searchInput.addEventListener("keydown", (event) => {
      if (event.key === "Enter") {
        event.preventDefault();
        advanceSearch();
      } else if (event.key === "Escape") {
        event.preventDefault();
        clearSearch();
      }
    });
    refs.clearSearchButton.addEventListener("click", () => {
      clearSearch();
      refs.searchInput.focus();
    });
    refs.kindFilters.addEventListener("click", (event) => {
      const button = event.target.closest("[data-filter]");
      if (!button) return;
      state.kindFilter = button.dataset.filter;
      renderKindFilters();
      applyVisibilityClasses();
    });
    refs.layoutButton.addEventListener("click", () => {
      const graph = currentGraph();
      if (!graph) return;
      state.positions = computeLayout(graph);
      state.manualPositions.clear();
      renderGraph({ animate: true });
      fitGraph({ animate: true });
    });
    refs.fitButton.addEventListener("click", () => fitGraph({ animate: true }));
    refs.focusButton.addEventListener("click", () => {
      state.focusMode = !state.focusMode;
      refs.focusButton.setAttribute("aria-pressed", String(state.focusMode));
      if (state.focusMode && state.lensField) {
        state.lensField = null;
      }
      applyVisibilityClasses();
      renderInspector();
    });
    refs.zoomInButton.addEventListener("click", () => {
      const rect = refs.stage.getBoundingClientRect();
      zoomAt(1.18, rect.left + rect.width / 2, rect.top + rect.height / 2);
    });
    refs.zoomOutButton.addEventListener("click", () => {
      const rect = refs.stage.getBoundingClientRect();
      zoomAt(1 / 1.18, rect.left + rect.width / 2, rect.top + rect.height / 2);
    });
    refs.exportButton.addEventListener("click", (event) => {
      event.stopPropagation();
      const open = refs.exportMenu.hidden;
      refs.exportMenu.hidden = !open;
      refs.exportButton.setAttribute("aria-expanded", String(open));
    });
    refs.exportMenu.addEventListener("click", (event) => {
      const button = event.target.closest("[data-export]");
      if (button) runExport(button.dataset.export);
    });
    document.addEventListener("click", (event) => {
      if (!event.target.closest?.(".export-wrap")) {
        refs.exportMenu.hidden = true;
        refs.exportButton.setAttribute("aria-expanded", "false");
      }
      if (
        state.catalogOpen &&
        !event.target.closest?.("#catalogPanel") &&
        !event.target.closest?.("#catalogButton")
      ) {
        closeCatalog();
      }
    });

    refs.tabFocus.addEventListener("click", () => setActiveTab("focus", false));
    refs.tabState.addEventListener("click", () => setActiveTab("state", false));
    refs.tabHealth.addEventListener("click", () => setActiveTab("health", false));
    refs.tabReview.addEventListener("click", () => setActiveTab("review", false));
    refs.healthButton.addEventListener("click", () => setActiveTab("health", false));
    refs.languageSwitch.addEventListener("click", (event) => {
      const button = event.target.closest("[data-locale]");
      if (button) chooseLocale(button.dataset.locale);
    });
    refs.tabFocus.parentElement.addEventListener("keydown", (event) => {
      if (event.key === "ArrowRight") {
        event.preventDefault();
        cycleTab(1);
      } else if (event.key === "ArrowLeft") {
        event.preventDefault();
        cycleTab(-1);
      }
    });

    refs.focusPanel.addEventListener("click", handleInspectorClick);
    refs.statePanel.addEventListener("click", handleInspectorClick);
    refs.healthPanel.addEventListener("click", handleInspectorClick);
    refs.focusPanel.addEventListener("change", (event) => {
      if (event.target.matches("[data-path-start]")) {
        state.pathExplorer.start = event.target.value;
        state.pathExplorer.searched = false;
        state.pathExplorer.routes = [];
        state.pathExplorer.nodes = new Set();
        state.pathExplorer.edges = new Set();
      }
      if (event.target.matches("[data-path-end]")) {
        state.pathExplorer.end = event.target.value;
        state.pathExplorer.searched = false;
        state.pathExplorer.routes = [];
        state.pathExplorer.nodes = new Set();
        state.pathExplorer.edges = new Set();
      }
    });
    refs.reviewPanel.addEventListener("click", handleReviewClick);
    refs.analysisFileInput.addEventListener("change", handleAnalysisFile);
    refs.traceFileInput.addEventListener("change", handleTraceFile);

    refs.rehearsalStepButton.addEventListener("click", stepRehearsal);
    refs.rehearsalBackButton.addEventListener("click", backRehearsal);
    refs.rehearsalResetButton.addEventListener("click", () => resetRehearsal());
    refs.rehearsalOptions.addEventListener("click", (event) => {
      const button = event.target.closest("[data-route-edge]");
      if (!button) return;
      const edge = currentGraph()?.edges.find((item) => item.id === button.dataset.routeEdge);
      if (edge) moveRehearsal(edge);
    });
    refs.rehearsalTrail.addEventListener("click", (event) => {
      const button = event.target.closest("[data-route-jump]");
      if (button) jumpRehearsal(Number(button.dataset.routeJump));
    });

    document.addEventListener("keydown", (event) => {
      const modifier = event.metaKey || event.ctrlKey;
      if (modifier && event.key.toLowerCase() === "f") {
        event.preventDefault();
        refs.searchInput.focus();
        refs.searchInput.select();
        return;
      }
      if (event.key === "Escape") {
        if (state.catalogOpen) {
          closeCatalog();
          refs.catalogButton.focus();
        } else if (!refs.exportMenu.hidden) {
          refs.exportMenu.hidden = true;
          refs.exportButton.setAttribute("aria-expanded", "false");
        } else if (refs.searchInput.value) {
          clearSearch();
        } else {
          clearSelection();
        }
      }
    });

    let resizeTimer = 0;
    const onResize = () => {
      window.clearTimeout(resizeTimer);
      resizeTimer = window.setTimeout(() => {
        if (currentGraph() && state.positions.size) {
          fitGraph({ animate: false });
        }
      }, 110);
    };
    window.addEventListener("resize", onResize);
    if (window.ResizeObserver) {
      new ResizeObserver(onResize).observe(refs.stage);
    }
  }

  function handleInspectorClick(event) {
    const subgraphButton = event.target.closest("[data-open-subgraph]");
    if (subgraphButton) {
      openSubgraph(subgraphButton.dataset.openSubgraph);
      return;
    }
    if (event.target.closest("[data-back-graph]")) {
      returnToParentGraph();
      return;
    }
    if (event.target.closest("[data-find-paths]")) {
      findExplorerPaths();
      return;
    }
    const pathRoute = event.target.closest("[data-path-route]");
    if (pathRoute) {
      const index = Number(pathRoute.dataset.pathRoute);
      state.pathExplorer.index = index;
      showPathRoute(state.pathExplorer.routes[index]);
      return;
    }
    const cycleRoute = event.target.closest("[data-cycle-route]");
    if (cycleRoute) {
      const route = state.pathExplorer.cycles[Number(cycleRoute.dataset.cycleRoute)];
      showPathRoute(route);
      return;
    }
    const reveal = event.target.closest("[data-reveal-path]");
    if (reveal) {
      postToHost({
        op: "reveal",
        path: reveal.dataset.revealPath,
        line: Number(reveal.dataset.revealLine || 0),
        column: Number(reveal.dataset.revealColumn || 0),
      });
      showToast(t("toast.revealLocated"));
      return;
    }
    const diagnostic = event.target.closest("[data-diagnostic-node]");
    if (diagnostic) {
      selectNode(diagnostic.dataset.diagnosticNode, { tab: "focus", center: true });
      return;
    }
    const nodeButton = event.target.closest("[data-select-node]");
    if (nodeButton) {
      selectNode(nodeButton.dataset.selectNode, { center: true });
      return;
    }
    const lensButton = event.target.closest("[data-lens-field]");
    if (lensButton) {
      setLens(lensButton.dataset.lensField);
      return;
    }
    if (event.target.closest("[data-clear-lens]")) {
      setLens(state.lensField);
    }
  }

  function handleReviewClick(event) {
    if (event.target.closest("[data-capture-snapshot]")) {
      captureSnapshot();
      return;
    }
    if (event.target.closest("[data-clear-baseline]")) {
      clearSnapshot();
      return;
    }
    if (event.target.closest("[data-load-baseline]")) {
      refs.analysisFileInput.value = "";
      refs.analysisFileInput.click();
      return;
    }
    if (event.target.closest("[data-import-trace]")) {
      refs.traceFileInput.value = "";
      refs.traceFileInput.click();
      return;
    }
    if (event.target.closest("[data-clear-trace]")) {
      state.trace = null;
      state.traceFileName = "";
      applyVisibilityClasses();
      renderReviewPanel();
      showToast(t("review.traceCleared"));
    }
  }

  async function handleAnalysisFile() {
    const file = refs.analysisFileInput.files?.[0];
    if (!file) return;
    try {
      const parsed = JSON.parse(await file.text());
      if (!Array.isArray(parsed?.graphs)) {
        throw new Error(t("review.invalidAnalysis"));
      }
      state.baseline = {
        analysis: parsed,
        capturedAt: Date.now(),
        label: file.name,
      };
      state.comparison = compareAnalyses(parsed, state.analysis, currentGraph());
      renderReviewPanel();
      renderHeader();
      showToast(t("review.baselineLoaded"));
    } catch (error) {
      showToast(t("review.importFailed", { message: error.message || error }), "error");
    } finally {
      refs.analysisFileInput.value = "";
    }
  }

  async function handleTraceFile() {
    const file = refs.traceFileInput.files?.[0];
    const graph = currentGraph();
    if (!file || !graph) return;
    try {
      const payload = parseTraceText(await file.text());
      const trace = buildTraceOverlay(payload, file.name, graph);
      if (!trace.totalSteps) {
        throw new Error(t("review.noTraceSteps"));
      }
      state.trace = trace;
      state.traceFileName = file.name;
      applyVisibilityClasses();
      renderReviewPanel();
      setActiveTab("review", false);
      showToast(
        t("review.traceLoaded", {
          matched: trace.matchedSteps,
          total: trace.totalSteps,
        }),
      );
    } catch (error) {
      showToast(t("review.importFailed", { message: error.message || error }), "error");
    } finally {
      refs.traceFileInput.value = "";
    }
  }

  function initialize() {
    try {
      const saved = JSON.parse(
        window.localStorage.getItem("threadAtlas.recentWorkflows") || "[]",
      );
      if (Array.isArray(saved)) {
        state.recentWorkflows = saved
          .filter(
            (item) =>
              item &&
              typeof item.workflowId === "string" &&
              typeof item.path === "string" &&
              typeof item.variable === "string",
          )
          .slice(0, 8);
      }
    } catch {
      state.recentWorkflows = [];
    }
    bindGraphPointerEvents();
    bindControls();
    applyStaticTranslations();
    renderInspector();
    renderRehearsal();
    renderHealthSummary();
    refs.searchHint.textContent = /Mac|iPhone|iPad/.test(navigator.platform) ? "⌘F" : "Ctrl F";
    if (window.openidea?.onMessage) {
      window.openidea.onMessage(handleBackendMessage);
    }
    window.__threadAtlas = {
      acceptAnalysis,
      acceptCatalog,
      showAnalysisError,
      requestAnalyze,
      selectNode,
      setLens,
      runExport,
      stepRehearsal,
      moveRehearsal,
      resetRehearsal,
      setActiveTab,
      fitGraph,
      chooseLocale,
      captureSnapshot,
      compareOrSnapshot,
      openCatalog,
      openSubgraph,
      renderReviewPanel,
      state,
    };
    requestAnalyze("initial");
    window.setInterval(() => {
      if (!state.pendingRequestId) {
        requestAnalyze("poll", { silent: true, skipIfPending: true });
      }
    }, 900);
    window.addEventListener("focus", () => {
      if (document.visibilityState !== "hidden") {
        requestAnalyze("focus", { silent: Boolean(state.analysis), skipIfPending: true });
      }
    });
    document.addEventListener("visibilitychange", () => {
      if (document.visibilityState === "visible") {
        requestAnalyze("visible", { silent: Boolean(state.analysis), skipIfPending: true });
      }
    });
  }

  initialize();
})();
