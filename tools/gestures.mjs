// Records what React Flow reports for pointer, wheel and key input in Chromium, for
// `crates/gpui-flow/src/tests/gestures.rs`.
//
//   node tools/gestures.mjs            write the files, one per area
//   node tools/gestures.mjs --check    fail if recording again gives other files
//
// Needs the built reference in `.ref/xyflow`, see CLAUDE.md, and the Chromium of its Playwright.
//
// A file is a list of cases: `name`, the `flow` (props of React Flow) and `steps`. A step is the
// `input`, the `events` that React Flow reported for it in their order, and the `viewport` after it.
// Coordinates are relative to the pane. The clock of the page only moves by `FRAME` after every
// input and by the `ms` of a `wait`; the replay does the same.
//
// The page is Chromium on Linux, where React Flow has other default keys and wheel factors than on
// macOS. A case with `os: 'linux'` or `os: 'mac'` is recorded as there and replayed only there.
import { mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { reference } from './reference.mjs';

const ref = reference();
const folder = new URL('../crates/gpui-flow/src/tests/recorded/', import.meta.url);

/** Also the pane and the window of the replay. There is room around the pane to leave it. */
const PANE = { width: 800, height: 600 };
const WINDOW = { width: 1000, height: 800 };
const FRAME = 16;
/** Real milliseconds that the page gets for what does not follow its clock. */
const PATIENCE = 5000;
const AGENTS = {
  linux: 'Mozilla/5.0 (X11; Linux x86_64) Chrome/130.0.0.0',
  mac: 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) Chrome/130.0.0.0',
};

/* ---------------------------------------------------------------- cases */

const node = (id, x, y) => ({
  id,
  position: { x, y },
  data: {},
  width: 100,
  height: 40,
  handles: [
    // without `id: null` React Flow looks for a handle with the id "undefined" and finds none
    { id: null, type: 'target', position: 'top', x: 47, y: -3, width: 6, height: 6 },
    { id: null, type: 'source', position: 'bottom', x: 47, y: 37, width: 6, height: 6 },
  ],
});

/** `a` at the top left, `b` below it, `a` is connected to `b`. */
const flow = () => ({
  defaultNodes: [node('a', 100, 100), node('b', 100, 300)],
  defaultEdges: [{ id: 'a-b', source: 'a', target: 'b' }],
});

const move = (x, y) => ({ type: 'move', x, y });
/** `count` is the number of the click, 2 for the second one of a double click. */
const down = (x, y, button = 0, count = 1) => ({ type: 'down', x, y, button, count });
const up = (x, y, button = 0, count = 1) => ({ type: 'up', x, y, button, count });
const click = (x, y, button = 0) => [move(x, y), down(x, y, button), up(x, y, button)];
const doubleClick = (x, y) => [...click(x, y), down(x, y, 0, 2), up(x, y, 0, 2)];
const drag = (from, to, button = 0) => [move(...from), down(...from, button), move(...to), up(...to, button)];
/** What React Flow received replaces these values in the file. */
const wheel = (x, y, deltaY, deltaX = 0) => ({ type: 'wheel', x, y, deltaX, deltaY });
const key = (key, down) => ({ type: 'key', key, down });
const press = (name) => [key(name, true), key(name, false)];
/** A keydown whose keyup never comes, so the following events do not report its modifiers. */
const lost = (key, code, modifiers) => ({ type: 'lost', key, code, modifiers });
const wait = (ms) => ({ type: 'wait', ms });
/** React Flow moves with the arrow keys from a focused node. */
const focus = (node) => ({ type: 'focus', node });
/**
 * Steps of a transition. d3 and the port do not take the same frames, so the replay only compares
 * which events the run of animated steps had and where it ended.
 */
const animated = (...steps) => steps.flat().map((step) => ({ ...step, animated: true }));
/**
 * Steps with a transition that a gesture cuts off. Where it is cut depends on the frames, so the
 * replay only compares the events other than the moves, up to the end of the case, and what the
 * gestures from the one that cuts it off on add to the viewport.
 */
const interrupted = (...steps) => steps.flat().map((step) => ({ ...step, interrupted: true }));
/** A double click on the pane and what happens while it zooms. */
const cutOff = (...then) => interrupted(doubleClick(500, 100), wait(50), ...then, wait(400));

/** `flow` with other props. */
const with_ = (props) => ({ ...flow(), ...props });
/** A wheel move and its end. */
const scroll = (x, y, deltaY, deltaX = 0) => [wheel(x, y, deltaY, deltaX), wait(400)];
/** A pinch, as browsers report it. Meta, so that Control is not the zoom activation key. */
const pinch = (x, y, ...deltas) => [
  move(x, y),
  key('Control', true),
  ...deltas.map((delta) => wheel(x, y, delta)),
  key('Control', false),
  wait(400),
];

/** Held while `steps` happen. */
const holding = (name, ...steps) => [key(name, true), ...steps.flat(), key(name, false)];
/** The same case as on Linux and as on macOS, for what React Flow does differently there. */
const perSystem = (one) => [
  { ...one, os: 'linux' },
  { ...one, name: `${one.name} on macOS`, os: 'mac' },
];
/** Shift with a wheel while it pans. */
const shiftWheel = {
  name: 'shift and wheel with pan on scroll',
  flow: with_({ panOnScroll: true }),
  steps: [move(500, 200), ...holding('Shift', ...scroll(500, 200, 100), ...scroll(500, 200, 100, 40))],
};
const zoomKey = (name) => ({
  name: 'zoom activation key with pan on scroll',
  flow: with_({ panOnScroll: true }),
  steps: [move(300, 200), key(name, true), wheel(300, 200, -100), key(name, false), wait(400)],
});

const panZoom = [
  {
    name: 'pan with the middle and the right button',
    flow: with_({ panOnDrag: [1, 2] }),
    steps: [
      ...drag([500, 100], [560, 130], 0),
      ...drag([500, 100], [560, 130], 1),
      ...drag([500, 100], [460, 80], 2),
      // a right click that does not move opens the context menu of the pane
      ...click(500, 200, 2),
      // the middle button also pans over a node and an edge
      ...drag([90, 140], [90, 140], 0),
      ...drag([150, 90], [190, 120], 1),
      // the right button does not
      ...click(150, 150, 2),
    ],
  },
  {
    name: 'no pan on drag',
    flow: with_({ panOnDrag: false }),
    steps: [...drag([500, 100], [560, 130]), ...click(500, 100), ...click(500, 100, 2)],
  },
  {
    name: 'context menus',
    flow: flow(),
    steps: [...click(500, 100, 2), ...click(150, 120, 2), ...click(150, 220, 2), ...drag([500, 100], [540, 130], 2)],
  },
  {
    name: 'pane drag threshold 0',
    flow: with_({ paneDragThreshold: 0 }),
    steps: [...click(500, 100), ...drag([500, 100], [501, 100]), ...click(500, 100, 2)],
  },
  {
    name: 'pane drag threshold 10',
    flow: with_({ paneDragThreshold: 10 }),
    steps: [
      move(500, 100),
      down(500, 100),
      move(506, 108),
      move(500, 100),
      up(500, 100),
      down(500, 100),
      move(506, 109),
      up(506, 109),
    ],
  },
  {
    name: 'pan on scroll',
    flow: with_({ panOnScroll: true }),
    steps: [
      move(500, 200),
      wheel(500, 200, 100),
      wheel(500, 200, 50, 30),
      wheel(500, 200, -20),
      wait(100),
      wheel(500, 200, 10),
      wait(400),
      ...scroll(500, 200, 100, 40),
      // the end of a pan by drag waits too
      ...drag([500, 100], [540, 130]),
      wait(400),
    ],
  },
  {
    name: 'pan on scroll, vertical and faster',
    flow: with_({ panOnScroll: true, panOnScrollMode: 'vertical', panOnScrollSpeed: 2 }),
    steps: [move(500, 200), ...scroll(500, 200, 100, 40)],
  },
  {
    name: 'pan on scroll, horizontal',
    flow: with_({ panOnScroll: true, panOnScrollMode: 'horizontal' }),
    steps: [move(500, 200), ...scroll(500, 200, 100, 40), ...scroll(500, 200, 100)],
  },
  ...perSystem({
    name: 'pinch',
    flow: with_({ zoomActivationKeyCode: 'Meta' }),
    steps: [...pinch(300, 200, -100, -100, 50), ...pinch(300, 200, -5000, -100), ...pinch(300, 200, -100)],
  }),
  ...perSystem({
    name: 'pinch with pan on scroll',
    flow: with_({ panOnScroll: true, zoomActivationKeyCode: 'Meta' }),
    steps: [
      ...pinch(300, 200, -100, -100),
      ...pinch(300, 200, -5000, -100),
      // at the limit
      ...pinch(300, 200, -100),
      ...pinch(300, 200, 5000),
      ...pinch(300, 200, 100),
    ],
  }),
  { ...zoomKey('Control'), os: 'linux' },
  { ...zoomKey('Meta'), name: 'zoom activation key with pan on scroll on macOS', os: 'mac' },
  // macOS zooms ten times as far for a pinch
  {
    name: 'small pinch',
    os: 'mac',
    flow: with_({ zoomActivationKeyCode: 'Meta' }),
    steps: [...pinch(300, 200, -5, -5, 3)],
  },
  ...perSystem(shiftWheel),
  {
    name: 'double click at the zoom limit',
    flow: with_({ maxZoom: 1 }),
    steps: animated(doubleClick(500, 100), wait(400)),
  },
  ...perSystem({
    name: 'no zoom on pinch',
    flow: with_({ zoomOnPinch: false, zoomActivationKeyCode: 'Meta' }),
    steps: [...pinch(300, 200, -100), ...scroll(300, 200, -100)],
  }),
  ...perSystem({
    name: 'no zoom on scroll',
    flow: with_({ zoomOnScroll: false, zoomActivationKeyCode: 'Meta' }),
    steps: [move(300, 200), ...scroll(300, 200, -100), ...pinch(300, 200, -100)],
  }),
  ...perSystem({
    name: 'no prevent scrolling',
    flow: with_({ preventScrolling: false, zoomActivationKeyCode: 'Meta' }),
    steps: [move(300, 200), ...scroll(300, 200, 100), ...pinch(300, 200, -100)],
  }),
  {
    name: 'translate extent',
    flow: with_({
      translateExtent: [
        [0, 0],
        [1000, 800],
      ],
    }),
    steps: [
      ...drag([500, 100], [600, 200]),
      ...drag([500, 100], [400, 40]),
      ...drag([500, 100], [120, 50]),
      move(500, 100),
      ...scroll(500, 100, -100),
      ...scroll(500, 100, 500),
    ],
  },
  {
    name: 'translate extent with pan on scroll',
    flow: with_({
      panOnScroll: true,
      translateExtent: [
        [0, 0],
        [1000, 800],
      ],
    }),
    steps: [move(500, 200), ...scroll(500, 200, -100, -100), ...scroll(500, 200, 100)],
  },
  {
    name: 'min and max zoom',
    flow: with_({ minZoom: 0.25, maxZoom: 4 }),
    steps: [move(400, 300), ...scroll(400, 300, 5000, 5000), ...scroll(400, 300, -5000, -5000)],
  },
  {
    name: 'double click',
    flow: flow(),
    steps: [
      ...animated(doubleClick(500, 100), wait(400)),
      key('Shift', true),
      ...animated(doubleClick(500, 100), wait(400)),
      key('Shift', false),
    ],
  },
  {
    name: 'double click on a node and an edge',
    flow: flow(),
    steps: [...animated(doubleClick(150, 120), wait(400)), ...animated(doubleClick(150, 220), wait(400))],
  },
  {
    name: 'double click on a node that cannot be dragged',
    flow: with_({ nodesDraggable: false }),
    steps: [...animated(doubleClick(150, 120), wait(400)), ...drag([150, 120], [190, 150])],
  },
  {
    name: 'no zoom on double click',
    flow: with_({ zoomOnDoubleClick: false }),
    steps: [...doubleClick(500, 100), wait(400), ...doubleClick(150, 220), wait(400)],
  },
  {
    name: 'press while a double click zooms',
    flow: flow(),
    steps: cutOff(down(500, 100, 0, 3), up(500, 100, 0, 3)),
  },
  {
    name: 'drag while a double click zooms',
    flow: flow(),
    steps: cutOff(drag([500, 100], [540, 130])),
  },
  {
    name: 'wheel while a double click zooms',
    flow: flow(),
    steps: cutOff(wheel(500, 100, -100)),
  },
  {
    name: 'pan on scroll while a double click zooms',
    flow: with_({ panOnScroll: true }),
    steps: cutOff(wheel(500, 100, 100)),
  },
  {
    name: 'several wheel events at the translate extent',
    flow: with_({
      translateExtent: [
        [0, 0],
        [1000, 800],
      ],
    }),
    steps: [
      move(700, 100),
      wheel(700, 100, -200),
      wheel(700, 100, -200),
      wheel(700, 100, 300),
      // shifted by the extent, the point under the pointer is another one than at the start
      wheel(700, 100, -100),
      wheel(700, 100, -100),
      move(100, 500),
      wheel(100, 500, 100),
      wheel(100, 500, -100),
      wait(400),
      wheel(100, 500, -100),
      wait(400),
    ],
  },
  {
    name: 'pan activation key',
    flow: with_({ panOnDrag: false }),
    steps: [
      ...drag([500, 100], [540, 130]),
      move(150, 120),
      key(' ', true),
      down(150, 120),
      move(190, 160),
      up(190, 160),
      wait(400),
      ...scroll(190, 160, 100),
      key(' ', false),
      ...scroll(190, 160, 100),
    ],
  },
  {
    // the pane does not select while the key is held, so it reports the pointer
    name: 'pan activation key with selection on drag',
    flow: with_({ selectionOnDrag: true, panOnDrag: [1, 2] }),
    steps: [move(900, 100), key(' ', true), move(500, 100), move(510, 110), key(' ', false), move(520, 100), move(900, 100)],
  },
];

