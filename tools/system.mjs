// Records what the functions of `@xyflow/system` return, for `crates/gpui-flow-core/tests/recorded.rs`.
//
//   node tools/system.mjs            write the case files
//   node tools/system.mjs --check    fail if recording again gives other files
//
// Needs the built reference in `.ref/xyflow`, see CLAUDE.md. The seed is fixed, so two runs write
// the same bytes.
import { readFileSync, readdirSync, writeFileSync, mkdirSync } from 'node:fs';
import { createRequire } from 'node:module';
import { pathToFileURL } from 'node:url';
import { reference } from './reference.mjs';

const xy = await import(pathToFileURL(`${reference()}/packages/system/dist/index.js`));

const folder = new URL('../crates/gpui-flow-core/tests/recorded/', import.meta.url);

// xyflow warns about missing parents and invalid calls, which the cases contain on purpose
console.warn = () => {};

/* ---------------------------------------------------------------- random values */

let state = 1;
const random = () => {
  // mulberry32
  state = (state + 0x6d2b79f5) | 0;
  let t = Math.imul(state ^ (state >>> 15), 1 | state);
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
};
const int = (min, max) => min + Math.floor(random() * (max - min + 1));
const chance = (probability) => random() < probability;
const pick = (...values) => values[int(0, values.length - 1)];
const maybe = (probability, make) => (chance(probability) ? make() : undefined);
const times = (count, make) => Array.from({ length: count }, (_, index) => make(index));
const shuffled = (items) => {
  const rest = [...items];
  return items.map(() => rest.splice(int(0, rest.length - 1), 1)[0]);
};

/** Whole numbers, halves (also negative ones, which `Math.round` rounds up) and fractions. */
const coord = (max = 500) =>
  pick(
    () => int(-max, max),
    () => int(-max, max) + 0.5,
    () => int(-max * 100, max * 100) / 100
  )();
const size = () => pick(0, 1, int(1, 300), int(1, 300), int(100, 30000) / 100);
const point = (max) => ({ x: coord(max), y: coord(max) });
const dimensions = () => ({ width: size(), height: size() });
const rect = () => ({ ...point(), ...dimensions() });
const zoom = () => pick(1, 0.5, 2, int(10, 400) / 100);
const transform = () => [coord(), coord(), zoom()];
const side = () => pick('left', 'top', 'right', 'bottom');
const origin = () => pick([0, 0], [0.5, 0.5], [1, 1], [random(), random()]);
const grid = () => pick([1, 1], [10, 10], [15, 20], [0.5, 2.5], [int(1, 40), int(1, 40)]);
const extent = () => {
  const { x, y } = point();
  return [
    [x, y],
    [x + int(-20, 600), y + int(-20, 600)],
  ];
};

/* ---------------------------------------------------------------- recording */

const areas = {};
let area;

/** Records `count` calls. `make` returns the arguments, `run` what the call gives. Without `run`,
 * the caller fills in the result. */
function record(fn, count, make, run) {
  for (let index = 0; index < count; index++) {
    const args = make(index);
    // the call gets its own copy, so that the recorded arguments are the ones before the call
    const result = run?.(structuredClone(args));
    JSON.stringify({ args, result }, (key, value) => {
      if (typeof value === 'number' && !Number.isFinite(value)) {
        throw new Error(`${fn}: ${key} is ${value}, which JSON can't hold: ${JSON.stringify(args)}`);
      }
      return value;
    });
    areas[area].push({ fn, args, result: result ?? null });
  }
}

/** Starts a file. Every area has its own seed, a new case in one doesn't change the others. */
function start(name, seed) {
  area = name;
  areas[name] = [];
  state = seed;
}

const errors = () => {
  const list = [];
  return { list, onError: (id, message) => list.push([id, message]) };
};

/* ---------------------------------------------------------------- geometry */

start('geometry', 1);

// the commands followed by the numbers, xyflow separates them in different ways
const path = ([path, labelX, labelY, offsetX, offsetY]) => ({
  path: [...path.match(/[A-Z]/g), ...path.match(/-?[\d.]+(?:e[-+]?\d+)?/g).map(Number)],
  label: [labelX, labelY, offsetX, offsetY],
});
const ends = () => {
  const source = point();
  // ends that are close to each other or share an axis take other branches
  const target = pick(
    () => point(),
    () => ({ x: source.x + coord(30), y: source.y + coord(30) }),
    () => ({ x: source.x, y: coord() }),
    () => ({ x: coord(), y: source.y })
  )();
  return { sourceX: source.x, sourceY: source.y, targetX: target.x, targetY: target.y };
};
const positions = () => ({ sourcePosition: side(), targetPosition: side() });

record('getStraightPath', 50, () => [ends()], ([params]) => path(xy.getStraightPath(params)));
record(
  'getBezierPath',
  300,
  () => [{ ...ends(), ...positions(), curvature: maybe(0.5, () => int(0, 100) / 100) }],
  ([params]) => path(xy.getBezierPath(params))
);
record(
  'getSmoothStepPath',
  1500,
  () => [
    {
      ...ends(),
      ...positions(),
      borderRadius: maybe(0.5, () => pick(0, 5, int(1, 60))),
      centerX: maybe(0.2, coord),
      centerY: maybe(0.2, coord),
      offset: maybe(0.5, () => pick(0, 20, int(0, 80))),
      stepPosition: maybe(0.4, () => pick(0, 1, int(0, 100) / 100)),
    },
  ],
  ([params]) => path(xy.getSmoothStepPath(params))
);
record('getBezierEdgeCenter', 30, () => [times(8, () => coord())], ([n]) =>
  xy.getBezierEdgeCenter({
    sourceX: n[0],
    sourceY: n[1],
    targetX: n[2],
    targetY: n[3],
    sourceControlX: n[4],
    sourceControlY: n[5],
    targetControlX: n[6],
    targetControlY: n[7],
  })
);
record('getEdgeCenter', 30, () => [ends()], ([params]) => xy.getEdgeCenter(params));

