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
  const DIAGNOSTIC_LABEL_KEYS = {
    unreachable_branch: "diagnostic.unreachableBranch",
    unreachable_node: "diagnostic.unreachableNode",
    dead_end: "diagnostic.deadEnd",
    cannot_reach_end: "diagnostic.cannotReachEnd",
    unknown_target: "diagnostic.unknownTarget",
    state_write_unknown: "diagnostic.stateWriteUnknown",
    external_callable: "diagnostic.externalCallable",
    dynamic_branch: "diagnostic.dynamicBranch",
  };
  const DIAGNOSTIC_REASON_KEYS = {
    unreachable_branch: "diagnostic.unreachableBranchReason",
    unreachable_node: "diagnostic.unreachableNodeReason",
    dead_end: "diagnostic.deadEndReason",
    cannot_reach_end: "diagnostic.cannotReachEndReason",
    unknown_target: "diagnostic.unknownTargetReason",
    state_write_unknown: "diagnostic.stateWriteUnknownReason",
    external_callable: "diagnostic.externalCallableReason",
    dynamic_branch: "diagnostic.dynamicBranchReason",
  };
  const ISSUE_SEVERITIES = new Set(["error", "warning"]);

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
    layoutMeta: null,
    edgeGeometries: new Map(),
    contentBounds: null,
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

  function baseNodeSize(node) {
    return node.kind === "entry" || node.kind === "exit"
      ? { w: 132, h: 54 }
      : node.kind === "dynamic" || node.kind === "missing"
        ? { w: 180, h: 66 }
        : { w: 198, h: 78 };
  }

  function getGraphDiagnostics(graph = currentGraph()) {
    if (!graph || !state.analysis) return [];
    const severityRank = { error: 0, warning: 1, info: 2 };
    return state.analysis.diagnostics
      .filter((item) => item.graphId === graph.id || !item.graphId)
      .slice()
      .sort((a, b) => (severityRank[a.severity] ?? 9) - (severityRank[b.severity] ?? 9));
  }

  function diagnosticLabel(item) {
    const key = DIAGNOSTIC_LABEL_KEYS[item?.code];
    return key ? t(key) : String(item?.code || "").replaceAll("_", " ");
  }

  function diagnosticReason(item) {
    const key = DIAGNOSTIC_REASON_KEYS[item?.code];
    return key ? t(key) : String(item?.message || item?.code || "");
  }

  function nodeDiagnosticMap(graph, { includeInfo = false } = {}) {
    const result = new Map((graph?.nodes || []).map((node) => [node.id, []]));
    if (!graph) return result;
    const edges = new Map((graph.edges || []).map((edge) => [edge.id, edge]));
    for (const item of getGraphDiagnostics(graph)) {
      if (!includeInfo && !ISSUE_SEVERITIES.has(item.severity)) continue;
      const nodeIds = new Set();
      if (item.nodeId) nodeIds.add(item.nodeId);
      for (const nodeId of item.relatedNodeIds || []) nodeIds.add(nodeId);
      if (!nodeIds.size && item.edgeId) {
        const edge = edges.get(item.edgeId);
        if (edge?.from) nodeIds.add(edge.from);
      }
      for (const nodeId of nodeIds) {
        if (result.has(nodeId)) result.get(nodeId).push(item);
      }
    }
    return result;
  }

  function displayWidthUnits(value) {
    let units = 0;
    for (const character of String(value ?? "")) {
      if (/\s/.test(character)) {
        units += 0.34;
      } else if (
        /[\u2e80-\u9fff\u3000-\u303f\uac00-\ud7af\uf900-\ufaff\uff00-\uffef]/.test(
          character,
        )
      ) {
        units += 1;
      } else if (/[A-Z0-9]/.test(character)) {
        units += 0.62;
      } else {
        units += 0.52;
      }
    }
    return units;
  }

  function fitSvgText(value, maxUnits) {
    const text = String(value ?? "").replace(/\s+/g, " ").trim();
    if (!text || maxUnits < 1.5) return "";
    if (displayWidthUnits(text) <= maxUnits) return text;
    const limit = Math.max(0.5, maxUnits - 0.72);
    let result = "";
    let units = 0;
    for (const character of text) {
      const nextUnits = displayWidthUnits(character);
      if (units + nextUnits > limit) break;
      result += character;
      units += nextUnits;
    }
    return `${result.trimEnd()}…`;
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

  // Break cycles deterministically by SCC and entry distance so layout and
  // routing always agree on which direction an edge should flow.
  function findBackEdges(graph) {
    const ids = graph.nodes.map((node) => node.id);
    const nodeOrder = new Map(ids.map((id, index) => [id, index]));
    const adjacency = new Map(ids.map((id) => [id, []]));
    for (const edge of graph.edges) {
      if (!adjacency.has(edge.from) || !adjacency.has(edge.to)) continue;
      if (edge.from !== edge.to) adjacency.get(edge.from).push(edge.to);
    }

    let nextIndex = 0;
    let componentCount = 0;
    const indices = new Map();
    const lowLink = new Map();
    const stack = [];
    const onStack = new Set();
    const component = new Map();
    const strongConnect = (id) => {
      indices.set(id, nextIndex);
      lowLink.set(id, nextIndex);
      nextIndex += 1;
      stack.push(id);
      onStack.add(id);
      for (const target of adjacency.get(id) || []) {
        if (!indices.has(target)) {
          strongConnect(target);
          lowLink.set(id, Math.min(lowLink.get(id), lowLink.get(target)));
        } else if (onStack.has(target)) {
          lowLink.set(id, Math.min(lowLink.get(id), indices.get(target)));
        }
      }
      if (lowLink.get(id) === indices.get(id)) {
        while (stack.length) {
          const member = stack.pop();
          onStack.delete(member);
          component.set(member, componentCount);
          if (member === id) break;
        }
        componentCount += 1;
      }
    };
    for (const id of ids) {
      if (!indices.has(id)) strongConnect(id);
    }

    const depth = new Map();
    const queue = [];
    for (const node of graph.nodes) {
      if (node.kind === "entry") {
        depth.set(node.id, 0);
        queue.push(node.id);
      }
    }
    if (!queue.length) {
      const indegree = new Map(ids.map((id) => [id, 0]));
      for (const edge of graph.edges) {
        if (edge.from !== edge.to && indegree.has(edge.to)) {
          indegree.set(edge.to, (indegree.get(edge.to) || 0) + 1);
        }
      }
      for (const id of ids) {
        if ((indegree.get(id) || 0) === 0) {
          depth.set(id, 0);
          queue.push(id);
        }
      }
    }
    if (!queue.length && ids.length) {
      depth.set(ids[0], 0);
      queue.push(ids[0]);
    }
    while (queue.length) {
      const id = queue.shift();
      const nextDepth = (depth.get(id) || 0) + 1;
      for (const target of adjacency.get(id) || []) {
        if (!depth.has(target)) {
          depth.set(target, nextDepth);
          queue.push(target);
        }
      }
    }

    const componentMembers = new Map();
    for (const id of ids) {
      const comp = component.get(id);
      if (!componentMembers.has(comp)) componentMembers.set(comp, []);
      componentMembers.get(comp).push(id);
    }
    const orderInComponent = new Map();
    for (const members of componentMembers.values()) {
      members.sort((left, right) => {
        const leftDepth = depth.has(left) ? depth.get(left) : Number.POSITIVE_INFINITY;
        const rightDepth = depth.has(right) ? depth.get(right) : Number.POSITIVE_INFINITY;
        return leftDepth - rightDepth || nodeOrder.get(left) - nodeOrder.get(right);
      });
      members.forEach((id, index) => orderInComponent.set(id, index));
    }

    const back = new Set();
    for (const edge of graph.edges) {
      if (edge.from === edge.to) {
        back.add(edge.id);
        continue;
      }
      const fromComponent = component.get(edge.from);
      const toComponent = component.get(edge.to);
      if (fromComponent === undefined || toComponent === undefined) continue;
      if (
        fromComponent === toComponent &&
        (orderInComponent.get(edge.to) ?? 0) <=
          (orderInComponent.get(edge.from) ?? 0)
      ) {
        back.add(edge.id);
      }
    }
    return back;
  }

  function medianCoordinate(values) {
    if (!values.length) return null;
    const sorted = [...values].sort((a, b) => a - b);
    const middle = Math.floor(sorted.length / 2);
    return sorted.length % 2
      ? sorted[middle]
      : (sorted[middle - 1] + sorted[middle]) / 2;
  }

  function averageIndex(values, lookup, fallback) {
    const positions = values
      .map((id) => lookup.get(id))
      .filter((value) => Number.isFinite(value));
    if (!positions.length) return fallback;
    return positions.reduce((sum, value) => sum + value, 0) / positions.length;
  }

  // Pool-adjacent-violators projection keeps the layer order while packing
  // nodes as close as possible to their preferred centers.
  function projectLayerCenters(layerIds, desired, sizeById, gap) {
    const offsets = [];
    let offset = 0;
    for (let index = 0; index < layerIds.length; index += 1) {
      if (index > 0) {
        offset +=
          sizeById.get(layerIds[index - 1]) / 2 +
          gap +
          sizeById.get(layerIds[index]) / 2;
      }
      offsets.push(offset);
    }
    const blocks = [];
    layerIds.forEach((id, index) => {
      const target = desired.get(id) - offsets[index];
      blocks.push({
        start: index,
        end: index,
        weight: 1,
        sum: target,
        mean: target,
      });
      while (blocks.length >= 2) {
        const current = blocks[blocks.length - 1];
        const previous = blocks[blocks.length - 2];
        if (previous.mean <= current.mean) break;
        blocks.pop();
        blocks.pop();
        const weight = previous.weight + current.weight;
        const sum = previous.sum + current.sum;
        blocks.push({
          start: previous.start,
          end: current.end,
          weight,
          sum,
          mean: sum / weight,
        });
      }
    });
    const result = new Map();
    for (const block of blocks) {
      for (let index = block.start; index <= block.end; index += 1) {
        result.set(layerIds[index], block.mean + offsets[index]);
      }
    }
    return result;
  }

  function layeredNodeOrder(graph, forwardEdges) {
    const ids = graph.nodes.map((node) => node.id);
    const nodeOrder = new Map(ids.map((id, index) => [id, index]));
    const parents = new Map(ids.map((id) => [id, []]));
    const children = new Map(ids.map((id) => [id, []]));
    const indegree = new Map(ids.map((id) => [id, 0]));
    const outgoing = new Map(ids.map((id) => [id, []]));
    for (const edge of forwardEdges) {
      if (!indegree.has(edge.from) || !indegree.has(edge.to)) continue;
      indegree.set(edge.to, indegree.get(edge.to) + 1);
      outgoing.get(edge.from).push(edge.to);
      parents.get(edge.to).push(edge.from);
      children.get(edge.from).push(edge.to);
    }
    const queue = ids
      .filter((id) => indegree.get(id) === 0)
      .sort((a, b) => nodeOrder.get(a) - nodeOrder.get(b));
    const topo = [];
    const seen = new Set();
    while (queue.length) {
      const id = queue.shift();
      if (seen.has(id)) continue;
      seen.add(id);
      topo.push(id);
      for (const target of outgoing.get(id) || []) {
        const remaining = (indegree.get(target) || 0) - 1;
        indegree.set(target, remaining);
        if (remaining === 0) {
          queue.push(target);
          queue.sort((a, b) => nodeOrder.get(a) - nodeOrder.get(b));
        }
      }
    }
    for (const id of ids) {
      if (!seen.has(id)) topo.push(id);
    }

    const rawRank = new Map(ids.map((id) => [id, 0]));
    for (const id of topo) {
      const nextRank = (rawRank.get(id) || 0) + 1;
      for (const target of outgoing.get(id) || []) {
        if ((rawRank.get(target) || 0) < nextRank) rawRank.set(target, nextRank);
      }
    }
    const maxRank = Math.max(0, ...rawRank.values());
    const layers = Array.from({ length: maxRank + 1 }, () => []);
    for (const id of ids) {
      layers[rawRank.get(id) || 0].push(id);
    }
    const nonEmpty = layers.filter((layer) => layer.length);
    const layerOf = new Map();
    nonEmpty.forEach((layer, layerIndex) => {
      layer.sort((a, b) => nodeOrder.get(a) - nodeOrder.get(b));
      layer.forEach((id) => layerOf.set(id, layerIndex));
    });

    for (let layerIndex = 1; layerIndex < nonEmpty.length; layerIndex += 1) {
      const previous = new Map(
        nonEmpty[layerIndex - 1].map((id, index) => [id, index]),
      );
      nonEmpty[layerIndex].sort((a, b) => {
        const parentA = averageIndex(parents.get(a) || [], previous, Infinity);
        const parentB = averageIndex(parents.get(b) || [], previous, Infinity);
        return parentA - parentB || nodeOrder.get(a) - nodeOrder.get(b);
      });
    }

    for (let pass = 0; pass < 4; pass += 1) {
      if (pass % 2 === 0) {
        for (let layerIndex = 1; layerIndex < nonEmpty.length; layerIndex += 1) {
          const currentIndex = new Map(
            nonEmpty[layerIndex].map((id, index) => [id, index]),
          );
          const previous = new Map(
            nonEmpty[layerIndex - 1].map((id, index) => [id, index]),
          );
          nonEmpty[layerIndex].sort((a, b) => {
            const keyA = averageIndex(parents.get(a) || [], previous, currentIndex.get(a));
            const keyB = averageIndex(parents.get(b) || [], previous, currentIndex.get(b));
            return keyA - keyB || currentIndex.get(a) - currentIndex.get(b);
          });
        }
      } else {
        for (let layerIndex = nonEmpty.length - 2; layerIndex >= 0; layerIndex -= 1) {
          const currentIndex = new Map(
            nonEmpty[layerIndex].map((id, index) => [id, index]),
          );
          const next = new Map(
            nonEmpty[layerIndex + 1].map((id, index) => [id, index]),
          );
          nonEmpty[layerIndex].sort((a, b) => {
            const keyA = averageIndex(children.get(a) || [], next, currentIndex.get(a));
            const keyB = averageIndex(children.get(b) || [], next, currentIndex.get(b));
            return keyA - keyB || currentIndex.get(a) - currentIndex.get(b);
          });
        }
      }
    }

    return { layers: nonEmpty, layerOf, parents, children };
  }

  // Layered layout: rank forward edges, reduce crossings with barycenter
  // sweeps, then align nodes across adjacent layers.
  function computeLayout(graph) {
    const nodes = graph.nodes;
    if (!nodes.length) {
      state.layoutMeta = {
        direction: state.layoutDirection,
        ranks: new Map(),
        layers: [],
        nodeOrder: new Map(),
      };
      return new Map();
    }
    const nodeMap = new Map(nodes.map((node) => [node.id, node]));
    const nodeOrder = new Map(nodes.map((node, index) => [node.id, index]));
    const backEdges = findBackEdges(graph);
    const forwardEdges = graph.edges.filter(
      (edge) => edge.from !== edge.to && !backEdges.has(edge.id),
    );
    const { layers, layerOf, parents, children } = layeredNodeOrder(
      graph,
      forwardEdges,
    );

    const stageRect = refs.stage.getBoundingClientRect();
    const direction =
      layers.length <= 4 && stageRect.width >= 980 ? "horizontal" : "vertical";
    const vertical = direction === "vertical";
    const layerGap = vertical ? 54 : 84;
    const siblingGap = vertical ? 72 : 54;
    const crossSize = new Map(
      nodes.map((node) => {
        const size = baseNodeSize(node);
        return [node.id, vertical ? size.w : size.h];
      }),
    );

    const centers = new Map();
    for (const layerIds of layers) {
      const total =
        layerIds.reduce((sum, id) => sum + crossSize.get(id), 0) +
        siblingGap * Math.max(0, layerIds.length - 1);
      let cursor = -total / 2;
      for (const id of layerIds) {
        const size = crossSize.get(id);
        centers.set(id, cursor + size / 2);
        cursor += size + siblingGap;
      }
    }

    const layerNeighbors = (id, neighborMap, expectedLayer) => {
      const adjacent = (neighborMap.get(id) || []).filter(
        (neighborId) => layerOf.get(neighborId) === expectedLayer,
      );
      return adjacent.length ? adjacent : neighborMap.get(id) || [];
    };

    for (let iteration = 0; iteration < 6; iteration += 1) {
      for (let layerIndex = 1; layerIndex < layers.length; layerIndex += 1) {
        const desired = new Map();
        for (const id of layers[layerIndex]) {
          const neighbors = layerNeighbors(id, parents, layerIndex - 1);
          const median = medianCoordinate(
            neighbors.map((neighborId) => centers.get(neighborId)).filter(Number.isFinite),
          );
          desired.set(id, median ?? centers.get(id));
        }
        const projected = projectLayerCenters(
          layers[layerIndex],
          desired,
          crossSize,
          siblingGap,
        );
        for (const [id, value] of projected) centers.set(id, value);
      }
      for (let layerIndex = layers.length - 2; layerIndex >= 0; layerIndex -= 1) {
        const desired = new Map();
        for (const id of layers[layerIndex]) {
          const neighbors = layerNeighbors(id, children, layerIndex + 1);
          const median = medianCoordinate(
            neighbors.map((neighborId) => centers.get(neighborId)).filter(Number.isFinite),
          );
          desired.set(id, median ?? centers.get(id));
        }
        const projected = projectLayerCenters(
          layers[layerIndex],
          desired,
          crossSize,
          siblingGap,
        );
        for (const [id, value] of projected) centers.set(id, value);
      }
    }

    let minCenter = Infinity;
    let maxCenter = -Infinity;
    for (const value of centers.values()) {
      minCenter = Math.min(minCenter, value);
      maxCenter = Math.max(maxCenter, value);
    }
    const centerShift = -(minCenter + maxCenter) / 2;
    for (const [id, value] of centers) centers.set(id, value + centerShift);

    const positions = new Map();
    let mainCursor = 0;
    for (const layerIds of layers) {
      const sizes = layerIds.map((id) => baseNodeSize(nodeMap.get(id)));
      const layerMain = Math.max(
        ...sizes.map((size) => (vertical ? size.h : size.w)),
      );
      for (const id of layerIds) {
        const size = baseNodeSize(nodeMap.get(id));
        if (vertical) {
          positions.set(id, {
            x: centers.get(id) - size.w / 2,
            y: mainCursor + (layerMain - size.h) / 2,
            w: size.w,
            h: size.h,
          });
        } else {
          positions.set(id, {
            x: mainCursor + (layerMain - size.w) / 2,
            y: centers.get(id) - size.h / 2,
            w: size.w,
            h: size.h,
          });
        }
      }
      mainCursor += layerMain + layerGap;
    }

    let minX = Infinity;
    let minY = Infinity;
    for (const position of positions.values()) {
      minX = Math.min(minX, position.x);
      minY = Math.min(minY, position.y);
    }
    const offsetX = 86 - minX;
    const offsetY = 84 - minY;
    for (const position of positions.values()) {
      position.x += offsetX;
      position.y += offsetY;
    }

    const ranks = new Map();
    layers.forEach((layerIds, layerIndex) => {
      for (const id of layerIds) ranks.set(id, layerIndex);
    });
    state.layoutDirection = direction;
    state.layoutMeta = {
      direction,
      ranks,
      layers: layers.map((layerIds) => [...layerIds]),
      nodeOrder,
      layerGap,
      siblingGap,
    };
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
    const diagnosticKey = (analysis.diagnostics || [])
      .map(
        (item) =>
          `${item.severity}:${item.code}:${item.nodeId || ""}:${item.edgeId || ""}:${(item.relatedNodeIds || []).join(",")}`,
      )
      .join("|");
    const nextKey = `${analysis.document?.path || ""}#${analysis.document?.version ?? ""}#${analysis.graphs?.length ?? 0}#${diagnosticKey}#${state.locale}`;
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
    state.edgeGeometries = new Map();
    state.contentBounds = null;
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

  function nodeMetaItems(node, graph) {
    if (node.kind === "entry" || node.kind === "exit") return [];
    if (node.kind === "dynamic") {
      return [{ text: t("pill.runtimeTarget"), tone: "warning" }];
    }
    if (node.kind === "missing") {
      return [{ text: t("pill.notDeclared"), tone: "error" }];
    }
    const items = [];
    if (node.kind === "subgraph") {
      items.push({
        text: t("pill.subgraph", { name: node.subgraph?.variable || "" }),
        tone: "subgraph",
      });
    }
    if (node.kind === "router") {
      const targets = new Set(
        outgoingEdges(graph, node.id)
          .filter((edge) => edge.kind === "conditional")
          .map((edge) => edge.to),
      );
      items.push({
        text: countText(targets.size, "pill.branchOne", "pill.branchMany"),
        tone: "branch",
      });
    }
    if (node.reads?.length) {
      items.push({ text: t("pill.read", { count: node.reads.length }), tone: "read" });
    }
    if (node.writes?.length) {
      items.push({ text: t("pill.write", { count: node.writes.length }), tone: "write" });
    }
    return items.slice(0, 2);
  }

  function renderNode(node, nodePos, graph, sequence, animate, issues = []) {
    const { w, h } = nodePos;
    const isSynthetic = node.kind === "entry" || node.kind === "exit";
    const baseHeight = baseNodeSize(node).h;
    const isCompact = !isSynthetic && baseHeight < 72;
    const nodeLabel = displayNodeLabel(node, node.id);
    const primaryIssue = issues[0] || null;
    const issueSeverity = primaryIssue?.severity === "error" ? "error" : "warning";
    const issueSummary = primaryIssue
      ? `${diagnosticLabel(primaryIssue)} · ${diagnosticReason(primaryIssue)}`
      : "";
    const ariaLabel = `${kindLabel(node.kind)}: ${nodeLabel}${
      primaryIssue ? ` · ${t("node.issueAria", { label: issueSummary })}` : ""
    }`;
    const nodeAttributes = {
      class: "node-group",
      "data-id": node.id,
      "data-kind": node.kind,
      transform: `translate(${nodePos.x} ${nodePos.y})`,
      tabindex: "0",
      role: "button",
      "aria-label": ariaLabel,
    };
    if (primaryIssue) {
      nodeAttributes["data-issue"] = issueSeverity;
      nodeAttributes["data-issue-count"] = String(issues.length);
    }
    const group = createSvg("g", nodeAttributes);
    if (animate) {
      group.classList.add("entering");
      group.style.animationDelay = `${Math.min(sequence * 32, 420)}ms`;
    }
    const title = createSvg("title");
    title.textContent = [
      node.callable ? `${nodeLabel}\n${node.callable}` : nodeLabel,
      ...issues.map((item) => `${diagnosticLabel(item)}: ${item.message}`),
    ].join("\n");
    group.append(title);
    group.append(
      createSvg("rect", {
        class: "node-card",
        width: w,
        height: h,
        rx: isSynthetic ? 16 : 14,
      }),
    );
    group.append(
      createSvg("rect", {
        class: "node-stripe",
        x: 0,
        y: isSynthetic ? 10 : 11,
        width: 4,
        height: h - (isSynthetic ? 20 : 22),
        rx: 2,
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
    const titleY = isSynthetic ? baseHeight / 2 + 4.2 : isCompact ? 22 : 25;
    const indexX = isSynthetic ? 18 : 15;
    const indexText = createSvg("text", {
      class: "node-index-text",
      x: indexX,
      y: titleY - 0.8,
      "text-anchor": "middle",
    });
    indexText.textContent = badgeText;
    group.append(indexText);

    const labelX = isSynthetic ? 31 : 36;
    const labelMax = isSynthetic ? 11 : 19;
    const label = createSvg("text", {
      class: "node-label",
      x: labelX,
      y: titleY,
    });
    label.textContent = truncate(nodeLabel, labelMax);
    group.append(label);

    if (!isSynthetic) {
      const callable = createSvg("text", {
        class: "node-callable",
        x: labelX,
        y: isCompact ? 37 : 41,
      });
      callable.textContent = truncate(node.callable || node.id, 24);
      group.append(callable);
    }

    const glyph = nodeGlyph(node);
    glyph.setAttribute(
      "transform",
      `translate(${w - 26} ${isSynthetic ? (baseHeight - 16) / 2 : isCompact ? 4 : 7})`,
    );
    group.append(glyph);

    const dividerY = isCompact ? 45 : 49;
    const footerBaseline = isCompact ? 58.5 : 64.2;
    const metaItems = primaryIssue ? [] : nodeMetaItems(node, graph);
    const showDivider = Boolean(primaryIssue) || metaItems.length > 0;

    if (primaryIssue) {
      group.append(
        createSvg("path", {
          class: "node-issue-bg",
          d: [
            `M 1 ${dividerY + 0.6}`,
            `H ${w - 1}`,
            `V ${h - 14}`,
            `Q ${w - 1} ${h - 1} ${w - 14} ${h - 1}`,
            `H 14`,
            `Q 1 ${h - 1} 1 ${h - 14}`,
            "Z",
          ].join(" "),
        }),
      );
    }

    if (showDivider) {
      group.append(
        createSvg("line", {
          class: "node-divider",
          x1: 15,
          y1: dividerY,
          x2: w - 15,
          y2: dividerY,
        }),
      );
    }

    if (primaryIssue) {
      const iconX = 17.4;
      const iconY = footerBaseline - 3.2;
      group.append(
        createSvg("circle", {
          class: "node-issue-icon-ring",
          cx: iconX,
          cy: iconY,
          r: 5.2,
        }),
      );
      const mark = createSvg("text", {
        class: "node-issue-mark",
        x: iconX,
        y: footerBaseline,
        "text-anchor": "middle",
      });
      mark.textContent = "!";
      group.append(mark);

      const copyX = 28;
      const moreWidth = issues.length > 1 ? 21 : 0;
      const textRight = w - 12 - moreWidth;
      const availableUnits = Math.max(6, (textRight - copyX) / 8.15);
      const labelText = diagnosticLabel(primaryIssue);
      const reasonText = diagnosticReason(primaryIssue);
      const labelUnits = displayWidthUnits(labelText);
      const fittedLabel =
        labelUnits <= availableUnits - 3
          ? labelText
          : fitSvgText(labelText, availableUnits);
      const fittedReason =
        fittedLabel === labelText
          ? fitSvgText(reasonText, Math.max(0, availableUnits - labelUnits - 2.2))
          : "";
      const footerText = createSvg("text", {
        class: "node-issue-copy",
        x: copyX,
        y: footerBaseline,
      });
      const labelSpan = createSvg("tspan", { class: "node-issue-label" });
      labelSpan.textContent = fittedLabel;
      footerText.append(labelSpan);
      if (fittedReason) {
        const separatorSpan = createSvg("tspan", { class: "node-issue-separator" });
        separatorSpan.textContent = " · ";
        footerText.append(separatorSpan);
        const reasonSpan = createSvg("tspan", { class: "node-issue-reason" });
        reasonSpan.textContent = fittedReason;
        footerText.append(reasonSpan);
      }
      group.append(footerText);
      if (issues.length > 1) {
        const more = createSvg("text", {
          class: "node-issue-more",
          x: w - 14,
          y: footerBaseline,
          "text-anchor": "end",
        });
        more.textContent = `+${issues.length - 1}`;
        group.append(more);
      }
      return group;
    }

    let metaX = 16;
    for (const item of metaItems) {
      const itemUnits = displayWidthUnits(item.text);
      const itemWidth = 7.6 + itemUnits * 8.15;
      if (metaX + itemWidth > w - 14) break;
      group.append(
        createSvg("circle", {
          class: `node-meta-dot tone-${item.tone}`,
          cx: metaX + 2.2,
          cy: footerBaseline - 2.9,
          r: 2.1,
        }),
      );
      const itemText = createSvg("text", {
        class: "node-meta-text",
        x: metaX + 7.6,
        y: footerBaseline,
      });
      itemText.textContent = item.text;
      group.append(itemText);
      metaX += itemWidth + 11;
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

  function nodeSidePoint(position, side, fraction = 0.5) {
    if (side === "top") {
      return { x: position.x + position.w * fraction, y: position.y };
    }
    if (side === "bottom") {
      return { x: position.x + position.w * fraction, y: position.y + position.h };
    }
    if (side === "left") {
      return { x: position.x, y: position.y + position.h * fraction };
    }
    return { x: position.x + position.w, y: position.y + position.h * fraction };
  }

  function sideFractions(count) {
    if (count <= 1) return [0.5];
    const spread = count === 2 ? 0.18 : count === 3 ? 0.26 : 0.32;
    return Array.from(
      { length: count },
      (_, index) => 0.5 + (index / (count - 1) - 0.5) * spread * 2,
    );
  }

  function edgeLabelWidth(text) {
    let width = 0;
    for (const character of String(text || "")) {
      width += /[\u2e80-\u9fff\u3000-\u303f\uac00-\ud7af\uf900-\ufaff\uff00-\uffef]/.test(
        character,
      )
        ? 9.6
        : 5.75;
    }
    return Math.max(30, width + 18);
  }

  function svgNumber(value) {
    if (!Number.isFinite(value)) return "0";
    const rounded = Math.round(value * 100) / 100;
    return rounded === 0 ? "0" : String(rounded);
  }

  function roundedOrthogonalPath(points, radius = 13) {
    const clean = [];
    for (const point of points) {
      const previous = clean[clean.length - 1];
      if (!previous || Math.hypot(point.x - previous.x, point.y - previous.y) > 0.4) {
        clean.push(point);
      }
    }
    if (!clean.length) return "";
    if (clean.length <= 2) {
      return clean
        .map(
          (point, index) =>
            `${index ? "L" : "M"} ${svgNumber(point.x)} ${svgNumber(point.y)}`,
        )
        .join(" ");
    }
    const commands = [`M ${svgNumber(clean[0].x)} ${svgNumber(clean[0].y)}`];
    for (let index = 1; index < clean.length - 1; index += 1) {
      const previous = clean[index - 1];
      const corner = clean[index];
      const next = clean[index + 1];
      const incoming = Math.hypot(corner.x - previous.x, corner.y - previous.y);
      const outgoing = Math.hypot(next.x - corner.x, next.y - corner.y);
      const bend = Math.min(radius, incoming / 2, outgoing / 2);
      if (bend < 1) {
        commands.push(`L ${svgNumber(corner.x)} ${svgNumber(corner.y)}`);
        continue;
      }
      const before = {
        x: corner.x + ((previous.x - corner.x) / incoming) * bend,
        y: corner.y + ((previous.y - corner.y) / incoming) * bend,
      };
      const after = {
        x: corner.x + ((next.x - corner.x) / outgoing) * bend,
        y: corner.y + ((next.y - corner.y) / outgoing) * bend,
      };
      commands.push(`L ${svgNumber(before.x)} ${svgNumber(before.y)}`);
      commands.push(
        `Q ${svgNumber(corner.x)} ${svgNumber(corner.y)} ${svgNumber(after.x)} ${svgNumber(after.y)}`,
      );
    }
    const last = clean[clean.length - 1];
    commands.push(`L ${svgNumber(last.x)} ${svgNumber(last.y)}`);
    return commands.join(" ");
  }

  function cubicPoint(p0, p1, p2, p3, time) {
    const inverse = 1 - time;
    return {
      x:
        inverse ** 3 * p0.x +
        3 * inverse ** 2 * time * p1.x +
        3 * inverse * time ** 2 * p2.x +
        time ** 3 * p3.x,
      y:
        inverse ** 3 * p0.y +
        3 * inverse ** 2 * time * p1.y +
        3 * inverse * time ** 2 * p2.y +
        time ** 3 * p3.y,
    };
  }

  function polylineLabelCandidates(points, preferredSegments = []) {
    const segments = [];
    for (let index = 0; index < points.length - 1; index += 1) {
      const start = points[index];
      const end = points[index + 1];
      const length = Math.hypot(end.x - start.x, end.y - start.y);
      if (length >= 8) {
        segments.push({ start, end, length, index });
      }
    }
    segments.sort((left, right) => {
      const leftPreferred = preferredSegments.includes(left.index) ? 1 : 0;
      const rightPreferred = preferredSegments.includes(right.index) ? 1 : 0;
      return rightPreferred - leftPreferred || right.length - left.length;
    });
    const candidates = [];
    for (const segment of segments) {
      const fractions =
        segment.length > 120
          ? [0.5, 0.36, 0.64, 0.24, 0.76]
          : [0.5, 0.35, 0.65];
      for (const fraction of fractions) {
        candidates.push({
          x: segment.start.x + (segment.end.x - segment.start.x) * fraction,
          y: segment.start.y + (segment.end.y - segment.start.y) * fraction,
        });
      }
    }
    if (!candidates.length) candidates.push(points[0]);
    return candidates;
  }

  function rectsIntersect(left, right) {
    return (
      left.minX < right.maxX &&
      left.maxX > right.minX &&
      left.minY < right.maxY &&
      left.maxY > right.minY
    );
  }

  // Resolve ports and lanes for every edge together so converging routes and
  // labels are separated before they are rendered.
  function computeEdgeGeometries(graph) {
    const positions = state.positions;
    const result = new Map();
    if (!graph || !positions.size) {
      state.contentBounds = null;
      return result;
    }
    const layout = state.layoutMeta || {};
    const vertical = (layout.direction || state.layoutDirection) === "vertical";
    const backEdges = findBackEdges(graph);
    const nodeOrder =
      layout.nodeOrder ||
      new Map(graph.nodes.map((node, index) => [node.id, index]));
    let layers = layout.layers || [];
    if (!layers.length || layers.some((layer) => !layer?.length)) {
      layers = [graph.nodes.map((node) => node.id)];
    }
    const layerIndex = new Map();
    layers.forEach((ids, index) => {
      for (const id of ids) layerIndex.set(id, index);
    });

    let minX = Infinity;
    let minY = Infinity;
    let maxX = -Infinity;
    let maxY = -Infinity;
    for (const position of positions.values()) {
      minX = Math.min(minX, position.x);
      minY = Math.min(minY, position.y);
      maxX = Math.max(maxX, position.x + position.w);
      maxY = Math.max(maxY, position.y + position.h);
    }
    if (!Number.isFinite(minX)) {
      state.contentBounds = null;
      return result;
    }
    const crossCenter = (position) =>
      vertical ? position.x + position.w / 2 : position.y + position.h / 2;

    const layerMetrics = layers.map((ids) => {
      let minMain = Infinity;
      let maxMain = -Infinity;
      for (const id of ids) {
        const position = positions.get(id);
        if (!position) continue;
        minMain = Math.min(minMain, vertical ? position.y : position.x);
        maxMain = Math.max(
          maxMain,
          vertical ? position.y + position.h : position.x + position.w,
        );
      }
      return { minMain, maxMain };
    });

    const pairTotals = new Map();
    for (const edge of graph.edges) {
      const key = `${edge.from}|${edge.to}`;
      pairTotals.set(key, (pairTotals.get(key) || 0) + 1);
    }
    const seenPairs = new Map();
    const entries = [];
    graph.edges.forEach((edge, index) => {
      const source = positions.get(edge.from);
      const target = positions.get(edge.to);
      if (!source || !target) return;
      const pairKey = `${edge.from}|${edge.to}`;
      const pairOccurrence = seenPairs.get(pairKey) || 0;
      seenPairs.set(pairKey, pairOccurrence + 1);
      const entry = {
        edge,
        index,
        source,
        target,
        fromRank: layerIndex.get(edge.from) ?? 0,
        toRank: layerIndex.get(edge.to) ?? 0,
        pairOccurrence,
        pairCount: pairTotals.get(pairKey) || 1,
      };
      if (edge.from === edge.to) {
        entry.routeKind = "self";
      } else if (backEdges.has(edge.id) || entry.toRank <= entry.fromRank) {
        entry.routeKind = "back";
        entry.span = Math.max(1, Math.abs(entry.fromRank - entry.toRank));
      } else if (entry.toRank - entry.fromRank === 1) {
        entry.routeKind = "adjacent";
        entry.span = 1;
      } else {
        entry.routeKind = "long";
        entry.span = entry.toRank - entry.fromRank;
      }
      entries.push(entry);
    });

    const laneSides = vertical ? ["left", "right"] : ["top", "bottom"];
    const extremeCache = new Map();
    const isLayerExtreme = (nodeId, side) => {
      const cacheKey = `${nodeId}:${side}`;
      if (extremeCache.has(cacheKey)) return extremeCache.get(cacheKey);
      const ids = layers[layerIndex.get(nodeId)] || [nodeId];
      if (ids.length <= 1) {
        extremeCache.set(cacheKey, true);
        return true;
      }
      const values = ids
        .map((id) => positions.get(id))
        .filter(Boolean)
        .map(crossCenter);
      const own = crossCenter(positions.get(nodeId));
      const result =
        side === "left" || side === "top"
          ? own <= Math.min(...values) + 0.5
          : own >= Math.max(...values) - 0.5;
      extremeCache.set(cacheKey, result);
      return result;
    };
    const sideCost = (entry, side) => {
      const source = crossCenter(entry.source);
      const target = crossCenter(entry.target);
      const low = vertical ? minX : minY;
      const high = vertical ? maxX : maxY;
      return side === "left" || side === "top"
        ? source - low + (target - low)
        : high - source + (high - target);
    };

    const specials = [];
    for (const entry of entries) {
      if (entry.routeKind !== "long" && entry.routeKind !== "back") continue;
      const feasible = laneSides.filter(
        (side) => isLayerExtreme(entry.edge.from, side) && isLayerExtreme(entry.edge.to, side),
      );
      if (entry.routeKind === "back") {
        const preference = [laneSides[1], laneSides[0]];
        const chosen = preference.find((side) => feasible.includes(side));
        entry.routeMode = chosen ? "side" : "gutter";
        entry.laneSide = chosen || laneSides[1];
      } else {
        const options = feasible.length ? feasible : laneSides;
        options.sort(
          (left, right) =>
            sideCost(entry, left) - sideCost(entry, right) ||
            laneSides.indexOf(left) - laneSides.indexOf(right),
        );
        entry.laneSide = options[0];
        entry.routeMode = feasible.length ? "side" : "gutter";
      }
      specials.push(entry);
    }

    const sideLayouts = new Map();
    for (const side of laneSides) {
      const group = specials.filter((entry) => entry.laneSide === side);
      if (!group.length) {
        sideLayouts.set(side, { clearance: 38, count: 0, maxRank: -1, gap: 28 });
        continue;
      }
      const maxLabelWidth = Math.max(
        0,
        ...group.map((entry) => {
          const label = edgeLabelText(entry.edge);
          return label ? edgeLabelWidth(label) : 0;
        }),
      );
      const clearance = Math.max(38, maxLabelWidth / 2 + 14);
      group.sort((left, right) => left.span - right.span || left.index - right.index);
      group.forEach((entry, laneRank) => {
        entry.laneRank = laneRank;
        const distance = clearance + laneRank * 28;
        if (side === "left") entry.laneCoordinate = minX - distance;
        else if (side === "right") entry.laneCoordinate = maxX + distance;
        else if (side === "top") entry.laneCoordinate = minY - distance;
        else entry.laneCoordinate = maxY + distance;
      });
      sideLayouts.set(side, {
        clearance,
        count: group.length,
        maxRank: group.length - 1,
        gap: 28,
      });
    }

    const mainOut = vertical ? "bottom" : "right";
    const mainIn = vertical ? "top" : "left";
    const buckets = new Map();
    const addPort = (nodeId, side, entry, role) => {
      if (!buckets.has(nodeId)) buckets.set(nodeId, new Map());
      const sideMap = buckets.get(nodeId);
      if (!sideMap.has(side)) sideMap.set(side, []);
      const slot = { entry, role, side, fraction: 0.5 };
      sideMap.get(side).push(slot);
      if (role === "source") entry.sourceSlot = slot;
      else entry.targetSlot = slot;
    };
    for (const entry of entries) {
      if (entry.routeKind === "self") continue;
      if (entry.routeKind === "adjacent") {
        addPort(entry.edge.from, mainOut, entry, "source");
        addPort(entry.edge.to, mainIn, entry, "target");
      } else if (entry.routeMode === "side") {
        addPort(entry.edge.from, entry.laneSide, entry, "source");
        addPort(entry.edge.to, entry.laneSide, entry, "target");
      } else {
        addPort(entry.edge.from, mainOut, entry, "source");
        addPort(entry.edge.to, mainIn, entry, "target");
      }
    }

    const slotSortKey = (slot) => {
      const { entry, role, side } = slot;
      if (side === mainOut) {
        if (entry.routeMode === "gutter") {
          if (entry.routeKind === "back") {
            return [100000 + entry.laneRank, entry.index];
          }
          if (entry.laneSide === "left" || entry.laneSide === "top") {
            return [-100000 - entry.laneRank, entry.index];
          }
          return [100000 + entry.laneRank, entry.index];
        }
        return [
          crossCenter(role === "source" ? entry.target : entry.source),
          entry.index,
        ];
      }
      if (side === mainIn) {
        if (entry.routeMode === "gutter") {
          if (entry.routeKind === "back") {
            return [100000 + entry.laneRank, entry.index];
          }
          if (entry.laneSide === "left" || entry.laneSide === "top") {
            return [-100000 - entry.laneRank, entry.index];
          }
          return [100000 + entry.laneRank, entry.index];
        }
        return [
          crossCenter(role === "target" ? entry.source : entry.target),
          entry.index,
        ];
      }
      if (role === "source") {
        return entry.routeKind === "back"
          ? [-200000 + entry.laneRank, entry.index]
          : [-190000 - entry.laneRank, entry.index];
      }
      return entry.routeKind === "long"
        ? [-200000 + entry.laneRank, entry.index]
        : [-190000 - entry.laneRank, entry.index];
    };
    for (const sideMap of buckets.values()) {
      for (const slots of sideMap.values()) {
        slots.sort((left, right) => {
          const leftKey = slotSortKey(left);
          const rightKey = slotSortKey(right);
          return leftKey[0] - rightKey[0] || leftKey[1] - rightKey[1];
        });
        const fractions = sideFractions(slots.length);
        slots.forEach((slot, index) => {
          slot.fraction = fractions[index];
        });
      }
    }
    for (const entry of entries) {
      if (entry.routeKind === "self") continue;
      entry.sourcePort = nodeSidePoint(
        entry.source,
        entry.sourceSlot.side,
        entry.sourceSlot.fraction,
      );
      entry.targetPort = nodeSidePoint(
        entry.target,
        entry.targetSlot.side,
        entry.targetSlot.fraction,
      );
    }

    const selfCounts = new Map();
    for (const entry of entries) {
      if (entry.routeKind !== "self") continue;
      const count = selfCounts.get(entry.edge.from) || 0;
      entry.selfIndex = count;
      selfCounts.set(entry.edge.from, count + 1);
    }

    const gutterOffset = (entry, available) => {
      const sideLayout = sideLayouts.get(entry.laneSide);
      const maxRank = Math.max(0, sideLayout?.maxRank ?? entry.laneRank ?? 0);
      const base = 10;
      const span = Math.max(0, available - 8 - base);
      const spacing = maxRank > 0 ? Math.min(8, span / maxRank) : 0;
      return base + (maxRank - entry.laneRank) * spacing;
    };

    const geometries = [];
    for (const entry of entries) {
      const labelText = edgeLabelText(entry.edge);
      let path = "";
      let labelCandidates = [];
      let boundsPoints = [];
      let priority = 0;
      if (entry.routeKind === "self") {
        const source = entry.source;
        const reach = vertical
          ? 20 + entry.selfIndex * 10
          : 42 + entry.selfIndex * 12;
        const shoulderY = source.y + source.h * 0.34;
        const topY = source.y - 26 - entry.selfIndex * 12;
        const entryX = source.x + source.w * 0.74;
        const points = [
          { x: source.x + source.w, y: shoulderY },
          { x: source.x + source.w + reach, y: shoulderY },
          { x: source.x + source.w + reach, y: topY },
          { x: entryX, y: topY },
          { x: entryX, y: source.y },
        ];
        path = roundedOrthogonalPath(points, 11);
        labelCandidates = polylineLabelCandidates(points, [2, 1]);
        boundsPoints = points;
        priority = 3;
      } else if (entry.routeKind === "adjacent") {
        const start = entry.sourcePort;
        const end = entry.targetPort;
        let straight = false;
        if (vertical) {
          straight = Math.abs(start.x - end.x) < 1.2;
          if (straight) {
            path = `M ${svgNumber(start.x)} ${svgNumber(start.y)} L ${svgNumber(end.x)} ${svgNumber(end.y)}`;
            const fractions = [0.5, 0.36, 0.64, 0.24, 0.76, 0.15, 0.85];
            labelCandidates = fractions.map((fraction) => ({
              x: start.x + (end.x - start.x) * fraction,
              y: start.y + (end.y - start.y) * fraction,
            }));
            boundsPoints = [start, end];
          } else {
            const delta = end.y - start.y;
            const bend = Math.max(26, Math.abs(delta) * 0.5);
            const direction = delta >= 0 ? 1 : -1;
            const control1 = { x: start.x, y: start.y + direction * bend };
            const control2 = { x: end.x, y: end.y - direction * bend };
            path = [
              `M ${svgNumber(start.x)} ${svgNumber(start.y)}`,
              `C ${svgNumber(control1.x)} ${svgNumber(control1.y)}, ${svgNumber(control2.x)} ${svgNumber(control2.y)}, ${svgNumber(end.x)} ${svgNumber(end.y)}`,
            ].join(" ");
            const fractions =
              entry.pairCount > 1 && entry.pairOccurrence % 2 === 1
                ? [0.62, 0.5, 0.38, 0.72, 0.28, 0.82, 0.18]
                : [0.5, 0.38, 0.62, 0.28, 0.72, 0.2, 0.8];
            labelCandidates = fractions.map((fraction) =>
              cubicPoint(start, control1, control2, end, fraction),
            );
            boundsPoints = [start, control1, control2, end];
          }
        } else {
          straight = Math.abs(start.y - end.y) < 1.2;
          if (straight) {
            path = `M ${svgNumber(start.x)} ${svgNumber(start.y)} L ${svgNumber(end.x)} ${svgNumber(end.y)}`;
            const fractions = [0.5, 0.36, 0.64, 0.24, 0.76, 0.15, 0.85];
            labelCandidates = fractions.map((fraction) => ({
              x: start.x + (end.x - start.x) * fraction,
              y: start.y + (end.y - start.y) * fraction,
            }));
            boundsPoints = [start, end];
          } else {
            const delta = end.x - start.x;
            const bend = Math.max(26, Math.abs(delta) * 0.5);
            const direction = delta >= 0 ? 1 : -1;
            const control1 = { x: start.x + direction * bend, y: start.y };
            const control2 = { x: end.x - direction * bend, y: end.y };
            path = [
              `M ${svgNumber(start.x)} ${svgNumber(start.y)}`,
              `C ${svgNumber(control1.x)} ${svgNumber(control1.y)}, ${svgNumber(control2.x)} ${svgNumber(control2.y)}, ${svgNumber(end.x)} ${svgNumber(end.y)}`,
            ].join(" ");
            const fractions =
              entry.pairCount > 1 && entry.pairOccurrence % 2 === 1
                ? [0.62, 0.5, 0.38, 0.72, 0.28, 0.82, 0.18]
                : [0.5, 0.38, 0.62, 0.28, 0.72, 0.2, 0.8];
            labelCandidates = fractions.map((fraction) =>
              cubicPoint(start, control1, control2, end, fraction),
            );
            boundsPoints = [start, control1, control2, end];
          }
        }
        priority = 0;
      } else {
        const start = entry.sourcePort;
        const end = entry.targetPort;
        const lane = entry.laneCoordinate;
        let points;
        if (entry.routeMode === "side") {
          points = vertical
            ? [
                start,
                { x: lane, y: start.y },
                { x: lane, y: end.y },
                end,
              ]
            : [
                start,
                { x: start.x, y: lane },
                { x: end.x, y: lane },
                end,
              ];
          labelCandidates = polylineLabelCandidates(points, [1]);
          priority = entry.routeKind === "long" ? 1 : 2;
        } else {
          const sourceLayer = layerMetrics[entry.fromRank] || {
            minMain: start.y,
            maxMain: start.y,
          };
          const targetLayer = layerMetrics[entry.toRank] || {
            minMain: end.y,
            maxMain: end.y,
          };
          const nextLayer = layerMetrics[entry.fromRank + 1];
          const previousLayer = layerMetrics[entry.toRank - 1];
          const departureGap = nextLayer
            ? Math.max(24, nextLayer.minMain - sourceLayer.maxMain)
            : 30;
          const arrivalGap = previousLayer
            ? Math.max(24, targetLayer.minMain - previousLayer.maxMain)
            : 30;
          const departureMain =
            sourceLayer.maxMain + gutterOffset(entry, departureGap);
          const arrivalMain =
            targetLayer.minMain - gutterOffset(entry, arrivalGap);
          points = vertical
            ? [
                start,
                { x: start.x, y: departureMain },
                { x: lane, y: departureMain },
                { x: lane, y: arrivalMain },
                { x: end.x, y: arrivalMain },
                end,
              ]
            : [
                start,
                { x: departureMain, y: start.y },
                { x: departureMain, y: lane },
                { x: arrivalMain, y: lane },
                { x: arrivalMain, y: end.y },
                end,
              ];
          labelCandidates = polylineLabelCandidates(points, [2]);
          priority = entry.routeKind === "long" ? 1 : 2;
        }
        path = roundedOrthogonalPath(points, 13);
        boundsPoints = points;
      }
      const geometry = {
        edge: entry.edge,
        entry,
        path,
        labelText,
        labelCandidates,
        label: null,
        boundsPoints,
        priority,
      };
      geometries.push(geometry);
      result.set(entry.edge.id, geometry);
    }

    const occupied = [];
    for (const position of positions.values()) {
      occupied.push({
        minX: position.x - 5,
        minY: position.y - 5,
        maxX: position.x + position.w + 5,
        maxY: position.y + position.h + 5,
      });
    }
    const labelOrder = geometries
      .filter((geometry) => geometry.labelText)
      .sort((left, right) => left.priority - right.priority || left.entry.index - right.entry.index);
    for (const geometry of labelOrder) {
      const width = edgeLabelWidth(geometry.labelText);
      const height = 20;
      let chosen = geometry.labelCandidates[0] || { x: 0, y: 0 };
      for (const candidate of geometry.labelCandidates) {
        const bounds = {
          minX: candidate.x - width / 2 - 3,
          minY: candidate.y - height / 2 - 3,
          maxX: candidate.x + width / 2 + 3,
          maxY: candidate.y + height / 2 + 3,
        };
        if (!occupied.some((rect) => rectsIntersect(bounds, rect))) {
          chosen = candidate;
          break;
        }
      }
      geometry.label = {
        x: chosen.x,
        y: chosen.y,
        width,
        height,
      };
      occupied.push({
        minX: chosen.x - width / 2 - 4,
        minY: chosen.y - height / 2 - 4,
        maxX: chosen.x + width / 2 + 4,
        maxY: chosen.y + height / 2 + 4,
      });
    }

    let contentMinX = minX;
    let contentMinY = minY;
    let contentMaxX = maxX;
    let contentMaxY = maxY;
    for (const geometry of geometries) {
      for (const point of geometry.boundsPoints) {
        contentMinX = Math.min(contentMinX, point.x);
        contentMinY = Math.min(contentMinY, point.y);
        contentMaxX = Math.max(contentMaxX, point.x);
        contentMaxY = Math.max(contentMaxY, point.y);
      }
      if (geometry.label) {
        contentMinX = Math.min(contentMinX, geometry.label.x - geometry.label.width / 2);
        contentMinY = Math.min(contentMinY, geometry.label.y - geometry.label.height / 2);
        contentMaxX = Math.max(contentMaxX, geometry.label.x + geometry.label.width / 2);
        contentMaxY = Math.max(contentMaxY, geometry.label.y + geometry.label.height / 2);
      }
    }
    state.contentBounds = {
      minX: contentMinX - 4,
      minY: contentMinY - 4,
      maxX: contentMaxX + 4,
      maxY: contentMaxY + 4,
      width: contentMaxX - contentMinX + 8,
      height: contentMaxY - contentMinY + 8,
    };
    state.edgeGeometries = result;
    return result;
  }

  function renderEdges() {
    const graph = currentGraph();
    if (!graph) return;
    refs.edgesLayer.innerHTML = "";
    const geometries = computeEdgeGeometries(graph);
    for (const edge of graph.edges) {
      const geometry = geometries.get(edge.id);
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
      if (geometry.label) {
        const { width, height, x, y } = geometry.label;
        const labelGroup = createSvg("g", {
          class: "edge-label",
          transform: `translate(${svgNumber(x - width / 2)} ${svgNumber(y - height / 2)})`,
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
        text.textContent = geometry.labelText;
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
    const nodeDiagnostics = nodeDiagnosticMap(graph);
    let sequence = 0;
    for (const node of graph.nodes) {
      const position = state.positions.get(node.id);
      if (!position) continue;
      const synthetic = node.kind === "entry" || node.kind === "exit";
      refs.nodesLayer.append(
        renderNode(
          node,
          position,
          graph,
          synthetic ? 0 : sequence,
          animate,
          nodeDiagnostics.get(node.id) || [],
        ),
      );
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
    if (state.contentBounds) return state.contentBounds;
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
    const paddingX = Math.max(28, Math.min(64, rect.width * 0.07));
    const paddingTop = 64;
    const paddingBottom = 56;
    const availableWidth = Math.max(100, rect.width - paddingX * 2);
    const availableHeight = Math.max(100, rect.height - paddingTop - paddingBottom);
    const scale = Math.min(
      1.25,
      Math.max(0.24, Math.min(availableWidth / bounds.width, availableHeight / bounds.height)),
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
    const nodeDiagnostics =
      nodeDiagnosticMap(graph, { includeInfo: true }).get(node.id) || [];
    const nodeDiagnosticItems = nodeDiagnostics
      .map(
        (item) => `
          <li class="diagnostic-item ${escapeHtml(item.severity)}">
            <div class="diagnostic-button">${diagnosticCopy(item)}</div>
          </li>`,
      )
      .join("");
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
      ${
        nodeDiagnosticItems
          ? `<section class="inspector-section node-diagnostic-section">
              <h3 class="section-label">${escapeHtml(t("node.checks"))} · ${nodeDiagnostics.length}</h3>
              <ul class="diagnostic-list">${nodeDiagnosticItems}</ul>
            </section>`
          : ""
      }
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
        const diagnosticNode = item.nodeId || item.relatedNodeIds?.[0] || null;
        const clickable = diagnosticNode || source;
        const attrs = diagnosticNode
          ? `data-diagnostic-node="${escapeHtml(diagnosticNode)}"`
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
      .node-card { fill:${color("--ta-panel-strong")}; stroke:${color("--ta-border")}; stroke-width:1.25; }
      .node-group[data-kind="entry"] .node-card { fill:${color("--ta-teal")}; stroke:${color("--ta-teal")}; }
      .node-group[data-kind="exit"] .node-card { fill:${color("--ta-rose")}; stroke:${color("--ta-rose")}; }
      .node-group[data-kind="missing"] .node-card { fill:${color("--ta-red-soft")}; stroke:${color("--ta-red")}; stroke-dasharray:5 4; }
      .node-group[data-kind="dynamic"] .node-card { stroke-dasharray:5 4; }
      .node-stripe { fill:${color("--ta-indigo")}; }
      .node-group[data-kind="router"] .node-stripe { fill:${color("--ta-amber")}; }
      .node-group[data-kind="tool"] .node-stripe { fill:${color("--ta-cyan")}; }
      .node-group[data-kind="dynamic"] .node-stripe { fill:${color("--ta-amber")}; opacity:.55; }
      .node-group[data-kind="missing"] .node-stripe { fill:${color("--ta-red")}; }
      .node-group[data-issue="warning"] .node-card { stroke:${color("--ta-amber")}; stroke-width:1.55; }
      .node-group[data-issue="error"] .node-card { stroke:${color("--ta-red")}; stroke-width:1.65; }
      .node-index-text { fill:${color("--ta-faint")}; font:700 9.2px ${fontMono}; letter-spacing:.03em; }
      .node-group[data-kind="entry"] .node-index-text,.node-group[data-kind="exit"] .node-index-text { fill:#fff; }
      .node-label { fill:${color("--ta-ink")}; font:700 13px ${fontUi}; letter-spacing:-.01em; }
      .node-group[data-kind="entry"] .node-label,.node-group[data-kind="exit"] .node-label { fill:#fff; }
      .node-callable { fill:${color("--ta-muted")}; font:9.2px ${fontMono}; }
      .node-group[data-kind="entry"] .node-callable,.node-group[data-kind="exit"] .node-callable { fill:#fff; }
      .node-divider { stroke:${color("--ta-border")}; stroke-width:1; opacity:.62; }
      .node-group[data-issue="warning"] .node-divider { stroke:${color("--ta-amber")}; opacity:.48; }
      .node-group[data-issue="error"] .node-divider { stroke:${color("--ta-red")}; opacity:.5; }
      .node-meta-dot { fill:${color("--ta-muted")}; }
      .node-meta-dot.tone-read { fill:${color("--ta-indigo")}; }
      .node-meta-dot.tone-write { fill:${color("--ta-teal")}; }
      .node-meta-dot.tone-branch { fill:${color("--ta-amber")}; }
      .node-meta-dot.tone-subgraph { fill:${color("--ta-cyan")}; }
      .node-meta-dot.tone-warning { fill:${color("--ta-amber")}; }
      .node-meta-dot.tone-error { fill:${color("--ta-red")}; }
      .node-meta-text { fill:${color("--ta-muted")}; font:600 8.35px ${fontUi}; }
      .node-issue-bg { fill:${color("--ta-amber")}; fill-opacity:.1; }
      .node-group[data-issue="error"] .node-issue-bg { fill:${color("--ta-red")}; fill-opacity:.1; }
      .node-issue-icon-ring { fill:${color("--ta-amber")}; fill-opacity:.14; stroke:${color("--ta-amber")}; stroke-width:1; }
      .node-group[data-issue="error"] .node-issue-icon-ring { fill:${color("--ta-red")}; stroke:${color("--ta-red")}; }
      .node-issue-mark { fill:${color("--ta-amber")}; font:800 8.5px ${fontUi}; }
      .node-group[data-issue="error"] .node-issue-mark { fill:${color("--ta-red")}; }
      .node-issue-copy { font-family:${fontUi}; }
      .node-issue-label { fill:${color("--ta-amber")}; font-size:9px; font-weight:700; }
      .node-group[data-issue="error"] .node-issue-label { fill:${color("--ta-red")}; }
      .node-issue-separator { fill:${color("--ta-faint")}; font-size:8.7px; font-weight:500; }
      .node-issue-reason { fill:${color("--ta-ink-soft")}; font-size:8.7px; font-weight:500; }
      .node-issue-more { fill:${color("--ta-amber")}; font:700 7.8px ${fontMono}; }
      .node-group[data-issue="error"] .node-issue-more { fill:${color("--ta-red")}; }
      .node-kind-glyph { fill:none; stroke:${color("--ta-ink-soft")}; stroke-width:1.5; stroke-linecap:round; stroke-linejoin:round; }
      .node-group[data-kind="router"] .node-kind-glyph { stroke:${color("--ta-amber")}; }
      .node-group[data-kind="tool"] .node-kind-glyph { stroke:${color("--ta-cyan")}; }
      .node-group[data-kind="dynamic"] .node-kind-glyph,.node-group[data-kind="missing"] .node-kind-glyph { stroke:${color("--ta-red")}; }
      .node-group[data-kind="entry"] .node-kind-glyph,.node-group[data-kind="exit"] .node-kind-glyph { stroke:#fff; }
      .edge-path { fill:none; stroke-width:1.8; stroke-linecap:round; stroke-linejoin:round; }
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
      <text x="${x + 30}" y="${y + 38}" fill="${color("--ta-ink")}" font-family="${escapeHtml(fontDisplay)}" font-size="24" font-weight="600">${escapeHtml(heading)}</text>
      <text x="${x + 30}" y="${y + 61}" fill="${color("--ta-muted")}" font-family="${escapeHtml(fontMono)}" font-size="11">${escapeHtml(subtitle)}</text>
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