/** A node with other fields. */
const with__ = (id, x, y, fields) => ({ ...node(id, x, y), ...fields });
/** A parent without handles, as the built-in group. */
const group = (id, x, y, width, height) => ({ id, type: 'group', position: { x, y }, data: {}, width, height });
const only = (...defaultNodes) => ({ defaultNodes });
/** Meta, because Chromium on macOS opens the context menu for a click with Control. */
const multiSelect = { multiSelectionKeyCode: 'Meta' };
/**
 * A drag that stays at `to` while frames pass. It takes a second move there to start the auto pan.
 */
const rest = (from, to, ...frames) => {
  const [x, y] = to;
  return [move(...from), down(...from), move(x, y), move(x, y + 1), ...frames, up(x, y + 1)];
};

const autoPanNodes = () => only(node('dragged', 100, 100), node('remaining', 350, 250));
/** The nodes of `nodes/parent-extent-autopan` of the examples of xyflow. */
const childInParent = () =>
  only(
    group('parent', 80, 60, 320, 1000),
    with__('child', 60, 50, { parentId: 'parent', extent: 'parent', width: 80, height: 50, handles: [] })
  );

const nodeDrag = [
  {
    name: 'node drag threshold 10',
    flow: with_({ nodeDragThreshold: 10 }),
    steps: [
      ...drag([150, 120], [156, 128]),
      ...drag([150, 120], [156, 129]),
      move(200, 170),
    ],
  },
  {
    name: 'node drag threshold 0',
    flow: with_({ nodeDragThreshold: 0 }),
    steps: [...click(150, 120), ...drag([150, 320], [170, 330]), ...click(170, 330)],
  },
  {
    name: 'no selection on drag',
    flow: with_({ selectNodesOnDrag: false }),
    steps: [...click(150, 320), ...drag([150, 120], [190, 150]), ...click(190, 150)],
  },
  {
    name: 'several nodes',
    flow: { ...multiSelect, ...only(node('a', 100, 100), node('b', 100, 300), node('c', 400, 300)) },
    steps: [
      ...click(150, 120),
      ...holding('Meta', ...click(150, 320)),
      ...drag([150, 120], [190, 150]),
      // a node outside of the selection moves alone
      ...drag([450, 320], [480, 360]),
    ],
  },
  {
    name: 'snap to grid off the grid',
    flow: { ...multiSelect, snapToGrid: true, snapGrid: [20, 20], ...only(node('a', 103, 107), node('b', 251, 333)) },
    steps: [
      move(150, 120),
      down(150, 120),
      move(153, 121),
      move(154, 122),
      move(171, 137),
      up(171, 137),
      ...holding('Meta', ...click(300, 350)),
      move(310, 350),
      down(310, 350),
      move(319, 362),
      move(347, 391),
      up(347, 391),
    ],
  },
  {
    name: 'selection at the node extent',
    flow: {
      nodeExtent: [
        [0, 0],
        [500, 400],
      ],
      ...only(
        with__('a', 100, 100, { selected: true }),
        with__('b', 250, 200, { selected: true }),
        with__('c', 20, 300, {
          extent: [
            [0, 0],
            [200, 400],
          ],
        })
      ),
    },
    steps: [
      ...drag([150, 120], [700, 500]),
      ...drag([350, 340], [10, 10]),
      // its own extent wins over the one of the flow
      ...drag([70, 320], [600, 580]),
    ],
  },
  {
    name: 'sub flow',
    flow: {
      ...multiSelect,
      ...only(
        group('p', 50, 50, 400, 300),
        with__('inside', 20, 30, { parentId: 'p', extent: 'parent' }),
        with__('free', 200, 150, { parentId: 'p' })
      ),
    },
    steps: [
      ...drag([120, 100], [600, 500]),
      ...drag([300, 220], [600, 500]),
      // the parent takes its children along
      ...drag([80, 330], [100, 345]),
      // and a selected child stays with its selected parent
      ...holding('Meta', ...click(580, 500)),
      ...drag([100, 330], [130, 340]),
    ],
  },
  {
    name: 'expand parent',
    flow: only(
      group('p', 100, 100, 300, 200),
      with__('child', 20, 30, { parentId: 'p', expandParent: true }),
      with__('sibling', 150, 120, { parentId: 'p' })
    ),
    steps: [
      move(170, 150),
      down(170, 150),
      move(200, 175),
      move(500, 400),
      up(500, 400),
      move(500, 390),
      down(500, 390),
      move(490, 380),
      move(80, 90),
      up(80, 90),
    ],
  },
  {
    name: 'not draggable',
    flow: {
      defaultNodes: [with__('a', 100, 100, { draggable: false }), node('b', 100, 300)],
    },
    steps: [...drag([150, 120], [190, 150]), ...click(190, 150)],
  },
  {
    name: 'drag handle',
    flow: only(with__('a', 100, 100, { type: 'handled', dragHandle: '.drag-handle', handles: undefined })),
    steps: [...drag([180, 130], [220, 160]), ...drag([110, 110], [150, 145])],
  },
  {
    name: 'auto pan',
    flow: autoPanNodes(),
    steps: [
      ...click(150, 120),
      ...rest([150, 120], [796, 300], wait(64), wait(64)),
      ...rest([400, 300], [20, 20], wait(96)),
      wait(100),
    ],
  },
  {
    name: 'no auto pan',
    flow: { ...autoPanNodes(), autoPanOnNodeDrag: false },
    steps: [...rest([150, 120], [796, 300], wait(96))],
  },
  {
    name: 'auto pan speed',
    flow: { ...autoPanNodes(), autoPanSpeed: 30 },
    steps: [...rest([150, 120], [790, 590], wait(96))],
  },
  {
    name: 'auto pan against the translate extent',
    flow: {
      ...autoPanNodes(),
      translateExtent: [
        [0, 0],
        [800, 1200],
      ],
    },
    steps: [...rest([150, 120], [796, 590], wait(96))],
  },
  {
    name: 'deleted while dragged',
    flow: autoPanNodes(),
    steps: [
      ...click(150, 120),
      move(150, 120),
      down(150, 120),
      move(400, 300),
      move(796, 300),
      wait(64),
      ...press('Backspace'),
      wait(160),
      move(796, 301),
      wait(96),
      up(796, 301),
      wait(96),
    ],
  },
  {
    name: 'auto pan with a child at the side of its parent',
    flow: childInParent(),
    steps: [...rest([180, 135], [795, 595], wait(96))],
  },
  {
    name: 'auto pan with a child at a corner of its parent',
    flow: childInParent(),
    steps: [...rest([180, 135], [5, 5], wait(96))],
  },
  {
    name: 'auto pan with the parent',
    flow: childInParent(),
    steps: [...rest([100, 80], [795, 80], wait(96))],
  },
  {
    name: 'auto pan against the translate extent on both axes',
    flow: {
      ...autoPanNodes(),
      translateExtent: [
        [0, 0],
        [800, 600],
      ],
    },
    steps: [...rest([150, 120], [796, 590], wait(96))],
  },
  {
    // the first pan is for where the pointer was pressed
    name: 'auto pan from a press at the edge',
    flow: only(node('dragged', 720, 200), node('remaining', 100, 100)),
    steps: [move(780, 220), down(780, 220), move(770, 225), move(760, 230), wait(32), up(760, 230), wait(100)],
  },
  {
    name: 'multi selection key with node drag threshold 0',
    flow: { ...multiSelect, nodeDragThreshold: 0, ...only(node('a', 100, 100), node('b', 100, 300)) },
    steps: [...click(150, 120), ...holding('Meta', ...click(150, 320), ...click(150, 120))],
  },
  {
    name: 'multi selection key and a drag that moves nothing',
    flow: { ...multiSelect, snapToGrid: true, snapGrid: [20, 20], ...only(node('a', 100, 100), node('b', 100, 300)) },
    steps: [...click(150, 120), ...holding('Meta', ...drag([150, 120], [153, 121]), ...drag([150, 320], [153, 321]))],
  },
  {
    name: 'out of the pane',
    flow: { ...autoPanNodes(), autoPanOnNodeDrag: false },
    steps: [
      move(150, 120),
      down(150, 120),
      // a small move starts the drag, so that the node is under the pointer when it leaves
      move(155, 123),
      move(400, 300),
      move(900, 300),
      move(910, 310),
      move(600, 300),
      up(600, 300),
      // and without a drag
      move(900, 300),
      move(600, 300),
    ],
  },
  {
    name: 'onto an element over the pane',
    flow: { ...autoPanNodes(), autoPanOnNodeDrag: false },
    cover: { x: 500, y: 100, width: 200, height: 400 },
    steps: [
      move(150, 120),
      down(150, 120),
      move(155, 123),
      move(400, 300),
      move(600, 300),
      move(610, 310),
      move(450, 300),
      up(450, 300),
      // and without a drag
      move(600, 300),
      move(450, 300),
    ],
  },
  {
    name: 'parent extent without a parent',
    flow: only(with__('a', 100, 100, { extent: 'parent' })),
    steps: [move(150, 120), down(150, 120), move(152, 120), move(202, 160), up(202, 160)],
  },
];