record('clamp', 30, () => [coord(), coord(), coord()], (args) => xy.clamp(...args));
record('clampPosition', 60, () => [point(), extent(), dimensions()], (args) => xy.clampPosition(...args));
record(
  'calcAutoPan',
  150,
  () => [{ x: int(-50, 450), y: int(-50, 350) }, { width: 400, height: 300 }, pick(15, int(1, 40)), pick(40, int(1, 80))],
  (args) => xy.calcAutoPan(...args)
);
record('getBoundsOfRects', 50, () => [rect(), rect()], (args) => xy.getBoundsOfRects(...args));
record('getBoundsOfBoxes', 20, () => times(2, () => xy.rectToBox(rect())), (args) => xy.getBoundsOfBoxes(...args));
record('rectToBox', 20, () => [rect()], (args) => xy.rectToBox(...args));
record('boxToRect', 20, () => [xy.rectToBox(rect())], (args) => xy.boxToRect(...args));
record(
  'getOverlappingArea',
  100,
  () => {
    const a = rect();
    return [a, pick(rect(), { ...rect(), x: a.x + int(-50, 50), y: a.y + int(-50, 50) })];
  },
  (args) => xy.getOverlappingArea(...args)
);
record(
  'isRectFullyOverlapped',
  40,
  () => {
    const a = rect();
    return [a.width * a.height + pick(-1, 0, 1), a];
  },
  (args) => xy.isRectFullyOverlapped(...args)
);
record('snapPosition', 200, () => [point(100), grid()], (args) => xy.snapPosition(...args));
record('pointToRendererPoint', 150, () => [point(), transform(), chance(0.5), grid()], (args) =>
  xy.pointToRendererPoint(...args)
);
record('rendererPointToPoint', 50, () => [point(), transform()], (args) => xy.rendererPointToPoint(...args));
record('oppositePosition', 4, (index) => [['left', 'top', 'right', 'bottom'][index]], ([p]) => xy.oppositePosition[p]);

const paddingValue = () => pick(int(0, 60), int(0, 600) / 10, `${int(0, 60)}px`, `${int(0, 400) / 10}px`, `${int(0, 30)}%`);
const padding = () =>
  pick(paddingValue, () => {
    const sides = {};
    for (const side of ['top', 'right', 'bottom', 'left', 'x', 'y']) {
      if (chance(0.4)) sides[side] = paddingValue();
    }
    return sides;
  })();
record(
  'getViewportForBounds',
  400,
  () => [rect(), int(1, 1500), int(1, 1000), pick(0.5, 0.1), pick(2, 1, 4), padding()],
  (args) => xy.getViewportForBounds(...args)
);

// the port returns the anchor and the part of the toolbar's size to move it back by
const numbers = (css) => css.match(/-?[\d.]+(?:e-?\d+)?/g).map(Number);
const placement = ([x, y, shiftX, shiftY]) => ({ anchor: { x, y }, shift: [shiftX / -100, shiftY / -100] });
const viewport = () => ({ x: coord(), y: coord(), zoom: zoom() });
record(
  'getNodeToolbarTransform',
  120,
  () => [rect(), viewport(), side(), int(0, 30), pick('start', 'center', 'end')],
  (args) => placement(numbers(xy.getNodeToolbarTransform(...args)))
);
record(
  'getEdgeToolbarTransform',
  40,
  () => [coord(), coord(), viewport(), pick('left', 'center', 'right'), pick('top', 'center', 'bottom')],
  ([x, y, viewport, alignX, alignY]) => {
    const css = numbers(xy.getEdgeToolbarTransform(x, y, viewport.zoom, alignX, alignY));
    // xyflow draws it inside the viewport, the port on top of the pane
    const anchor = xy.rendererPointToPoint({ x: css[0], y: css[1] }, [viewport.x, viewport.y, viewport.zoom]);
    return { anchor, shift: [css[3] / -100, css[4] / -100] };
  }
);

/* ---------------------------------------------------------------- graph */

start('graph', 2);

const ids = ['a', 'b', 'c', 'd', 'e', 'f', 'g', 'h'];
const handle = () => ({
  id: pick(null, 'h1', 'h2'),
  type: pick('source', 'target'),
  position: side(),
  x: int(-5, 100),
  y: int(-5, 100),
  width: maybe(0.7, () => int(0, 12)),
  height: maybe(0.7, () => int(0, 12)),
});
const someDimensions = () => ({ width: maybe(0.9, size), height: maybe(0.9, size) });
const flags = { selected: 0.3, hidden: 0.15, draggable: 0.2, selectable: 0.2, deletable: 0.2, expandParent: 0.25, dragging: 0.1 };

function makeNode(id, parentId) {
  const node = { id, position: point(), data: {}, parentId };
  for (const [flag, probability] of Object.entries(flags)) {
    if (chance(probability)) node[flag] = chance(0.6);
  }
  if (chance(0.8)) node.measured = chance(0.9) ? { width: int(1, 300), height: int(1, 200) } : someDimensions();
  if (chance(0.2)) node.width = size();
  if (chance(0.2)) node.height = size();
  if (chance(0.2)) node.initialWidth = size();
  if (chance(0.2)) node.initialHeight = size();
  if (chance(0.2)) node.origin = origin();
  if (chance(0.35)) node.extent = chance(0.6) ? 'parent' : extent();
  if (chance(0.3)) node.zIndex = int(-5, 20);
  if (chance(0.6)) node.handles = times(int(0, 4), handle);
  return JSON.parse(JSON.stringify(node));
}

/** Nodes with nested parents in any order, some of which are missing. */
function makeNodes(max = 5) {
  const chosen = ids.slice(0, int(1, max));
  const nodes = chosen.map((id, index) =>
    makeNode(id, index > 0 && chance(0.55) ? chosen[int(0, index - 1)] : maybe(0.05, () => 'missing'))
  );
  return shuffled(nodes);
}

const options = () =>
  JSON.parse(
    JSON.stringify({
      nodeOrigin: maybe(0.4, origin),
      nodeExtent: maybe(0.3, extent),
      elevateNodesOnSelect: maybe(0.4, () => chance(0.5)),
      zIndexMode: maybe(0.6, () => pick('auto', 'basic', 'manual')),
    })
  );