/** A step, so that what was reported while React Flow mounted ends here. */
const look = [wait(400)];

const viewProps = [
  {
    name: 'default viewport below the minimum zoom',
    flow: with_({ defaultViewport: { x: 10, y: 20, zoom: 0.1 }, minZoom: 1 }),
    steps: look,
  },
  {
    name: 'default viewport above the maximum zoom',
    flow: with_({ defaultViewport: { x: 10, y: 20, zoom: 3 }, maxZoom: 1.5 }),
    steps: look,
  },
  {
    name: 'initial viewport',
    flow: with_({ defaultViewport: { x: 1.23, y: 9.87, zoom: 1.234 } }),
    steps: look,
  },
  {
    name: 'fit view',
    flow: { fitView: true, defaultNodes: [node('a', -500, -300), node('b', 900, 700)] },
    steps: look,
  },
  {
    name: 'fit view with a padding',
    flow: { fitView: true, fitViewOptions: { padding: '100px' }, maxZoom: 10, defaultNodes: [node('a', 100, 100)] },
    steps: look,
  },
  {
    name: 'translate extent at its corner',
    flow: with_({
      translateExtent: [
        [0, 0],
        [1200, 1200],
      ],
    }),
    steps: [...drag([600, 400], [700, 500]), ...drag([600, 400], [500, 300])],
  },
  {
    name: 'snap to grid',
    flow: { snapToGrid: true, snapGrid: [100, 100], defaultNodes: [node('a', 200, 200)] },
    steps: [move(250, 220), down(250, 220), move(315, 285), move(380, 350), up(380, 350)],
  },
  {
    name: 'node extent',
    flow: {
      nodeExtent: [
        [0, 0],
        [300, 300],
      ],
      defaultNodes: [node('a', 500, 500)],
    },
    steps: [move(250, 280), down(250, 280), move(550, 580), up(550, 580)],
  },
];

/** Selected nodes, the first one gets the focus. */
const arrows = (flow, ...keys) => ({ flow, steps: [focus('a'), ...keys] });
const selected = (id, x, y, fields) => with__(id, x, y, { selected: true, ...fields });

const keyboardMove = [
  {
    name: 'two nodes off the grid and a node extent',
    ...arrows(
      {
        snapToGrid: true,
        snapGrid: [20, 20],
        nodeExtent: [
          [0, 0],
          [360, 380],
        ],
        ...only(selected('a', 103, 107), selected('b', 251, 333)),
      },
      ...press('ArrowRight'),
      ...press('ArrowDown'),
      ...holding('Shift', ...press('ArrowLeft'))
    ),
  },
  {
    name: 'one node at the node extent',
    ...arrows(
      {
        nodeExtent: [
          [0, 0],
          [362, 400],
        ],
        ...only(selected('a', 100, 100), selected('b', 258, 200)),
      },
      ...press('ArrowRight'),
      ...press('ArrowRight'),
      ...holding('Shift', ...press('ArrowUp'))
    ),
  },
  {
    name: 'selected parent and child',
    ...arrows(
      only(
        { ...group('a', 50, 50, 400, 300), selected: true },
        selected('child', 20, 30, { parentId: 'a', extent: 'parent' }),
        node('other', 500, 400),
        selected('fixed', 600, 100, { draggable: false })
      ),
      ...press('ArrowRight'),
      ...press('ArrowDown')
    ),
  },
  {
    name: 'arrow key into the edge of a parent',
    ...arrows(
      only(
        group('p', 100, 100, 300, 200),
        selected('a', 196, 100, { parentId: 'p', expandParent: true })
      ),
      ...press('ArrowRight')
    ),
  },
  {
    name: 'arrow key on a node that is not selected',
    ...arrows(only(node('a', 100, 100), selected('b', 100, 300)), ...press('ArrowRight')),
  },
  {
    name: 'arrow key on a selected node that is not draggable',
    ...arrows(only(selected('a', 100, 100, { draggable: false }), selected('b', 100, 300)), ...press('ArrowRight')),
  },
];

/** Centers of the handles of the nodes of `triple`. */
const HANDLE = {
  aIn: [150, 101],
  aOut: [150, 139],
  bIn: [150, 301],
  bOut: [150, 339],
  cIn: [450, 301],
  cOut: [450, 339],
};
const triple = (props) => ({
  defaultNodes: [node('a', 100, 100), node('b', 100, 300), node('c', 400, 300)],
  defaultEdges: [],
  ...props,
});
/** A drag from `from` through every other point, released at the last one. */
const path = (from, ...points) => [
  move(...from),
  down(...from),
  ...points.map((point) => move(...point)),
  up(...points.at(-1)),
];
/** `c` is replaced by a node with another kind of handles. */
const custom = (type, props) =>
  triple({
    defaultNodes: [node('a', 100, 100), node('b', 100, 300), with__('c', 400, 300, { type, handles: undefined })],
    ...props,
  });
const reconnectable = (props) =>
  triple({
    edgesReconnectable: true,
    defaultEdges: [{ id: 'a-b', source: 'a', target: 'b' }],
    ...props,
  });

const connect = [
  {
    name: 'connect two nodes',
    flow: triple(),
    steps: [...path(HANDLE.aOut, [151, 139], [300, 200], HANDLE.cIn), ...path(HANDLE.bIn, [200, 250], HANDLE.aOut)],
  },
  {
    name: 'connection radius',
    flow: triple(),
    steps: [
      // 25 and 20 from the handle point. Beside the new edge: if one appears under the pointer,
      // Chromium moves the mouse by itself at a time that the page clock does not control.
      ...path(HANDLE.aOut, [300, 200], [465, 280]),
      ...path(HANDLE.aOut, [300, 200], [462, 284]),
    ],
  },
  {
    name: 'connection radius 60',
    flow: triple({ connectionRadius: 60 }),
    steps: [...path(HANDLE.aOut, [450, 350], [450, 245], [500, 270])],
  },
  {
    name: 'connection radius 0',
    flow: triple({ connectionRadius: 0 }),
    steps: [...path(HANDLE.aOut, [300, 200], [450, 299]), ...path(HANDLE.aOut, [300, 200], HANDLE.cIn)],
  },
  {
    name: 'connection drag threshold 10',
    flow: triple({ connectionDragThreshold: 10 }),
    steps: [...path(HANDLE.aOut, [156, 147]), wait(400), ...path(HANDLE.aOut, [157, 148], [300, 200])],
  },
  {
    name: 'strict mode',
    flow: triple(),
    steps: [...path(HANDLE.aOut, [300, 200], HANDLE.bOut), ...path(HANDLE.bIn, [200, 200], HANDLE.aIn)],
  },
  {
    name: 'loose mode',
    flow: triple({ connectionMode: 'loose' }),
    steps: [
      ...path(HANDLE.aOut, [300, 200], HANDLE.bOut),
      ...path(HANDLE.bIn, [200, 200], HANDLE.cIn),
      ...path(HANDLE.cOut, [450, 320], HANDLE.cOut),
    ],
  },
  {
    name: 'is valid connection',
    flow: triple({ isValidConnection: 'not to c' }),
    steps: [
      ...path(HANDLE.aOut, [300, 200], HANDLE.cIn),
      ...path(HANDLE.aOut, [300, 200], HANDLE.bIn),
    ],
  },
  {
    // a drag asks the handle where it starts, two clicks the one of the second click
    name: 'handle that refuses',
    flow: custom('refusing'),
    steps: [
      ...path(HANDLE.cOut, [300, 200], HANDLE.bIn),
      ...click(...HANDLE.aOut),
      ...click(...HANDLE.cIn),
      ...click(...HANDLE.cOut),
      ...click(...HANDLE.bIn),
    ],
  },
  {
    name: 'node that is not connectable',
    flow: triple({
      defaultNodes: [node('a', 100, 100), node('b', 100, 300), with__('c', 400, 300, { connectable: false })],
    }),
    steps: [...path(HANDLE.aOut, [300, 200], HANDLE.cIn), ...path(HANDLE.cOut, [300, 200], HANDLE.aIn)],
  },
  ...['off', 'no start', 'no end'].map((type) => ({
    name: `handles with ${type}`,
    flow: custom(type),
    steps: [
      ...path(HANDLE.aOut, [300, 200], [450, 300]),
      // 339, because the browser does not count the lower edge of a node as part of it
      ...path([450, 339], [300, 200], HANDLE.aIn),
      ...click(450, 339),
    ],
  })),
  {
    name: 'handles with ids',
    flow: custom('sides', { connectionMode: 'loose' }),
    steps: [
      ...path(HANDLE.aOut, [300, 200], [400, 320]),
      ...path(HANDLE.aOut, [300, 200], [500, 320]),
      ...path([500, 320], [300, 200], HANDLE.bIn),
    ],
  },
  {
    name: 'default edge options',
    flow: triple({ defaultEdgeOptions: { animated: true, type: 'step' } }),
    steps: [...path(HANDLE.aOut, [300, 200], HANDLE.cIn)],
  },
  {
    name: 'connection drag threshold 0',
    flow: triple({
      connectionDragThreshold: 0,
      // the target of `e` is within the radius of the source of `a`
      defaultNodes: [node('a', 100, 100), node('e', 100, 154), node('c', 400, 300)],
    }),
    steps: [...click(...HANDLE.aOut), ...path(HANDLE.aOut, [300, 200], HANDLE.cIn)],
  },
  {
    name: 'connection radius 0 over a handle that cannot be the end',
    flow: triple({ connectionRadius: 0 }),
    steps: [...path(HANDLE.aOut, [300, 200], HANDLE.bOut), ...path(HANDLE.aOut, [300, 200], HANDLE.aOut)],
  },
  {
    name: 'click connect',
    flow: triple(),
    steps: [
      ...click(...HANDLE.aOut),
      ...click(...HANDLE.cIn),
      // clicking a node does not cancel
      ...click(...HANDLE.aOut),
      ...click(130, 320),
      ...click(...HANDLE.bIn),
      // clicking the source handle again ends it
      ...click(...HANDLE.bOut),
      ...click(...HANDLE.bOut),
      // and so does a handle that does not fit
      ...click(...HANDLE.bOut),
      ...click(...HANDLE.cOut),
      ...click(...HANDLE.cIn),
    ],
  },
  {
    name: 'pane click cancels a click connection',
    flow: triple(),
    steps: [...click(...HANDLE.aOut), ...click(600, 100), ...click(...HANDLE.cIn)],
  },
  {
    name: 'panning keeps a click connection',
    flow: triple(),
    steps: [...click(...HANDLE.aOut), ...drag([600, 100], [640, 130]), ...click(490, 331)],
  },
  {
    name: 'selecting keeps a click connection',
    flow: triple(),
    steps: [
      ...click(...HANDLE.aOut),
      ...holding('Shift', ...drag([600, 100], [640, 130])),
      ...click(...HANDLE.cIn),
    ],
  },
  // click-connect-selection of the examples of xyflow
  {
    name: 'pane click cancels a click connection with selection on drag',
    flow: triple({ panOnDrag: false, selectionOnDrag: true }),
    steps: [...click(...HANDLE.aOut), ...click(600, 100), ...click(...HANDLE.cIn)],
  },
  {
    name: 'a selection on drag keeps a click connection',
    flow: triple({ panOnDrag: false, selectionOnDrag: true }),
    steps: [...click(...HANDLE.aOut), ...drag([600, 100], [640, 130]), ...click(...HANDLE.cIn)],
  },
  {
    name: 'a dropped or returned connection is no click',
    flow: custom('no end'),
    steps: [
      ...path(HANDLE.aOut, [300, 200], [600, 100]),
      ...path([450, 340], [530, 420], [450, 340]),
      ...click(600, 100),
      // the source handle stays clickable and a second click ends the connection
      ...click(450, 340),
      ...click(450, 340),
      ...click(450, 340),
    ],
  },
  {
    name: 'no connect on click',
    flow: triple({ connectOnClick: false }),
    steps: [...click(...HANDLE.aOut), ...click(...HANDLE.cIn)],
  },
  {
    name: 'reconnect the target',
    flow: reconnectable(),
    steps: [...path([150, 290], [300, 200], HANDLE.cIn)],
  },
  {
    name: 'reconnect the source',
    flow: reconnectable(),
    steps: [...path([150, 150], [300, 200], HANDLE.cOut)],
  },
  {
    name: 'reconnect to nothing',
    flow: reconnectable(),
    steps: [...path([150, 290], [300, 200], [600, 100]), ...path([150, 290], [300, 200], HANDLE.cOut)],
  },
  {
    name: 'reconnect radius 30',
    flow: reconnectable({ reconnectRadius: 30 }),
    steps: [...path([150, 250], [300, 200], HANDLE.cIn)],
  },
  {
    name: 'auto pan while connecting',
    flow: triple(),
    steps: [...rest(HANDLE.aOut, [796, 300], wait(96)), wait(100)],
  },
  {
    name: 'no auto pan while connecting',
    flow: triple({ autoPanOnConnect: false }),
    steps: [...rest(HANDLE.aOut, [796, 300], wait(96))],
  },
  {
    // `c` pans away from the resting pointer, the connection of the last move stays
    name: 'drop on a handle that pans away',
    flow: triple({ defaultNodes: [node('a', 100, 100), node('c', 740, 300)] }),
    steps: [...path(HANDLE.aOut, [300, 200], [790, 290]).slice(0, -1), wait(32), up(790, 290), wait(100)],
  },
  {
    // `c` pans under the resting pointer, which does not look for it
    name: 'a handle that pans under the pointer',
    flow: triple({ defaultNodes: [node('a', 100, 100), node('c', 800, 300)] }),
    steps: [...path(HANDLE.aOut, [300, 200], [796, 290]).slice(0, -1), wait(64), up(796, 290), wait(100)],
  },
  {
    name: 'interaction disabled',
    flow: with_({
      nodesDraggable: false,
      nodesConnectable: false,
      elementsSelectable: false,
      zoomOnScroll: false,
      zoomOnDoubleClick: false,
    }),
    steps: [
      ...click(130, 120),
      ...click(150, 220),
      ...drag([130, 120], [230, 220]),
      ...path([150, 339], [150, 250], [150, 101]),
      move(700, 500),
      ...scroll(700, 500, -100),
      ...doubleClick(700, 500),
      wait(400),
    ],
  },
  {
    name: 'interaction enabled',
    flow: flow(),
    steps: [...click(130, 120), ...click(150, 220), ...path(HANDLE.bOut, [150, 250], HANDLE.aIn)],
  },
];