const adopt = (nodes, opts = {}) => {
  const nodeLookup = new Map();
  const parentLookup = new Map();
  const result = xy.adoptUserNodes(nodes, nodeLookup, parentLookup, opts);
  return { nodeLookup, parentLookup, result };
};

const dump = ({ nodeLookup, parentLookup }) => ({
  nodes: [...nodeLookup.values()].map(({ id, measured, internals }) => ({
    id,
    measured,
    positionAbsolute: internals.positionAbsolute,
    z: internals.z,
    isParent: internals.isParent,
    rootParentIndex: internals.rootParentIndex,
    // measuring a node without handles of a type gives null, declaring none gives an empty list
    handleBounds: internals.handleBounds && {
      source: internals.handleBounds.source ?? [],
      target: internals.handleBounds.target ?? [],
    },
  })),
  parents: [...parentLookup].map(([id, children]) => [id, [...children.keys()]]),
});
const adopted = (lookups, { nodesInitialized, hasSelectedNodes, updatedNodes }) => ({
  ...dump(lookups),
  nodesInitialized,
  hasSelectedNodes,
  updatedNodes: [...updatedNodes].sort(),
});

record('adoptUserNodes', 160, () => [makeNodes(), options()], ([nodes, opts]) => {
  const lookups = adopt(nodes, opts);
  return adopted(lookups, lookups.result);
});

// a number stands for the same object as before
record(
  'adoptUserNodes again',
  130,
  () => {
    const nodes = makeNodes(8);
    const next = nodes.map((node, index) => {
      if (chance(0.6)) return index;
      const { parentId, ...rest } = { ...node, ...pick({ position: point() }, { selected: chance(0.5) }, { measured: undefined }, { handles: undefined, measured: chance(0.5) ? node.measured : undefined }) };
      return JSON.parse(JSON.stringify(chance(0.7) ? { ...rest, parentId } : rest));
    });
    if (chance(0.4)) next.splice(int(0, next.length - 1), 1);
    if (chance(0.3)) next.push(makeNode('new', maybe(0.5, () => nodes[0].id)));
    // several parents that stay the same next to new ones only count on in this mode
    return [nodes, next, chance(0.5) ? { ...options(), zIndexMode: 'auto' } : options()];
  },
  ([nodes, nextNodes, opts]) => {
    const lookups = adopt(nodes, opts);
    const next = nextNodes.map((node) => (typeof node === 'number' ? nodes[node] : node));
    return adopted(lookups, xy.adoptUserNodes(next, lookups.nodeLookup, lookups.parentLookup, opts));
  }
);
record('updateAbsolutePositions', 100, () => [makeNodes(), options(), options()], ([nodes, first, second]) => {
  const lookups = adopt(nodes, first);
  xy.updateAbsolutePositions(lookups.nodeLookup, lookups.parentLookup, second);
  return dump(lookups);
});

// what updateNodeInternals reads of the DOM
globalThis.window = {
  getComputedStyle: () => ({ transform: '' }),
  DOMMatrixReadOnly: class {
    m22 = 1;
  },
};
const element = ({ width, height, handles }) => ({
  offsetWidth: width,
  offsetHeight: height,
  getBoundingClientRect: () => ({ left: 0, top: 0, width, height }),
  querySelectorAll: (selector) =>
    handles
      .filter(({ type }) => selector === `.${type}`)
      .map((handle) => ({
        offsetWidth: handle.width,
        offsetHeight: handle.height,
        getAttribute: (name) => (name === 'data-handleid' ? handle.id : handle.position),
        getBoundingClientRect: () => ({ left: handle.x, top: handle.y }),
      })),
});
record(
  'updateNodeInternals',
  130,
  () => {
    const nodes = makeNodes();
    const updates = shuffled(nodes)
      .slice(0, int(1, nodes.length))
      .map(({ id, measured }) => ({
        id,
        force: chance(0.3),
        width: chance(0.4) ? (measured?.width ?? 0) : int(0, 400),
        height: chance(0.4) ? (measured?.height ?? 0) : int(0, 400),
        handles: times(int(0, 3), () => ({ ...handle(), width: int(0, 9), height: int(0, 9) })),
      }));
    const { elevateNodesOnSelect, ...opts } = options();
    return [nodes, updates, opts];
  },
  ([nodes, updates, opts]) => {
    const lookups = adopt(nodes, opts);
    const { changes, updatedInternals, updatedNodes } = xy.updateNodeInternals(
      new Map(updates.map((update) => [update.id, { id: update.id, force: update.force, nodeElement: element(update) }])),
      lookups.nodeLookup,
      lookups.parentLookup,
      { querySelector: () => ({}) },
      opts.nodeOrigin,
      opts.nodeExtent,
      opts.zIndexMode
    );
    return { ...dump(lookups), changes, updatedInternals, updatedNodes: [...updatedNodes].sort() };
  }
);
record(
  'handleExpandParent',
  100,
  () => {
    const nodes = makeNodes();
    const children = nodes
      .filter(({ parentId }) => parentId && chance(0.7))
      .map(({ id, parentId }) => ({ id, parentId, rect: rect() }));
    return [nodes, children, origin()];
  },
  ([nodes, children, nodeOrigin]) => {
    const { nodeLookup, parentLookup } = adopt(nodes, { nodeOrigin });
    return xy.handleExpandParent(children, nodeLookup, parentLookup, nodeOrigin);
  }
);

record(
  'getNodesInside',
  100,
  () => [makeNodes(), { ...point(), width: int(0, 900), height: int(0, 900) }, transform(), chance(0.5), chance(0.5)],
  ([nodes, ...args]) => xy.getNodesInside(adopt(nodes).nodeLookup, ...args).map(({ id }) => id)
);
record(
  'getNodesBounds',
  100,
  () => {
    const nodes = makeNodes();
    return [nodes, shuffled([...nodes.map(({ id }) => id), 'gone']).slice(0, int(0, 5)), origin(), chance(0.6)];
  },
  ([nodes, chosen, nodeOrigin, withLookup]) =>
    withLookup
      ? xy.getNodesBounds(chosen, { nodeOrigin, nodeLookup: adopt(nodes, { nodeOrigin }).nodeLookup })
      : xy.getNodesBounds(
          nodes.filter(({ id }) => chosen.includes(id)),
          { nodeOrigin }
        )
);
record('getInternalNodesBounds', 60, () => [makeNodes()], ([nodes]) =>
  xy.getInternalNodesBounds(adopt(nodes).nodeLookup, { filter: (node) => !node.hidden })
);
{
  // fitViewport is async, but calls setViewport before it waits
  const fit = (nodes, width, height, fitOptions) => {
    let result = null;
    const panZoom = { setViewport: async (viewport) => ((result = viewport), true) };
    const nodeLookup = adopt(nodes).nodeLookup;
    xy.fitViewport({ nodes: nodeLookup, width, height, panZoom, minZoom: 0.5, maxZoom: 2 }, fitOptions);
    return result;
  };
  record(
    'fitViewport',
    100,
    () => {
      const nodes = makeNodes();
      return [
        nodes,
        int(1, 1500),
        int(1, 1000),
        {
          padding: maybe(0.5, padding),
          includeHiddenNodes: chance(0.3),
          minZoom: maybe(0.3, () => 0.1),
          maxZoom: maybe(0.3, () => 1),
          nodes: maybe(0.4, () => shuffled(nodes).slice(0, int(0, 3)).map(({ id }) => ({ id }))),
        },
      ];
    },
    (args) => fit(...args)
  );
}
record(
  'calculateNodePosition',
  130,
  () => {
    const nodes = makeNodes();
    return [nodes, pick(...nodes).id, point(), origin(), maybe(0.4, extent) ?? null];
  },
  ([nodes, nodeId, nextPosition, nodeOrigin, nodeExtent]) => {
    const { nodeLookup } = adopt(nodes, { nodeOrigin });
    const { list, onError } = errors();
    const params = { nodeId, nextPosition, nodeLookup, nodeOrigin, nodeExtent: nodeExtent ?? undefined, onError };
    return { ...xy.calculateNodePosition(params), errors: list };
  }
);
record(
  'evaluateAbsolutePosition',
  60,
  () => [makeNodes(), point(), dimensions(), pick(...ids), origin()],
  ([nodes, position, dimensions, parentId, nodeOrigin]) =>
    xy.evaluateAbsolutePosition(position, dimensions, parentId, adopt(nodes).nodeLookup, nodeOrigin)
);
record(
  'changeParentNode',
  80,
  () => [makeNodes(), pick(...ids), pick(null, ...ids), origin()],
  ([nodes, nodeId, parentId, nodeOrigin]) => {
    let result = null;
    const { nodeLookup } = adopt(nodes, { nodeOrigin });
    xy.changeParentNode(nodeId, nodeLookup, parentId, nodeOrigin, ({ x, y }) => (result = { x, y }));
    return result;
  }
);

const handleId = () => pick(null, undefined, '', 'h1', 'h2');
const makeEdge = (id, nodeIds = ids) => {
  const edge = { id, source: pick(...nodeIds), target: pick(...nodeIds), sourceHandle: handleId(), targetHandle: handleId() };
  if (chance(0.2)) edge.deletable = chance(0.5);
  if (chance(0.2)) edge.selected = chance(0.5);
  if (chance(0.2)) edge.zIndex = int(-5, 20);
  return JSON.parse(JSON.stringify(edge));
};
const makeEdges = (nodeIds, max = 6) => times(int(0, max), (index) => makeEdge(`e${index}`, nodeIds));

record(
  'getElementsToRemove',
  100,
  () => {
    const nodes = makeNodes();
    const edges = makeEdges(nodes.map(({ id }) => id));
    const some = (items) => items.filter(() => chance(0.3)).map(({ id }) => id);
    return [nodes, edges, some(nodes), some(edges)];
  },
  null
);
{
  // the function is async only because of onBeforeDelete
  const cases = areas.graph;
  for (const entry of cases.filter(({ fn }) => fn === 'getElementsToRemove')) {
    const [nodes, edges, nodeIds, edgeIds] = entry.args;
    const byId = (id) => ({ id });
    const removed = await xy.getElementsToRemove({
      nodesToRemove: nodeIds.map(byId),
      edgesToRemove: edgeIds.map(byId),
      nodes,
      edges,
    });
    entry.result = { nodes: removed.nodes.map(({ id }) => id), edges: removed.edges.map(({ id }) => id) };
  }
}
for (const fn of ['getOutgoers', 'getIncomers']) {
  record(fn, 40, () => [pick(...ids), makeNodes(), makeEdges(ids)], ([id, nodes, edges]) =>
    xy[fn]({ id }, nodes, edges).map((node) => node.id)
  );
}
record('getConnectedEdges', 40, () => [makeNodes(3), makeEdges(ids)], (args) =>
  xy.getConnectedEdges(...args).map(({ id }) => id)
);

const onNodes = (run) => ([nodes, edge, ...rest]) => {
  const { nodeLookup } = adopt(nodes, { zIndexMode: 'auto' });
  return run(nodeLookup.get(edge.source), nodeLookup.get(edge.target), edge, ...rest);
};
const nodesAndEdge = () => {
  const nodes = makeNodes();
  return [nodes, makeEdge('edge', nodes.map(({ id }) => id))];
};
record(
  'getEdgePosition',
  160,
  () => [...nodesAndEdge(), pick('strict', 'loose')],
  onNodes((sourceNode, targetNode, edge, connectionMode) => {
    const { list, onError } = errors();
    const { id, sourceHandle = null, targetHandle = null } = edge;
    const params = { id, sourceNode, targetNode, sourceHandle, targetHandle, connectionMode, onError };
    return { position: xy.getEdgePosition(params), errors: list };
  })
);
record(
  'getElevatedEdgeZIndex',
  80,
  () => [...nodesAndEdge(), chance(0.5), chance(0.5), pick('auto', 'basic', 'manual')],
  onNodes((sourceNode, targetNode, { zIndex }, selected, elevateOnSelect, zIndexMode) =>
    xy.getElevatedEdgeZIndex({ sourceNode, targetNode, selected, zIndex, elevateOnSelect, zIndexMode })
  )
);
record(
  'isEdgeVisible',
  80,
  () => [...nodesAndEdge(), int(0, 600), int(0, 600), transform()],
  onNodes((sourceNode, targetNode, _, width, height, transform) =>
    xy.isEdgeVisible({ sourceNode, targetNode, width, height, transform })
  )
);
record(
  'getHandlePosition',
  100,
  () => [makeNodes(1), maybe(0.7, () => ({ ...handle(), nodeId: 'a', width: int(0, 9), height: int(0, 9) })) ?? null, side(), chance(0.3)],
  ([nodes, ...args]) => xy.getHandlePosition(adopt(nodes).nodeLookup.get(nodes[0].id), ...args)
);