/** `a` and `b` side by side, `c` and `d` below them, edges from top to bottom. */
const square = (props) => ({
  defaultNodes: [node('a', 100, 100), node('b', 300, 100), node('c', 100, 300), node('d', 300, 300)],
  defaultEdges: [
    { id: 'a-c', source: 'a', target: 'c' },
    { id: 'b-d', source: 'b', target: 'd' },
  ],
  ...props,
});
/** A selection box around `a` and half of `b`, one around both, and one in the other direction. */
const boxes = [
  ...drag([80, 80], [320, 160]),
  ...drag([60, 60], [420, 170]),
  ...drag([420, 250], [80, 80]),
];
const shiftBoxes = [...holding('Shift', ...boxes), ...click(600, 100)];
/** `a` and `b` overlap. */
const overlap = (props) => ({
  defaultNodes: [node('a', 100, 100), node('b', 150, 120)],
  defaultEdges: [],
  ...props,
});
/** `a-b` and `d-c` cross at (250, 220). */
const crossing = (props) => ({
  defaultNodes: [node('a', 100, 100), node('b', 300, 300), node('c', 100, 300), node('d', 300, 100)],
  defaultEdges: [
    { id: 'a-b', source: 'a', target: 'b' },
    { id: 'd-c', source: 'd', target: 'c' },
  ],
  ...props,
});
const crossingSteps = [...click(171, 180), ...click(250, 220), ...click(600, 100), ...click(250, 220)];
/** One vertical edge from `a` to `b`, its middle is (150, 220). */
const oneEdge = (fields, props) => ({
  ...flow(),
  defaultEdges: [{ id: 'a-b', source: 'a', target: 'b', ...fields }],
  ...props,
});

const selection = [
  {
    name: 'selection box released outside the pane',
    // where it is released there is a node that the pane does not show
    flow: square({ autoPanOnSelection: false, defaultNodes: [node('a', 780, 300)], defaultEdges: [] }),
    steps: holding('Shift', ...drag([500, 200], [850, 320])),
  },
  {
    name: 'selection box released on an element over the pane',
    flow: square({ defaultNodes: [node('a', 520, 200)], defaultEdges: [] }),
    cover: { x: 500, y: 100, width: 200, height: 400 },
    steps: holding('Shift', ...drag([400, 80], [570, 220])),
  },
  {
    name: 'pane press released outside the pane',
    flow: square({ panOnDrag: false }),
    steps: [...click(130, 120), ...drag([700, 500], [900, 500])],
  },
  {
    name: 'pane press released on an element over the pane',
    flow: square({ panOnDrag: false }),
    cover: { x: 500, y: 100, width: 200, height: 400 },
    steps: [...click(130, 120), ...drag([450, 300], [550, 300])],
  },
  {
    name: 'press on a node that does not drag, released outside the pane',
    flow: square({ panOnDrag: false, nodesDraggable: false }),
    steps: [...click(130, 120), ...drag([350, 120], [900, 120])],
  },
  {
    name: 'press on a node that does not drag, released on an element over the pane',
    flow: square({ panOnDrag: false, nodesDraggable: false }),
    cover: { x: 500, y: 100, width: 200, height: 400 },
    steps: [...click(130, 120), ...drag([350, 120], [550, 120])],
  },
  {
    name: 'auto pan while selecting',
    // `in` is in the box from its first move
    flow: square({ defaultNodes: [node('in', 600, 220)], defaultEdges: [] }),
    steps: holding('Shift', ...rest([500, 200], [796, 300], wait(96))),
  },
  {
    name: 'press and release on one node',
    flow: with_({ nodesDraggable: false, panOnDrag: false }),
    // the handle of the source starts at 135 in the browser
    steps: [...drag([150, 134], [150, 137]), ...click(600, 100), ...drag([150, 137], [150, 134])],
  },
  {
    name: 'press on a node and release on its handle',
    // within the threshold, so the node does not move
    flow: with_({ nodeDragThreshold: 5 }),
    steps: drag([150, 134], [150, 137]),
  },
  {
    name: 'double click on a handle of a node that does not drag',
    flow: with_({ nodesDraggable: false }),
    steps: [...doubleClick(150, 139), wait(400)],
  },
  { name: 'selection with a key', flow: square(), steps: shiftBoxes },
  { name: 'partial selection', flow: square({ selectionMode: 'partial' }), steps: shiftBoxes },
  {
    name: 'selection key released while selecting',
    flow: square(),
    steps: [key('Shift', true), move(80, 80), down(80, 80), move(200, 150), key('Shift', false), move(420, 170), up(420, 170)],
  },
  { name: 'selection on drag', flow: square({ selectionOnDrag: true, panOnDrag: [1, 2] }), steps: boxes },
  {
    name: 'selection on drag, middle button pans',
    flow: square({ selectionOnDrag: true, panOnDrag: [1, 2] }),
    steps: drag([500, 200], [540, 240], 1),
  },
  { name: 'selection on drag and pan on drag', flow: square({ selectionOnDrag: true }), steps: drag([80, 80], [420, 170]) },
  {
    name: 'selection on drag and pan on the left button',
    flow: square({ selectionOnDrag: true, panOnDrag: [0, 1] }),
    steps: [...drag([80, 80], [420, 170]), ...holding('Shift', ...drag([50, 50], [460, 210]))],
  },
  {
    name: 'other selection key',
    flow: square({ selectionKeyCode: 'Alt' }),
    steps: [...holding('Alt', ...drag([80, 80], [420, 170])), ...holding('Shift', ...drag([500, 200], [540, 240]))],
  },
  { name: 'no selection key', flow: square({ selectionKeyCode: null }), steps: holding('Shift', ...drag([80, 80], [420, 170])) },
  {
    name: 'multi selection key',
    flow: square(multiSelect),
    steps: [
      ...click(130, 120),
      ...holding(
        'Meta',
        ...click(330, 120),
        ...click(150, 220),
        ...click(350, 220),
        ...click(130, 120),
        ...click(350, 220)
      ),
      ...click(130, 320),
    ],
  },
  {
    name: 'a selection box replaces the selection',
    flow: square(),
    steps: [...click(130, 320), ...holding('Shift', ...drag([80, 80], [420, 170]))],
  },
  {
    name: 'selection rectangle',
    flow: square(),
    steps: [
      ...holding('Shift', ...drag([80, 80], [420, 170])),
      // the middle button pans through it
      ...drag([250, 120], [290, 160], 1),
      ...click(290, 160, 2),
      ...click(600, 400),
    ],
  },
  {
    name: 'drag of the selection rectangle',
    flow: square(),
    steps: [...holding('Shift', ...drag([80, 80], [420, 170])), move(250, 120), down(250, 120), move(290, 160), move(300, 180), up(300, 180)],
  },
  {
    name: 'not selectable node',
    flow: square({ defaultNodes: [with__('a', 100, 100, { selectable: false }), node('b', 300, 100), node('c', 100, 300), node('d', 300, 300)] }),
    steps: [...click(130, 120), ...holding('Shift', ...drag([80, 80], [420, 170]))],
  },
  {
    name: 'released outside a node that does not drag',
    flow: with_({ nodesDraggable: false }),
    steps: drag([197, 120], [208, 120]),
  },
  { name: 'released outside a node that drags', flow: flow(), steps: drag([197, 120], [208, 120]) },
  {
    name: 'elevated node',
    flow: overlap(),
    steps: [...click(120, 110), ...click(180, 130), ...click(600, 100), ...click(180, 130)],
  },
  {
    name: 'no elevated node',
    flow: overlap({ elevateNodesOnSelect: false }),
    steps: [...click(120, 110), ...click(180, 130)],
  },
  {
    name: 'a selected node with an edge is deleted',
    flow: flow(),
    steps: [...click(130, 120), ...press('Backspace')],
  },
  {
    name: 'the selection moves from an edge to a node and back',
    flow: flow(),
    steps: [...click(150, 220), ...click(130, 120), ...click(150, 220), ...click(600, 100)],
  },
  { name: 'elevated edge', flow: crossing(), steps: crossingSteps },
  { name: 'no elevated edge', flow: crossing({ elevateEdgesOnSelect: false }), steps: crossingSteps },
  { name: 'edge and Backspace', flow: oneEdge(), steps: [...click(150, 220), ...press('Backspace')] },
  { name: 'not deletable edge', flow: oneEdge({ deletable: false }), steps: [...click(150, 220), ...press('Backspace')] },
  { name: 'not selectable edge', flow: oneEdge({ selectable: false }), steps: click(150, 220) },
  { name: 'hidden edge', flow: oneEdge({ hidden: true }), steps: click(150, 220) },
  // the default width of 20 ends 10 from the path
  { name: 'interaction width', flow: oneEdge(), steps: [...click(165, 220), ...click(158, 220)] },
  { name: 'interaction width 40', flow: oneEdge({ interactionWidth: 40 }), steps: click(165, 220) },
  // the stroke of the edge, which is above its nodes, ends with its path
  {
    name: 'beyond the end of an edge',
    flow: oneEdge({ zIndex: 10, interactionWidth: 40 }),
    steps: click(150, 132),
  },
  {
    name: 'edges above a parent',
    flow: {
      defaultNodes: [
        node('outside', 200, 40),
        group('parent', 60, 120, 320, 340),
        with__('one', 40, 40, { parentId: 'parent' }),
        with__('two', 40, 220, { parentId: 'parent' }),
      ],
      defaultEdges: [
        { id: 'child', source: 'one', target: 'two' },
        { id: 'outside', source: 'outside', target: 'two' },
      ],
    },
    // one click on each edge, both inside of the parent
    steps: [...click(150, 240), ...click(200, 210), ...click(80, 400)],
  },
  {
    name: 'z index of an edge',
    flow: {
      defaultNodes: [node('a', 100, 100), node('b', 100, 400), node('middle', 100, 240)],
      defaultEdges: [{ id: 'a-b', source: 'a', target: 'b', zIndex: 10 }],
    },
    steps: click(150, 260),
  },
  {
    name: 'z index 0 of an edge',
    flow: {
      defaultNodes: [node('a', 100, 100), node('b', 100, 400), node('middle', 100, 240)],
      defaultEdges: [{ id: 'a-b', source: 'a', target: 'b' }],
    },
    steps: click(150, 260),
  },
];

// methods of the instance without a duration
const call = (method, ...args) => ({ type: 'call', method, args });
const viewportCalls = [
  {
    name: 'instant viewport calls',
    flow: flow(),
    steps: [
      call('setViewport', { x: 20, y: 30, zoom: 1.5 }),
      call('setViewport', { x: 20, y: 30, zoom: 1.5 }),
      call('zoomTo', 1),
      call('zoomIn'),
      call('zoomOut'),
      call('setCenter', 100, 50, { zoom: 0.8 }),
      call('fitBounds', { x: 0, y: 0, width: 200, height: 100 }),
      call('fitView'),
      wait(200),
    ],
  },
  {
    name: 'viewport calls with panOnScroll',
    flow: with_({ panOnScroll: true }),
    steps: [call('zoomTo', 2), wait(100), wait(100)],
  },
];

/** `a` of `flow` as a custom node whose upper half is a child with the classes of `type`. */
const nodrag = (props, fields) => {
  const { defaultNodes, defaultEdges } = flow();
  const { defaultNodes: [a, ...others] = defaultNodes, ...rest } = props ?? {};
  return { defaultNodes: [{ ...a, type: 'nodrag', ...fields }, ...others], defaultEdges, ...rest };
};
/** An edge above `a` that crosses its child at x 150. */
const crossingEdge = () => {
  const { defaultNodes } = nodrag();
  return {
    defaultNodes: [...defaultNodes, node('s', 100, 0), node('t', 100, 200)],
    defaultEdges: [{ id: 's-t', source: 's', target: 't', zIndex: 1 }],
  };
};
/** On the child, on the rest of `a` and on the pane. */
const CHILD = [150, 110];
const BODY = [150, 130];
const PANE_AT = [400, 200];

const nodragChild = [
  { name: 'click on a nodrag child', flow: nodrag(), steps: [...click(...CHILD), ...click(...PANE_AT), ...click(...CHILD)] },
  {
    name: 'drag from a nodrag child',
    flow: nodrag(),
    steps: [...drag(CHILD, BODY), ...click(...PANE_AT), ...drag(CHILD, PANE_AT), ...drag(BODY, CHILD)],
  },
  { name: 'double click on a nodrag child', flow: nodrag(), steps: doubleClick(...CHILD) },
  {
    name: 'other buttons on a nodrag child',
    flow: nodrag({ panOnDrag: [0, 1, 2] }),
    steps: [...click(...CHILD, 2), ...drag(CHILD, PANE_AT, 1)],
  },
  {
    name: 'click on a nodrag child without a drag threshold',
    flow: nodrag({ nodeDragThreshold: 0 }),
    steps: click(...CHILD),
  },
  {
    name: 'selection key from a nodrag child',
    flow: nodrag(),
    steps: [move(...CHILD), ...holding('Shift', drag(CHILD, [250, 350]))],
  },
  {
    name: 'edge above a nodrag child',
    flow: crossingEdge(),
    steps: [move(...PANE_AT), ...click(...CHILD), ...click(...PANE_AT)],
  },
  {
    name: 'handle on the border of a nodrag child',
    flow: nodrag({ defaultEdges: [] }, { type: 'filled', handles: undefined }),
    steps: [...click(150, 139), ...click(400, 200), ...drag([150, 139], [150, 301])],
  },
  {
    // `nopan` as the port's `.occlude()`, which also keeps the pointer from the pane
    name: 'nodrag nopan child of a node that is not draggable',
    flow: nodrag({}, { type: 'nopan', draggable: false }),
    steps: [...drag(CHILD, PANE_AT), ...doubleClick(...CHILD)],
  },
  {
    name: 'node over a nodrag child',
    flow: nodrag({ defaultNodes: [node('a', 100, 100), node('b', 160, 80)], defaultEdges: [] }, {}),
    steps: [...click(180, 110), ...click(...PANE_AT), ...drag([180, 110], [300, 220])],
  },
  {
    // `b` is drawn first, so the child of `a` is above it
    name: 'nodrag child that reaches out of its node',
    flow: {
      defaultNodes: [node('b', 100, 150), { ...node('a', 100, 100), type: 'reaching' }],
      defaultEdges: [],
    },
    steps: [
      ...click(150, 145),
      ...click(...PANE_AT),
      ...drag([150, 160], PANE_AT),
      ...click(...PANE_AT),
      ...click(150, 160),
    ],
  },
  {
    name: 'selection box that ends on a nodrag child out of its node',
    flow: {
      defaultNodes: [node('b', 100, 150), { ...node('a', 100, 100), type: 'reaching' }],
      defaultEdges: [],
    },
    // too small to select a node, whose rectangle would take the pointer
    steps: [move(90, 200), ...holding('Shift', drag([90, 200], [150, 160]))],
  },
];

/** `keyboard.spec.ts` and the deleting of `nodes.spec.ts`, with the props of their pages. */
const general = { selectionKeyCode: 'Shift', multiSelectionKeyCode: 'Alt', zoomOnScroll: false, zoomActivationKeyCode: 'Meta' };
const deleting = { deleteKeyCode: 'd', multiSelectionKeyCode: 's' };
const paneDrag = drag([600, 450], [550, 400]);
/** `steps` with `events` once the pointer is where they start: the press or wheel then releases. */
const after = ([first, ...steps], ...events) => [first, ...events, ...steps];
const keys = [
  {
    name: 'the first drag after a lost keyup pans instead of selecting',
    flow: with_(general),
    steps: [
      ...after(paneDrag, lost('Shift', 'ShiftLeft', { shiftKey: true })),
      ...holding('Shift', move(200, 200), move(400, 300)),
    ],
  },
  {
    name: 'a wheel event releases the zoom activation key',
    flow: with_(general),
    steps: [move(400, 300), lost('Meta', 'MetaLeft', { metaKey: true }), ...scroll(400, 300, 100), ...scroll(400, 300, 100)],
  },
  {
    name: 'a click releases the multi selection key',
    flow: with_(general),
    steps: [...after(click(150, 120), lost('Alt', 'AltLeft', { altKey: true })), ...click(150, 320)],
  },
  {
    name: 'a key press releases the pan activation key',
    flow: with_({ zoomOnScroll: false, panOnDrag: [1], panActivationKeyCode: 'Control' }),
    steps: [move(600, 450), lost('Control', 'ControlLeft', { ctrlKey: true }), ...press('a'), ...paneDrag],
  },
  {
    name: 'a click releases the key when its modifier is not pressed anymore',
    flow: with_({ selectionKeyCode: 'Meta+s' }),
    steps: [
      ...after(
        click(600, 100),
        lost('Meta', 'MetaLeft', { metaKey: true }),
        lost('s', 'KeyS', { metaKey: true })
      ),
      ...paneDrag,
      ...holding('Meta', holding('s', ...drag([50, 50], [460, 210]))),
    ],
  },
  {
    name: 'a key press releases a lost Shift before Backspace deletes',
    flow: flow(),
    steps: [...click(150, 120), lost('Shift', 'ShiftLeft', { shiftKey: true }), ...press('Backspace')],
  },
  {
    name: 'deleting a node and its edges',
    flow: with_(deleting),
    steps: [...click(150, 120), ...press('d')],
  },
  {
    name: 'deletable=false prevents deletion',
    flow: with_({ ...deleting, defaultNodes: [with__('a', 100, 100, { deletable: false }), node('b', 100, 300)] }),
    steps: [...click(150, 120), ...press('d')],
  },
  ...['Delete', 'Backspace'].map((name) => ({
    name: `${name} of a list deletes`,
    flow: with_({ deleteKeyCode: ['Delete', 'Backspace'] }),
    steps: [...click(150, 120), ...press(name)],
  })),
  {
    name: 'a combination deletes',
    flow: with_({ deleteKeyCode: 'Shift+A' }),
    steps: [...click(150, 120), ...press('a'), ...holding('Shift', press('A'))],
  },
  {
    name: 'held keys pan, zoom and select more',
    flow: with_({ ...general, panOnDrag: [1], panActivationKeyCode: 'p' }),
    steps: [
      ...click(150, 120),
      ...holding('Alt', click(150, 320)),
      move(600, 450),
      ...holding('p', paneDrag),
      ...paneDrag,
      move(400, 300),
      ...holding('Meta', scroll(400, 300, 100)),
      ...scroll(400, 300, 100),
    ],
  },
  {
    // the menu takes the keyup
    name: 'a context menu releases the pan activation key',
    flow: with_({ panOnDrag: [1] }),
    steps: [move(600, 450), key(' ', true), ...click(600, 450, 2), ...paneDrag, key(' ', false)],
  },
  {
    name: 'no key codes',
    flow: with_({ deleteKeyCode: null, selectionKeyCode: null, multiSelectionKeyCode: null, panOnDrag: false }),
    steps: [
      ...click(150, 120),
      ...press('Backspace'),
      ...holding('Meta', ...click(150, 320)),
      ...holding('Shift', ...drag([50, 50], [460, 210])),
    ],
  },
];