const lookupEntries = (lookup) => [...lookup].map(([key, connections]) => [key, [...connections]]);
record(
  'updateConnectionLookup',
  120,
  () => {
    const few = ids.slice(0, 3);
    const edges = makeEdges(few);
    const next = edges
      .map((edge, index) => (chance(0.5) ? index : makeEdge(edge.id, few)))
      .filter(() => chance(0.8));
    if (chance(0.5)) next.push(makeEdge('new', few));
    return [edges, shuffled(next)];
  },
  ([edges, nextEdges]) => {
    const next = nextEdges.map((edge) => (typeof edge === 'number' ? edges[edge] : edge));
    const connections = new Map();
    const edgeLookup = new Map();
    xy.updateConnectionLookup(connections, edgeLookup, edges);
    const before = new Map(connections);
    const { updatedEdges } = xy.updateConnectionLookup(connections, edgeLookup, next);
    const diff = (a, b) => {
      let result = [];
      xy.handleConnectionChange(a ?? new Map(), b ?? new Map(), (connections) => (result = connections));
      return result;
    };
    return {
      before: lookupEntries(before),
      after: lookupEntries(connections),
      updatedEdges: [...updatedEdges].sort(),
      connected: diff(connections.get('a'), before.get('a')),
      disconnected: diff(before.get('a'), connections.get('a')),
      sources: xy.getConnectionsFromLookup(connections, { nodeId: 'a', type: 'source', handleId: 'h1' }),
    };
  }
);

const connection = () => {
  const { source, target, sourceHandle = null, targetHandle = null } = makeEdge('x', ids.slice(0, 3));
  return { source: chance(0.05) ? '' : source, target: chance(0.05) ? '' : target, sourceHandle, targetHandle };
};
record('getEdgeId', 20, () => [connection()], (args) => xy.getEdgeId(...args));
record('addEdge', 80, () => [connection(), makeEdges(ids.slice(0, 3))], ([connection, edges]) => {
  const { list, onError } = errors();
  return { edges: xy.addEdge(connection, edges, { onError }), errors: list };
});
record(
  'reconnectEdge',
  80,
  () => [makeEdge(`e${int(0, 3)}`), connection(), makeEdges(ids), chance(0.6)],
  ([oldEdge, connection, edges, shouldReplaceId]) => {
    const { list, onError } = errors();
    return { edges: xy.reconnectEdge(oldEdge, connection, edges, { shouldReplaceId, onError }), errors: list };
  }
);

/* ---------------------------------------------------------------- changes */

start('changes', 3);

const nodeChange = (id) =>
  pick(
    () => ({ id, type: 'dimensions', dimensions: maybe(0.9, dimensions), resizing: maybe(0.3, () => chance(0.5)), setAttributes: maybe(0.6, () => pick(true, false, 'width', 'height')) }),
    () => ({ id, type: 'position', position: maybe(0.9, point), dragging: maybe(0.5, () => chance(0.5)) }),
    () => ({ id, type: 'update', item: pick({ hidden: true }, { width: int(1, 99), selected: false }, { parentId: 'a' }) })
  )();
const elementChange = (id, item) =>
  pick(
    () => ({ id, type: 'select', selected: chance(0.5) }),
    () => ({ id, type: 'remove' }),
    () => ({ id, type: 'add', item: item(id), index: maybe(0.3, () => 0) }),
    () => ({ id, type: 'replace', item: item(chance(0.8) ? id : 'other') }),
    () => ({ id, type: 'data', data: { [pick('x', 'y')]: int(0, 9) }, replace: maybe(0.4, () => true) })
  )();
const withData = (element) => ({ ...element, data: { x: int(0, 9), label: 'text' } });
const typeNames = ['dimensions', 'position', 'select', 'remove', 'add', 'replace', 'update', 'data'];

for (const [fn, Changeset, items, change] of [
  [
    'NodeChangeset',
    xy.NodeChangeset,
    () => makeNodes(4).map(withData),
    (id) => (chance(0.5) ? nodeChange(id) : elementChange(id, (id) => withData(makeNode(id)))),
  ],
  [
    'EdgeChangeset',
    xy.EdgeChangeset,
    () => makeEdges(ids, 4).map(withData),
    (id) => (chance(0.2) ? { id, type: 'update', item: { animated: true, target: 'b' } } : elementChange(id, (id) => withData(makeEdge(id)))),
  ],
]) {
  record(
    fn,
    160,
    () => {
      const elements = items();
      const changed = [...elements.map(({ id }) => id), 'n1', 'n2'];
      // the port removes the first change that is equal, xyflow the same object: no equal changes
      const changes = [...new Set(times(int(0, 9), () => JSON.stringify(change(pick(...changed)))))].map((json) => JSON.parse(json));
      return [elements, changes, changes.map((_, index) => index).filter(() => chance(0.1)), maybe(0.1, () => pick(...changed)) ?? null];
    },
    ([elements, changes, removed, cleared]) => {
      const changeset = new Changeset(changes);
      removed.forEach((index) => changeset.remove(changes[index]));
      if (cleared) changeset.removeForElement(cleared);
      const index = (change) => changes.indexOf(change);
      return {
        queued: changeset.toArray().map(index),
        byType: typeNames.map((type) => changeset.getByType(type).map(index)),
        empty: changeset.isEmpty(),
        elements: changeset.applyTo(elements),
      };
    }
  );
}
for (const fn of ['getSelectionChanges', 'getDeselectionChanges']) {
  record(
    fn,
    60,
    () => {
      const nodes = makeNodes();
      const chosen = nodes.filter(() => chance(0.5)).map(({ id }) => id);
      return [nodes, fn === 'getDeselectionChanges' && chance(0.3) ? null : chosen];
    },
    ([nodes, chosen]) => xy[fn](new Map(nodes.map((node) => [node.id, node])), chosen && new Set(chosen))
  );
}