/** Tab, Enter, Space and Escape on nodes and edges. A step also records which of them has the focus. */
const tab = press('Tab');
const tabs = (count) => Array(count).fill(tab);
const backTab = holding('Shift', tab);
const multi = (fields) => with_({ multiSelectionKeyCode: 'Alt', ...fields });
const focusing = [
  // edges come before nodes, and selecting raises a node without moving it in the order
  { name: 'tab and shift tab', flow: flow(), steps: [...tabs(3), ...backTab, ...backTab, ...tab, ...press('Enter'), ...tab] },
  { name: 'Enter and Escape on a node', flow: flow(), steps: [...tabs(2), ...press('Enter'), ...press('Enter'), ...press('Escape'), ...tab] },
  { name: 'Space on a node', flow: flow(), steps: [...tabs(2), ...press(' '), ...press(' ')] },
  { name: 'Escape on an unselected node', flow: flow(), steps: [...tabs(2), ...press('Escape')] },
  { name: 'Enter and Escape on an edge', flow: flow(), steps: [...tab, ...press('Enter'), ...press('Escape'), ...tab] },
  { name: 'Escape on an unselected edge', flow: flow(), steps: [...tab, ...press('Escape'), ...tab] },
  {
    name: 'Escape on an edge also unselects the nodes',
    flow: multi(),
    steps: [...click(150, 120), ...holding('Alt', click(150, 220)), ...press('Escape')],
  },
  {
    name: 'Enter with the multi selection key unselects',
    flow: multi(),
    steps: [...tabs(2), ...press('Enter'), ...holding('Alt', press('Enter')), ...tab],
  },
  {
    name: 'only one node is focusable',
    flow: with_({
      nodesFocusable: false,
      edgesFocusable: false,
      defaultNodes: [node('a', 100, 100), with__('b', 100, 300, { focusable: true })],
    }),
    steps: [...tab, ...press('Enter'), ...click(150, 120)],
  },
  {
    name: 'a node and an edge that are not focusable',
    flow: with_({
      defaultNodes: [with__('a', 100, 100, { focusable: false }), node('b', 100, 300)],
      defaultEdges: [{ id: 'a-b', source: 'a', target: 'b', focusable: false }],
    }),
    steps: [...tab, ...press('Enter')],
  },
  { name: 'default edge options that are not focusable', flow: with_({ defaultEdgeOptions: { focusable: false } }), steps: [...tab] },
  {
    name: 'elements that are not selectable',
    flow: with_({ elementsSelectable: false }),
    steps: [...tab, ...press('Enter'), ...tab, ...press(' '), ...press('Escape'), ...tab],
  },
  {
    name: 'no keyboard accessibility',
    flow: with_({ disableKeyboardA11y: true }),
    steps: [...tab, ...press('Enter'), ...tab, ...press(' '), ...press('Enter'), ...press('Escape'), ...tab],
  },
  {
    name: 'a click focuses',
    flow: flow(),
    steps: [...click(150, 120), ...tab, ...click(150, 220), ...press('Escape'), ...click(150, 320), ...click(600, 100), ...tab],
  },
  {
    name: 'a multi selection click that unselects takes the focus away',
    flow: multi(),
    steps: [...click(150, 120), ...holding('Alt', click(150, 120)), ...tab],
  },
  {
    name: 'deleting the focused node',
    flow: with_({ deleteKeyCode: 'd' }),
    steps: [...click(150, 120), ...press('d'), ...tab, ...press('Enter'), ...press('d')],
  },
  {
    name: 'deleting the focused node in the middle',
    flow: triple({ deleteKeyCode: 'd' }),
    steps: [...click(150, 320), ...press('d'), ...tab],
  },
  {
    name: 'shift tab after deleting the focused node in the middle',
    flow: triple({ deleteKeyCode: 'd' }),
    steps: [...click(150, 320), ...press('d'), ...backTab],
  },
  // the box is not a press on the node: React Flow focuses its selection rectangle instead
  {
    name: 'a selection box that starts on a node',
    flow: triple(),
    steps: [...holding('Shift', drag([150, 120], [520, 360])), ...press('ArrowRight'), ...press('Enter')],
  },
  {
    name: 'a selection box that starts on the focused node takes the focus from it',
    flow: triple(),
    steps: [...tabs(1), ...holding('Shift', drag([150, 120], [520, 360])), ...press('ArrowRight'), ...press(' ')],
  },
  {
    name: 'a selection box from the pane while a node has the focus',
    flow: triple(),
    steps: [...click(150, 120), ...holding('Shift', drag([80, 260], [520, 360])), ...press('ArrowRight')],
  },
  {
    name: 'a click with the selection key leaves the focus where it is',
    flow: triple(),
    steps: [...tabs(1), ...holding('Shift', click(150, 320)), ...tab],
  },
  { name: 'a press on a handle focuses its node', flow: flow(), steps: [...drag([150, 141], [400, 400]), ...tab] },
  { name: 'a press on the end of an edge focuses the edge', flow: reconnectable(), steps: [...drag([150, 291], [400, 400]), ...tab] },
];

/** `autoPanOnNodeFocus`: only the keyboard brings a focused node that is wholly outside into view. */
const spread = (nodes, props) => with_({ defaultNodes: nodes, defaultEdges: [], ...props });
const outside = (props) => spread([node('a', 100, 100), node('b', 1500, 300)], props);
const panning = [
  { name: 'tab to a node outside the view and back', flow: outside(), steps: [...tabs(2), ...backTab] },
  {
    name: 'tab to nodes at the border of the view',
    // `b` shows a strip of 1px, `c` only touches the border
    flow: spread([node('a', 100, 100), node('b', 799, 200), node('c', 800, 400)]),
    steps: [...tabs(3)],
  },
  {
    name: 'tab to a node outside a zoomed view',
    flow: spread([node('a', 100, 100), node('b', 1700, 300)], { defaultViewport: { x: 10, y: 20, zoom: 0.5 } }),
    steps: [...tabs(2)],
  },
  {
    name: 'tab to a child node outside the view',
    // React Flow centres on `position`, which is relative to the parent
    flow: spread([node('p', 200, 1000), with__('c', 1500, 100, { parentId: 'p' })]),
    steps: [...tabs(2)],
  },
  { name: 'no auto pan on node focus', flow: outside({ autoPanOnNodeFocus: false }), steps: [...tabs(2)] },
  { name: 'no auto pan without keyboard accessibility', flow: outside({ disableKeyboardA11y: true }), steps: [...tabs(2)] },
  {
    name: 'a click on a node outside the view',
    // its handle reaches 3px into the view
    flow: spread([node('a', 100, 601)]),
    steps: [...click(150, 599), ...press('Enter')],
  },
];

/**
 * Roles, names and descriptions, and the live message. A step also records them as the DOM has them.
 * `chrome` adds the controls and the minimap.
 */
const named = [node('a', 100, 100), node('b', 100, 300), node('c', 300, 300)];
const links = [
  { id: 'plain', source: 'a', target: 'b' },
  { id: 'named', source: 'a', target: 'c', ariaLabel: 'from the first' },
  { id: 'nameless', source: 'b', target: 'c', ariaLabel: null },
  { id: 'empty', source: 'c', target: 'a', ariaLabel: '' },
];
const names = (props) => ({ defaultNodes: [with__('a', 100, 100, { ariaLabel: 'First' }), ...named.slice(1)], defaultEdges: links, ...props });
const roles = [with__('a', 100, 100, { ariaRole: 'button', ariaLabel: 'First' }), node('b', 100, 300)];
/** `a` alone, selected and focused. */
const moving = (props, one = node('a', 0, 0)) => ({
  flow: { defaultNodes: [one], ...props },
  steps: [focus(one.id), ...press('Enter'), ...press('ArrowRight'), ...press('ArrowDown')],
});
const spoken = [
  { name: 'names and descriptions', flow: names(), chrome: true, steps: [move(500, 100)] },
  {
    name: 'elements that are not focusable and have a role',
    flow: names({
      nodesFocusable: false,
      edgesFocusable: false,
      defaultNodes: roles,
      defaultEdges: [{ id: 'a-b', source: 'a', target: 'b' }, { id: 'b-a', source: 'b', target: 'a', ariaRole: 'button' }],
    }),
    steps: [move(500, 100)],
  },
  {
    name: 'default edge options with a role and a name',
    flow: names({
      defaultEdgeOptions: { ariaRole: 'link', ariaLabel: 'shared' },
      defaultEdges: links.slice(0, 3),
    }),
    steps: [move(500, 100)],
  },
  { name: 'names without keyboard accessibility', flow: names({ disableKeyboardA11y: true }), steps: [move(500, 100)] },
  {
    name: 'texts of the app',
    flow: names({
      ariaLabelConfig: {
        'node.a11yDescription.default': 'A node.',
        'edge.a11yDescription.default': 'An edge.',
        'controls.ariaLabel': 'Panel',
        'controls.zoomIn.ariaLabel': 'Closer',
        'controls.zoomOut.ariaLabel': 'Closer',
        'controls.fitView.ariaLabel': 'All',
        'controls.interactive.ariaLabel': 'Lock',
        'minimap.ariaLabel': 'Map',
      },
    }),
    chrome: true,
    steps: [move(500, 100)],
  },
  { name: 'announces a node that the keys move', ...moving() },
  {
    name: 'announces a clamped and truncated position',
    // -2.5 is announced as -2
    ...moving({ snapToGrid: true, snapGrid: [2.5, 2.5], nodeExtent: [[-10, -10], [102.5, 100]] }, node('a', -5, 100)),
  },
  {
    name: 'announces the absolute position of a child node',
    flow: { defaultNodes: [node('p', 200, 100), with__('c', 10, 20, { parentId: 'p' })] },
    steps: [focus('c'), ...press('Enter'), ...press('ArrowLeft'), ...holding('Shift', press('ArrowUp'))],
  },
  {
    name: 'announces a move that the app does not apply',
    flow: { nodes: [with__('a', 0, 0, { selected: true })] },
    steps: [focus('a'), ...press('ArrowRight')],
  },
  {
    name: 'no announcement for a node that is not selected or from the pane',
    flow: { defaultNodes: [node('a', 0, 0), node('b', 0, 200)] },
    steps: [focus('a'), ...press('ArrowRight'), ...click(50, 220), ...click(600, 500), ...press('ArrowRight')],
  },
];

/** One finger, see `touch.json`. */
const touched = (phase, x, y) => ({ type: 'touch', phase, x, y });
/**
 * A finger that goes down at `from`, through every other point, and up. Chromium sends no
 * `touchmove` within 15px of the start, the port none within the 8px of gpui: keep moves out of
 * between.
 */
const swipe = (from, ...points) => [
  touched('start', ...from),
  ...points.map((point) => touched('move', ...point)),
  touched('end', ...points.at(-1)),
];
const tap = (x, y) => [touched('start', x, y), touched('end', x, y)];
const reserved = { selectionOnDrag: true, panOnDrag: [1, 2] };
const touch = [
  { name: 'touch drag of a node', flow: flow(), steps: swipe([150, 120], [174, 136], [198, 152], [222, 168]) },
  {
    name: 'touch drag within the node drag threshold',
    flow: with_({ nodeDragThreshold: 30 }),
    steps: swipe([150, 120], [153, 120], [170, 120], [190, 120]),
  },
  { name: 'touch connects two handles', flow: triple(), steps: swipe(HANDLE.aOut, [200, 200], HANDLE.cIn) },
  { name: 'touch pans the pane', flow: flow(), steps: swipe([500, 400], [501, 400], [480, 380], [420, 320]) },
  {
    name: 'touch pans when the primary button is reserved for selecting',
    flow: with_(reserved),
    steps: swipe([600, 450], [580, 430], [560, 410], [520, 370]),
  },
  {
    name: 'touch selects with the selection key down',
    flow: with_(reserved),
    steps: holding('Shift', swipe([600, 450], [350, 300], [90, 90])),
  },
  // nothing is recorded after a box: React Flow then reports a `SelectionEnd` for every later touch
  {
    name: 'tap on the pane does not unselect while the primary button is reserved for selecting',
    flow: with_(reserved),
    steps: [...tap(150, 120), wait(600), ...tap(600, 100)],
  },
  {
    name: 'touch selects when nothing pans',
    flow: with_({ selectionOnDrag: true, panOnDrag: false }),
    steps: swipe([600, 450], [350, 300], [50, 50]),
  },
  { name: 'touch on the pane when nothing pans', flow: with_({ panOnDrag: false }), steps: swipe([500, 400], [450, 350]) },
  {
    name: 'touch drag of an edge and of a node that is not draggable',
    flow: { ...flow(), defaultNodes: [node('a', 100, 100), with__('b', 100, 300, { draggable: false })] },
    steps: [...swipe([150, 220], [200, 250], [220, 260]), ...swipe([150, 320], [200, 350])],
  },
  {
    name: 'touch drag of an edge end',
    flow: reconnectable(),
    steps: swipe([150, 148], [250, 200], HANDLE.cIn),
  },
  {
    name: 'taps',
    flow: flow(),
    steps: [...tap(150, 120), wait(600), ...tap(150, 220), wait(600), ...tap(500, 400)],
  },
  { name: 'double tap on the pane', flow: flow(), steps: [...tap(500, 400), ...animated(tap(500, 400), [wait(600)])] },
  { name: 'double tap on a node', flow: flow(), steps: [...tap(150, 120), ...tap(150, 120), wait(600)] },
  // the limits of d3-zoom: under 10px, within 500ms from the start of the first tap, both on the pane
  { name: 'double tap 12px apart', flow: flow(), steps: [...tap(500, 400), ...animated(tap(512, 400), [wait(600)])] },
  {
    name: 'double tap on the pane just in time',
    flow: flow(),
    steps: [...tap(500, 400), wait(430), ...animated(tap(500, 400), [wait(600)])],
  },
  { name: 'taps on two handles', flow: triple(), steps: [...tap(...HANDLE.aOut), wait(600), ...tap(...HANDLE.cIn)] },
];

/** More elements than are near the view, edges first: `a` to `h` 400 apart, each connected to the next. */
const many = () => {
  const ids = [...'abcdefgh'];
  return {
    defaultNodes: ids.map((id, at) => node(id, 100 + 400 * at, 100)),
    defaultEdges: ids.slice(1).map((target, at) => ({ id: `${ids[at]}-${target}`, source: ids[at], target })),
    autoPanOnNodeFocus: false,
  };
};
const backTabs = (count) => Array(count).fill(backTab);
const remove = (id) => call('deleteElements', { nodes: [{ id }] });
const manyElements = [
  { name: 'tab and shift tab through elements outside the view', flow: many(), steps: [...tabs(15), ...backTabs(14)] },
  {
    name: 'leaving to an element beside the flow and coming back',
    flow: many(),
    steps: [...tabs(16), ...backTab, ...backTab, ...tab, ...tab],
  },
  {
    name: 'adding and deleting elements while one outside the view has the focus',
    // the focus is on `f`
    flow: many(),
    steps: [
      ...tabs(13),
      call('addNodes', [node('i', 3300, 100)]),
      ...tabs(3),
      remove('h'),
      ...backTab,
      ...tab,
      remove('i'),
      ...backTab,
      ...tab,
    ],
  },
];

const areas = {
  touch: touch.map((one) => ({ ...one, touch: true })),
  aria: spoken.map((one) => ({ ...one, focus: true, aria: true })),
  'node-focus': panning.map((one) => ({ ...one, focus: true })),
  focus: focusing.map((one) => ({ ...one, focus: true })),
  'large-focus': manyElements.map((one) => ({ ...one, focus: true, beside: true })),
  keys,
  selection,
  connect,
  'keyboard-move': keyboardMove,
  'view-props': viewProps,
  nodrag: nodragChild,
  'viewport-calls': viewportCalls,
  'pan-zoom': [
    {
      name: 'pane pan',
      flow: flow(),
      steps: [
        move(500, 100),
        down(500, 100),
        // within the threshold
        move(501, 100),
        move(520, 130),
        move(600, 180),
        up(600, 180),
        // and back, then a click that does not move
        down(600, 180),
        move(560, 150),
        up(560, 150),
        move(500, 100),
        down(500, 100),
        up(500, 100),
      ],
    },
    {
      name: 'wheel zoom',
      flow: flow(),
      steps: [
        move(300, 200),
        wheel(300, 200, -100),
        wheel(300, 200, -100),
        wait(200),
        move(500, 400),
        wheel(500, 400, 300),
        wait(200),
        // to the maximum and the minimum zoom
        move(200, 150),
        wheel(200, 150, -2000),
        // at the limit: reported while the wheel move runs, ignored after it
        wheel(200, 150, -100),
        wait(200),
        move(700, 500),
        wheel(700, 500, 5000),
        wait(200),
        wheel(700, 500, 100),
        wait(200),
        move(400, 300),
        key('Shift', true),
        wheel(400, 300, -100),
        key('Shift', false),
        wait(200),
      ],
    },
    ...panZoom,
  ],
  'node-drag': [
    {
      name: 'node drag',
      flow: flow(),
      steps: [
        move(150, 120),
        down(150, 120),
        // within the threshold
        move(151, 120),
        move(190, 150),
        move(253, 187),
        up(253, 187),
      ],
    },
    {
      // the drag starts on the node, then the pointer is away from it and back
      name: 'node drag and hover',
      flow: flow(),
      steps: [
        move(150, 120),
        down(150, 120),
        move(155, 123),
        move(250, 200),
        move(252, 201),
        up(252, 201),
      ],
    },
    ...nodeDrag,
  ],
};

/* ---------------------------------------------------------------- the page */

/** Runs in the page. Only callbacks that the port has an event for. */
function app() {
  const React = require('react');
  const { createRoot } = require('react-dom/client');
  const { ReactFlow, Handle, Controls, MiniMap } = require('./dist/index.js');

  window.log = [];
  window.wheels = [];
  window.pointerMoves = 0;
  addEventListener('pointermove', () => window.pointerMoves++, { capture: true, passive: true });
  addEventListener('wheel', (event) => window.wheels.push(event), { capture: true, passive: true });

  // copied at once, React Flow may change the objects later
  const report = (name, payload) => window.log.push(structuredClone({ name, ...payload }));
  const moved = ({ id, position }) => ({ id, position });
  const callbacks = {};
  const on = (name, payload = () => ({})) => {
    callbacks[`on${name}`] = (...args) => report(name, payload(...args));
  };

  on('Error', (id) => ({ id }));
  // of an added node only the id: the replay has the node from the call
  const change = (one) => (one.type === 'add' ? { type: 'add', id: one.item.id } : one);
  on('NodesChange', (changes) => ({ changes: changes.toArray().map(change) }));
  on('EdgesChange', (changes) => ({ changes: changes.toArray() }));
  for (const name of ['PaneMouseEnter', 'PaneMouseMove', 'PaneMouseLeave', 'PaneScroll']) on(name);
  const ids = (elements) => elements.map(({ id }) => id);
  on('SelectionChange', ({ nodes, edges }) => ({ nodes: ids(nodes), edges: ids(edges) }));
  on('NodesDelete', (nodes) => ({ nodes: ids(nodes) }));
  on('EdgesDelete', (edges) => ({ edges: ids(edges) }));
  for (const name of ['NodeClick', 'NodeDoubleClick', 'NodeContextMenu', 'NodeMouseEnter', 'NodeMouseMove', 'NodeMouseLeave']) {
    on(name, (_, node) => ({ node: node.id }));
  }
  for (const name of ['EdgeClick', 'EdgeDoubleClick', 'EdgeContextMenu', 'EdgeMouseEnter', 'EdgeMouseMove', 'EdgeMouseLeave']) {
    on(name, (_, edge) => ({ edge: edge.id }));
  }
  for (const name of ['NodeDragStart', 'NodeDrag', 'NodeDragStop']) {
    on(name, (_, node, nodes) => ({ node: moved(node), nodes: nodes.map(moved) }));
  }
  for (const name of ['SelectionDragStart', 'SelectionDrag', 'SelectionDragStop', 'SelectionContextMenu']) {
    on(name, (_, nodes) => ({ nodes: nodes.map(moved) }));
  }
  for (const name of ['SelectionStart', 'SelectionEnd', 'PaneClick', 'PaneContextMenu']) on(name);
  for (const name of ['MoveStart', 'Move', 'MoveEnd']) on(name, (_, viewport) => ({ viewport }));
  on('ViewportChange', (viewport) => ({ viewport }));

  const handleRef = (handle) => handle && { nodeId: handle.nodeId, id: handle.id, type: handle.type };
  const connectionOf = ({ source, sourceHandle, target, targetHandle }) => ({ source, sourceHandle, target, targetHandle });
  const state = ({ isValid, from, fromHandle, fromNode, fromPosition, to, toHandle, toNode, toPosition, pointer }) => ({
    isValid,
    fromNode: fromNode?.id,
    fromPosition,
    toNode: toNode?.id,
    toPosition,
    pointer,
    from,
    fromHandle: handleRef(fromHandle),
    to,
    toHandle: toHandle && { ...handleRef(toHandle), x: toHandle.x, y: toHandle.y },
  });
  // `onConnect` also gets `defaultEdgeOptions`, which the port leaves out on purpose, see `FlowEvent::Connect`
  on('Connect', (connection) => ({ connection: connectionOf(connection) }));
  on('ConnectStart', (_, handle) => ({ handle: { nodeId: handle.nodeId, id: handle.handleId, type: handle.handleType } }));
  on('ConnectEnd', (_, end) => ({ state: state(end) }));
  on('ClickConnectStart', (_, handle) => ({ handle: { nodeId: handle.nodeId, id: handle.handleId, type: handle.handleType } }));
  on('ClickConnectEnd', (_, end) => ({ state: state(end) }));
  on('Reconnect', (edge, connection) => ({ edge: edge.id, connection: connectionOf(connection) }));
  on('ReconnectStart', (_, edge, handleType) => ({ edge: edge.id, handleType }));
  on('ReconnectEnd', (_, edge, handleType, end) => ({ edge: edge.id, handleType, state: state(end) }));
  on('Delete', ({ nodes, edges }) => ({
    nodes: nodes.map(({ id }) => id),
    edges: edges.map(({ id }) => id),
  }));

  // a node that only its drag handle drags
  const fill = (className, width, height) =>
    React.createElement('div', { className, style: { width, height } });
  const handled = () =>
    React.createElement('div', { style: { width: '100%', height: '100%' } }, fill('drag-handle', 20, 20));
  // nodes whose handles differ from the built-in ones
  const withHandles = (...handles) => () =>
    React.createElement(
      'div',
      { style: { width: '100%', height: '100%' } },
      handles.map((handle, index) => React.createElement(Handle, { key: index, ...handle }))
    );
  const top = { type: 'target', position: 'top' };
  const bottom = { type: 'source', position: 'bottom' };
  const both = (flag) => withHandles({ ...top, [flag]: false }, { ...bottom, [flag]: false });
  const child = (className) => () =>
    React.createElement('div', { style: { width: '100%', height: '100%' } }, fill(className, '100%', 20));
  // handles on the border of a child that fills the node
  const filled = () =>
    React.createElement(
      'div',
      { style: { width: '100%', height: '100%' } },
      fill('nodrag', '100%', '100%'),
      React.createElement(Handle, top),
      React.createElement(Handle, bottom)
    );
  // a child that lies below the node
  const reaching = () =>
    React.createElement('div', {
      className: 'nodrag',
      style: { position: 'absolute', top: 20, width: '100%', height: 60 },
    });
  const nodeTypes = {
    reaching,
    handled,
    filled,
    nodrag: child('nodrag'),
    nopan: child('nodrag nopan'),
    refusing: withHandles(
      { ...top, isValidConnection: () => false },
      { ...bottom, isValidConnection: () => false }
    ),
    off: both('isConnectable'),
    'no start': both('isConnectableStart'),
    'no end': both('isConnectableEnd'),
    sides: withHandles({ type: 'source', position: 'left', id: 'l' }, { type: 'source', position: 'right', id: 'r' }),
  };

  window.mount = (flow, chrome) =>
    createRoot(document.getElementById('root')).render(
      React.createElement(ReactFlow, {
        nodeTypes,
        // the port draws none by default, and the link would cover the pane
        proOptions: { hideAttribution: true },
        ...flow,
        ...(flow.isValidConnection && { isValidConnection: ({ target }) => target !== 'c' }),
        ...callbacks,
        onInit: (instance) => (window.instance = instance),
      }, chrome && [React.createElement(Controls, { key: 'controls' }), React.createElement(MiniMap, { key: 'minimap' })])
    );
}