/* ---------------------------------------------------------------- drag, resize, minimap */

// What `dist` does not export, and the minimap component, are bundled from their source. React and
// d3 are replaced: the stubs keep the handlers that xyflow gives them, so that the cases can call them.
const source = await (async () => {
  const pnpm = `${reference()}/node_modules/.pnpm`;
  const esbuild = readdirSync(pnpm).find((name) => name.startsWith('esbuild@'));
  const { build } = createRequire(`${reference()}/package.json`)(`${pnpm}/${esbuild}/node_modules/esbuild`);
  const system = `${reference()}/packages/system/src`;
  const chain = `(on) => ({ on(name, handler) { on[name] = handler; return this; }, clickDistance() { return this; }, filter() { return this; } })`;
  const stubs = {
    'd3-drag': `exports.drag = () => (${chain})((globalThis.d3Drag = {}));`,
    'd3-zoom': `exports.zoom = () => (${chain})((globalThis.d3Zoom = {}));`,
    'd3-selection': `exports.select = () => ({ call() {}, on() {} });`,
    react: `exports.memo = exports.useCallback = (value) => value; exports.useRef = (current) => ({ current }); exports.useEffect = () => {};`,
    'react/jsx-runtime': `exports.jsx = exports.jsxs = (type, props) => ({ type, props });`,
    classcat: `module.exports = () => '';`,
    useReactFlowStore: `
      const select = (selector) => selector(globalThis.miniMapStore);
      const store = { getState: () => globalThis.miniMapStore };
      exports.useOptionsStore = exports.useViewportStore = exports.useNodesStore = select;
      exports.useEqualSelector = exports.useShallow = (selector) => selector;
      exports.useReactFlowStoreApi = () => ({ optionsStore: store, viewportStore: store, nodesStore: store });`,
  };
  const { outputFiles } = await build({
    stdin: {
      contents: `
        export { XYDrag } from './xydrag/XYDrag';
        export { getDragItems } from './xydrag/utils';
        export { getDimensionsAfterResize, getControlDirection } from './xyresizer/utils';
        export { XYMinimap } from './xyminimap';
        export { MiniMap } from '../../react/src/additional-components/MiniMap/MiniMap';`,
      resolveDir: system,
      loader: 'ts',
    },
    bundle: true,
    write: false,
    format: 'esm',
    jsx: 'automatic',
    logLevel: 'error',
    alias: { '@xyflow/system': `${system}/index.ts` },
    plugins: [
      {
        name: 'stubs',
        setup({ onResolve, onLoad }) {
          const filter = /^(d3-(drag|zoom|selection)|react(\/jsx-runtime)?|classcat)$|useReactFlowStore|MiniMapNodes|components\/Panel|useIsomorphicLayoutEffect/;
          onResolve({ filter }, ({ path }) => ({ path: stubs[path] ? path : path.split('/').at(-1), namespace: 'stub' }));
          onLoad({ filter: /.*/, namespace: 'stub' }, ({ path }) => ({
            contents: stubs[path] ?? `exports.${path} = () => {};`,
          }));
        },
      },
    ],
  });
  return import(`data:text/javascript,${encodeURIComponent(outputFiles[0].text)}`);
})();

globalThis.MouseEvent = class {
  constructor(clientX, clientY) {
    Object.assign(this, { clientX, clientY });
  }
};
globalThis.WheelEvent = class {};
// the auto pan loop asks for the next frame, one is enough
globalThis.requestAnimationFrame = () => 0;
globalThis.cancelAnimationFrame = () => {};

start('interaction', 4);

const selection = () => makeNodes(6).map((node) => (chance(0.6) ? { ...node, selected: true } : node));
const dragItem = ({ internals, ...item }) => ({ ...item, positionAbsolute: internals.positionAbsolute });

record(
  'getDragItems',
  200,
  () => [selection(), chance(0.7), point(), pick(null, ...ids), chance(0.3)],
  ([nodes, nodesDraggable, pointer, nodeId, onlyDragNode]) =>
    [...source.getDragItems(adopt(nodes).nodeLookup, nodesDraggable, pointer, nodeId ?? undefined, onlyDragNode).values()].map(
      dragItem
    )
);

/** A drag of the box around the selection, with the real `XYDrag`. */
function selectionDrag({ nodes, nodeOrigin, nodeExtent, snapGrid }, startAt) {
  const { list, onError } = errors();
  const store = {
    nodeLookup: adopt(nodes, { nodeOrigin }).nodeLookup,
    nodeExtent: nodeExtent ?? xy.infiniteExtent,
    snapGrid: snapGrid ?? [1, 1],
    snapToGrid: !!snapGrid,
    nodeOrigin,
    transform: [0, 0, 1],
    nodesDraggable: true,
    nodeDragThreshold: 0,
    autoPanOnNodeDrag: false,
    onError,
    updateNodePositions: () => (drag.changed = true),
    panBy: async (delta) => ((drag.pan = [delta.x, delta.y]), false),
    domNode: { getBoundingClientRect: () => ({ left: 0, top: 0, ...drag.pane }) },
  };
  const drag = { store, errors: list, items: new Map(), pane: { width: 400, height: 300 } };
  const instance = source.XYDrag({ getStoreItems: () => store, onDragStart: (_, items) => (drag.items = items) });
  instance.update({ domNode: {} });
  const handlers = globalThis.d3Drag;
  const event = ([x, y]) => ({ sourceEvent: new MouseEvent(x, y) });
  handlers.start(event(startAt));
  drag.move = (to) => handlers.drag(event(to));
  return drag;
}