async function bundle() {
  const pnpm = `${ref}/node_modules/.pnpm`;
  const esbuild = readdirSync(pnpm).find((name) => name.startsWith('esbuild@'));
  const { build } = createRequire(import.meta.url)(`${pnpm}/${esbuild}/node_modules/esbuild`);
  const result = await build({
    stdin: { contents: `(${app})()`, resolveDir: `${ref}/packages/react` },
    bundle: true,
    write: false,
    define: { 'process.env.NODE_ENV': '"production"' },
    logLevel: 'error',
  });
  return result.outputFiles[0].text;
}

const script = await bundle();
const style = readFileSync(`${ref}/packages/react/dist/style.css`, 'utf8');
const { chromium } = createRequire(`${ref}/tests/playwright/package.json`)('@playwright/test');
const browser = await chromium.launch();

/** Waits in real time, the clock of the page stands still. */
async function until(page, name, what, condition, arg) {
  const deadline = Date.now() + PATIENCE;
  while (!(await page.evaluate(condition, arg))) {
    if (Date.now() > deadline) throw new Error(`${name}: no ${what} after ${PATIENCE} ms`);
  }
}

/** Runs in the page. What a screen reader gets, `null` for an attribute that is not there. */
function ariaOf() {
  const element = (element) => ({
    role: element.getAttribute('role'),
    roledescription: element.getAttribute('aria-roledescription'),
    label: element.getAttribute('aria-label'),
    description: document.getElementById(element.getAttribute('aria-describedby'))?.textContent ?? null,
  });
  const all = (selector) => [...document.querySelectorAll(selector)];
  const controls = document.querySelector('.react-flow__controls');
  return {
    edges: all('.react-flow__edge').map(element),
    nodes: all('.react-flow__node').map(element),
    live: document.querySelector('[aria-live]')?.textContent ?? null,
    ...(controls && {
      controls: {
        label: controls.getAttribute('aria-label'),
        buttons: all('.react-flow__controls button').map((button) => button.getAttribute('aria-label')),
      },
      minimap: document.querySelector('.react-flow__minimap title')?.textContent ?? null,
    }),
  };
}

async function record({ name, flow, os, cover, beside, focus, aria, chrome, touch, steps }) {
  const page = await browser.newPage({ viewport: WINDOW, userAgent: AGENTS[os ?? 'linux'], hasTouch: !!touch });
  // Playwright's own touchscreen only taps
  const cdp = touch && (await page.context().newCDPSession(page));
  const errors = [];
  page.on('pageerror', (error) => errors.push(error));
  await page.clock.install({ time: 0 });
  await page.setContent(
    `<style>${style} body { margin: 0 } #root { width: ${PANE.width}px; height: ${PANE.height}px }</style><div id="root"></div>`
  );
  await page.addScriptTag({ content: script });
  if (cover) {
    await page.evaluate(({ x, y, width, height }) => {
      const element = document.body.appendChild(document.createElement('div'));
      element.style.cssText = `position: fixed; left: ${x}px; top: ${y}px; width: ${width}px; height: ${height}px; z-index: 10`;
    }, cover);
  }
  if (beside) {
    // after the flow in the order of Tab
    await page.evaluate(() => (document.body.appendChild(document.createElement('button')).id = 'beside'));
  }
  await page.evaluate(([flow, chrome]) => window.mount(flow, chrome), [flow, chrome]);
  await page.locator('.react-flow__node').first().waitFor();
  await page.clock.pauseAt(10_000);
  await page.clock.runFor(1000);
  // The measurement of the mount is not part of the gesture. `ResizeObserver` does not follow the
  // clock of the page, so wait for what it reports.
  await until(page, name, 'measurement of the nodes', () =>
    window.log.some((event) => event.changes?.some(({ type }) => type === 'dimensions'))
  );
  // nor what follows from it, like the end of `fitView`
  await page.clock.runFor(1000);
  await page.evaluate(() => (window.log = []));

  const buttons = ['left', 'middle', 'right'];
  const edgesNow = () =>
    page.evaluate(() =>
      window.instance.getEdges().map(({ id, source, sourceHandle, target, targetHandle, type, animated }) => ({
        id,
        source,
        sourceHandle,
        target,
        targetHandle,
        type,
        animated,
      }))
    );
  let edges = JSON.stringify(await edgesNow());
  const recorded = [];
  let pointer;
  for (let input of steps.flat()) {
    const { animated, interrupted, ...step } = input;
    input = step;
    if (input.type === 'move') {
      pointer = input;
      await page.mouse.move(input.x, input.y);
    } else if (input.type === 'touch') {
      const before = await page.evaluate(() => window.pointerMoves);
      await cdp.send('Input.dispatchTouchEvent', {
        type: { start: 'touchStart', move: 'touchMove', end: 'touchEnd' }[input.phase],
        touchPoints: input.phase === 'end' ? [] : [{ x: input.x, y: input.y, id: 0 }],
      });
      // Chromium holds moves back until its next frame, which does not follow the clock of the page
      if (input.phase === 'move') {
        await until(page, name, 'pointer move', (before) => window.pointerMoves > before, before);
      }
    } else if (['down', 'up', 'wheel'].includes(input.type) && (input.x !== pointer?.x || input.y !== pointer?.y)) {
      // moving here would report events that the replay does not cause
      throw new Error(`${name}: move to ${input.x},${input.y} before ${input.type}`);
    } else if (input.type === 'down' || input.type === 'up') {
      await page.mouse[input.type]({ button: buttons[input.button], clickCount: input.count });
    } else if (input.type === 'wheel') {
      const before = await page.evaluate(() => window.wheels.length);
      await page.mouse.wheel(input.deltaX, input.deltaY);
      // `wheel` does not wait for the page
      await until(page, name, 'wheel event', (before) => window.wheels.length > before, before);
      input = await page.evaluate(() => {
        const { clientX: x, clientY: y, deltaX, deltaY, deltaMode, ctrlKey, shiftKey, defaultPrevented } =
          window.wheels.at(-1);
        return { type: 'wheel', x, y, deltaX, deltaY, deltaMode, ctrlKey, shiftKey, prevented: defaultPrevented };
      });
    } else if (input.type === 'call') {
      // not awaited: the promise of `fitView` waits for a frame
      await page.evaluate(({ method, args }) => void window.instance[method](...args), input);
      // `ResizeObserver` does not follow the clock of the page, as at the mount
      if (input.method === 'addNodes') {
        await until(page, name, 'measurement of the new nodes', () =>
          window.log.some((event) => event.changes?.some(({ type }) => type === 'dimensions'))
        );
      }
    } else if (input.type === 'focus') {
      await page.locator(`[data-id="${input.node}"]`).focus();
    } else if (input.type === 'lost') {
      // Playwright would report the modifier as held in every following mouse event
      await page.evaluate(
        ({ key, code, modifiers }) =>
          void document.dispatchEvent(new KeyboardEvent('keydown', { key, code, bubbles: true, ...modifiers })),
        input
      );
    } else if (input.type === 'key') {
      await page.keyboard[input.down ? 'down' : 'up'](input.key);
    } else {
      await page.clock.runFor(input.ms);
    }
    if (input.type !== 'wait') await page.clock.runFor(FRAME);
    const result = await page.evaluate((focus) => ({
      events: window.log.splice(0),
      viewport: window.instance.getViewport(),
      ...(focus && {
        focused:
          document.activeElement?.id === 'beside'
            ? 'beside'
            : (document.activeElement?.closest('.react-flow__node, .react-flow__edge')?.dataset.id ?? null),
      }),
    }), focus);
    if (aria) result.aria = await page.evaluate(ariaOf);
    const after = await edgesNow();
    const changed = JSON.stringify(after) !== edges;
    edges = JSON.stringify(after);
    recorded.push({ input, ...(animated && { animated }), ...(interrupted && { interrupted }), ...result, ...(changed && { edges: after }) });
  }
  await page.close();
  if (errors.length) throw errors[0];
  return { name, flow, ...(os && { os }), ...(cover && { cover }), ...(beside && { beside }), ...(chrome && { chrome }), steps: recorded };
}

const check = process.argv.includes('--check');
mkdirSync(folder, { recursive: true });
let differs = false;
for (const [area, cases] of Object.entries(areas)) {
  // every case has its own page and clock
  const recorded = [];
  const queue = cases.entries();
  const worker = async () => {
    for (const [index, one] of queue) recorded[index] = await record(one);
  };
  await Promise.all(Array.from({ length: 4 }, worker));
  const text = `${JSON.stringify(recorded, null, 1)}\n`;
  const file = new URL(`${area}.json`, folder);
  if (!check) writeFileSync(file, text);
  else if (readFileSync(file, 'utf8') !== text) {
    const old = JSON.parse(readFileSync(file, 'utf8'));
    console.error(`${area}.json differs`);
    recorded.forEach(({ name, steps }, index) => {
      const before = old[index]?.steps ?? [];
      const at = steps.findIndex((step, at) => JSON.stringify(step) !== JSON.stringify(before[at]));
      if (at >= 0) console.error(`${name}, step ${at}\n  file ${JSON.stringify(before[at])}\n  now  ${JSON.stringify(steps[at])}`);
    });
    differs = true;
  }
}
await browser.close();
process.exit(differs ? 1 : 0);