// no grid line goes through a quarter, so xyflow never skips a move as one without movement
const quarter = (min, max) => [int(min, max) + 0.25, int(min, max) + 0.25];
const dragSetup = () => ({
  nodes: selection(),
  nodeOrigin: origin(),
  nodeExtent: maybe(0.4, extent) ?? null,
  snapGrid: maybe(0.7, grid) ?? null,
});

const moves = (setup, startAt, targets) => {
  const drag = selectionDrag(setup, startAt);
  const steps = targets.map((to) => {
    drag.changed = false;
    drag.move(to);
    const items = [...drag.items.values()].map(({ id, position, internals }) => ({
      id,
      position,
      positionAbsolute: internals.positionAbsolute,
    }));
    return structuredClone({ items, changed: drag.changed });
  });
  return { steps, errors: drag.errors };
};
record('selectionDrag', 500, () => [dragSetup(), quarter(-300, 300), [quarter(-300, 300), quarter(-300, 300)]], (args) =>
  moves(...args)
);
// a half between two whole numbers below zero, which `Math.round` rounds up
record(
  'selectionDrag',
  1,
  () => [
    {
      nodes: [0, -10.5].map((x, index) => ({ id: ids[index], position: { x, y: 0 }, data: {}, selected: true, measured: { width: 100, height: 40 } })),
      nodeOrigin: [0, 0],
      nodeExtent: null,
      snapGrid: [10, 10],
    },
    [0.25, 0.25],
    [[10.25, 0.25]],
  ],
  (args) => moves(...args)
);

record(
  'autoPan',
  250,
  () => [
    { ...dragSetup(), snapGrid: null, nodeExtent: maybe(0.7, extent) ?? null },
    quarter(100, 200),
    // mostly close to the edges of the pane
    [pick(int(-20, 40), int(360, 420), int(0, 399)) + 0.25, pick(int(-20, 40), int(260, 320), int(0, 299)) + 0.25],
    pick(15, int(1, 40)),
  ],
  ([setup, startAt, to, speed]) => {
    const drag = selectionDrag(setup, startAt);
    drag.move(to);
    // the loop starts with the move after the one that turns it on, from where the pointer was
    Object.assign(drag.store, { autoPanOnNodeDrag: true, autoPanSpeed: speed });
    drag.pan = [0, 0];
    drag.move(to);
    return drag.pan;
  }
);

record(
  'getDimensionsAfterResize',
  1500,
  () => {
    const [x, y, pointerX, pointerY] = [coord(), coord(), coord(), coord()];
    const [width, height] = [int(10, 300) + pick(0, 0.5), int(10, 300) + pick(0, 0.5)];
    const margin = () => int(0, 150);
    const inside = (size) => int(0, Math.floor(size / 2));
    return [
      { x, y, width, height, pointerX, pointerY, aspectRatio: width / height },
      pick('top', 'right', 'bottom', 'left', 'top-left', 'top-right', 'bottom-left', 'bottom-right'),
      { xSnapped: pointerX + coord(200), ySnapped: pointerY + coord(200) },
      {
        minWidth: pick(10, int(0, 150)),
        maxWidth: pick(Number.MAX_VALUE, int(150, 500)),
        minHeight: pick(10, int(0, 150)),
        maxHeight: pick(Number.MAX_VALUE, int(150, 500)),
      },
      chance(0.5),
      origin(),
      maybe(0.4, () => [
        [x - margin(), y - margin()],
        [x + width + margin(), y + height + margin()],
      ]) ?? null,
      maybe(0.4, () => [
        [x + inside(width), y + inside(height)],
        [x + width - inside(width), y + height - inside(height)],
      ]) ?? null,
    ];
  },
  ([startValues, control, pointer, boundaries, keepAspectRatio, nodeOrigin, parent, children]) =>
    source.getDimensionsAfterResize(
      startValues,
      source.getControlDirection(control),
      pointer,
      boundaries,
      keepAspectRatio,
      nodeOrigin,
      parent ?? undefined,
      children ?? undefined
    )
);

const numbersIn = (text) => text.match(/-?[\d.]+(?:e[-+]?\d+)?/g).map(Number);
record(
  'miniMapView',
  200,
  () => [maybe(0.8, rect) ?? null, viewport(), [int(1, 1500), int(1, 1000)], [int(50, 300), int(50, 200)], pick(5, int(0, 20))],
  ([bounds, { x, y, zoom }, [flowWidth, flowHeight], [width, height], offsetScale]) => {
    const nodes = bounds
      ? [{ id: 'a', position: { x: bounds.x, y: bounds.y }, data: {}, measured: { width: bounds.width, height: bounds.height } }]
      : [];
    globalThis.miniMapStore = {
      transform: [x, y, zoom],
      width: flowWidth,
      height: flowHeight,
      nodeLookup: adopt(nodes).nodeLookup,
      ariaLabelConfig: {},
    };
    // with a stroke width of 1, the variable for it holds the view scale
    const panel = source.MiniMap({ width, height, offsetScale, maskStrokeWidth: 1 });
    const svg = panel.props.children.props;
    const [, visible] = svg.children.at(-1).props.d.split('M').filter(Boolean);
    const [bbX, bbY, bbWidth, bbHeight] = numbersIn(visible);
    const [boxX, boxY, boxWidth, boxHeight] = numbersIn(svg.viewBox);
    return {
      viewBB: { x: bbX, y: bbY, width: bbWidth, height: bbHeight },
      viewBox: { x: boxX, y: boxY, width: boxWidth, height: boxHeight },
      viewScale: panel.props.style['--xy-minimap-mask-stroke-width-props'],
    };
  }
);
record(
  'miniMapPan',
  200,
  () => [viewport(), point(), point(), int(1, 2000) / 100, chance(0.5)],
  ([{ x, y, zoom }, from, delta, viewScale, inversePan]) => {
    let panned = null;
    const minimap = source.XYMinimap({
      domNode: {},
      panZoom: { setViewportConstrained: async (viewport) => (panned = viewport) },
      getTransform: () => [x, y, zoom],
      getViewScale: () => viewScale,
    });
    minimap.update({ translateExtent: xy.infiniteExtent, width: 800, height: 600, inversePan });
    globalThis.d3Zoom.start({ sourceEvent: Object.assign(new MouseEvent(from.x, from.y), { type: 'mousedown' }) });
    globalThis.d3Zoom.zoom({ sourceEvent: new MouseEvent(from.x + delta.x, from.y + delta.y) });
    return panned;
  }
);

/* ---------------------------------------------------------------- the small exports */

start('exports', 5);

const oneNode = () => makeNodes(1)[0];
/** The node as the user gave it, or as the lookup holds it. */
const asGiven = (node, internal) => (internal ? adopt([node]).nodeLookup.get(node.id) : node);

for (const fn of ['nodeToRect', 'nodeToBox']) {
  record(fn, 60, () => [oneNode(), origin(), chance(0.5)], ([node, nodeOrigin, internal]) =>
    xy[fn](asGiven(node, internal), nodeOrigin)
  );
}
record('getNodeDimensions', 40, () => [oneNode()], ([node]) => xy.getNodeDimensions(node));
record('nodeHasDimensions', 40, () => [oneNode()], ([node]) => xy.nodeHasDimensions(node));
record('getNodePositionWithOrigin', 40, () => [oneNode(), origin()], (args) => xy.getNodePositionWithOrigin(...args));
record(
  'getNodeExtent',
  100,
  () => {
    const nodes = makeNodes();
    return [nodes, pick(...nodes).id, maybe(0.6, extent) ?? null];
  },
  ([nodes, id, nodeExtent]) => {
    const { nodeLookup } = adopt(nodes);
    const { list, onError } = errors();
    const result = xy.getNodeExtent(nodeLookup.get(id), nodeLookup, nodeExtent ?? undefined, onError);
    return { extent: result ?? null, errors: list };
  }
);
record('clampPositionToParent', 60, () => [makeNodes(1), point(), dimensions()], ([nodes, position, size]) =>
  xy.clampPositionToParent(position, size, adopt(nodes).nodeLookup.get(nodes[0].id))
);
record(
  'getConnectionLookupKey',
  30,
  () => [pick(...ids), pick(null, 'source', 'target'), pick(null, '', 'h1')],
  ([id, type, handle]) => xy.getConnectionLookupKey(id, type ?? undefined, handle)
);
{
  const connections = () =>
    maybe(0.85, () =>
      shuffled(['k0', 'k1', 'k2']).slice(int(0, 2)).map((key) => [key, { edgeId: pick('e1', 'e2'), source: 'a', target: 'b', sourceHandle: null, targetHandle: null }])
    ) ?? null;
  record('areConnectionMapsEqual', 80, () => [connections(), connections()], ([a, b]) => {
    // the port compares values, xyflow objects: equal values are the same object
    const pool = new Map();
    const shared = (connection) => {
      const key = JSON.stringify(connection);
      return pool.get(key) ?? pool.set(key, connection).get(key);
    };
    const map = (entries) => (entries ? new Map(entries.map(([key, value]) => [key, shared(value)])) : undefined);
    return xy.areConnectionMapsEqual(map(a), map(b));
  });
}
for (const [fn, args] of [
  ['selectionChange', () => [pick(...ids), chance(0.5)]],
  ['positionChange', () => [pick(...ids), point()]],
  ['dimensionChange', () => [pick(...ids), dimensions()]],
  ['removeChange', () => [pick(...ids)]],
  ['addChange', () => [oneNode()]],
  ['replaceChange', () => [oneNode()]],
  ['updateChange', () => [pick(...ids), { hidden: chance(0.5) }]],
  ['dataChange', () => [pick(...ids), { x: int(0, 9) }, chance(0.5)]],
]) {
  record(fn, 5, args, (args) => {
    const change = xy[fn](...args);
    // the item of an added or replaced element is compared by its id
    return change.type === 'add' || change.type === 'replace' ? { ...change, item: change.item.id } : change;
  });
}
record('constants', 1, () => [], () => ({
  infiniteExtent: xy.infiniteExtent.map((point) => point.map(String)),
  defaultFitViewPadding: xy.defaultFitViewPadding,
  XY_RESIZER_HANDLE_POSITIONS: xy.XY_RESIZER_HANDLE_POSITIONS,
  XY_RESIZER_LINE_POSITIONS: xy.XY_RESIZER_LINE_POSITIONS,
}));

record('getRectsOverlappingArea', 60, () => {
  const a = rect();
  const b = chance(0.2) ? rect() : { ...rect(), x: a.x + int(-50, 50), y: a.y + int(-50, 50) };
  return [a, b].flatMap(({ x, y, width, height }) => [x, y, width, height]);
}, (args) => xy.getRectsOverlappingArea(...args));

// the live message is a function: recorded as what it returns
const ariaKeys = Object.keys(xy.defaultAriaLabelConfig).filter((key) => key !== 'node.a11yDescription.ariaLiveMessage');
record('mergeAriaLabelConfig', 30, (index) => {
  if (!index) return [null];
  return [Object.fromEntries(ariaKeys.filter(() => chance(0.3)).map((key) => [key, pick('', 'x', 'Zoom')]))];
}, ([partial]) => {
  const config = xy.mergeAriaLabelConfig(partial ?? undefined);
  const message = config['node.a11yDescription.ariaLiveMessage']({ direction: 'left', x: -3, y: 12 });
  return { ...config, 'node.a11yDescription.ariaLiveMessage': message };
});

/* ---------------------------------------------------------------- files */

mkdirSync(folder, { recursive: true });
let changed = false;
for (const [name, cases] of Object.entries(areas)) {
  const file = new URL(`${name}.json`, folder);
  const text = `[\n${cases.map((entry) => JSON.stringify(entry)).join(',\n')}\n]\n`;
  if (process.argv.includes('--check')) {
    const same = readFileSync(file, 'utf8') === text;
    changed ||= !same;
    console.log(`${name}.json ${same ? 'is up to date' : 'differs'}`);
  } else {
    writeFileSync(file, text);
    console.log(`${name}.json: ${cases.length} cases, ${Math.round(text.length / 1024)} KB`);
  }
}
if (changed) process.exit(1);
