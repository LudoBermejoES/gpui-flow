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
// macOS. A case with `os: 'mac'` is recorded and replayed only there.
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
    { type: 'target', position: 'top', x: 47, y: -3, width: 6, height: 6 },
    { type: 'source', position: 'bottom', x: 47, y: 37, width: 6, height: 6 },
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
const wait = (ms) => ({ type: 'wait', ms });
/**
 * Steps of a transition. d3 and the port do not take the same frames, so the replay only compares
 * which events the run of animated steps had and where it ended.
 */
const animated = (...steps) => steps.flat().map((step) => ({ ...step, animated: true }));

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
  {
    name: 'pinch',
    flow: with_({ zoomActivationKeyCode: 'Meta' }),
    steps: [...pinch(300, 200, -100, -100, 50), ...pinch(300, 200, -5000, -100), ...pinch(300, 200, -100)],
  },
  {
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
  },
  {
    name: 'zoom activation key with pan on scroll',
    flow: with_({ panOnScroll: true }),
    steps: [move(300, 200), key('Control', true), wheel(300, 200, -100), key('Control', false), wait(400)],
  },
  {
    name: 'no zoom on pinch',
    flow: with_({ zoomOnPinch: false, zoomActivationKeyCode: 'Meta' }),
    steps: [...pinch(300, 200, -100), ...scroll(300, 200, -100)],
  },
  {
    name: 'no zoom on scroll',
    flow: with_({ zoomOnScroll: false, zoomActivationKeyCode: 'Meta' }),
    steps: [move(300, 200), ...scroll(300, 200, -100), ...pinch(300, 200, -100)],
  },
  {
    name: 'no prevent scrolling',
    flow: with_({ preventScrolling: false, zoomActivationKeyCode: 'Meta' }),
    steps: [move(300, 200), ...scroll(300, 200, 100), ...pinch(300, 200, -100)],
  },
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
    steps: [...doubleClick(500, 100), wait(400)],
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

const areas = {
  'view-props': viewProps,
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
  ],
};

/* ---------------------------------------------------------------- the page */

/** Runs in the page. Only callbacks that the port has an event for. */
function app() {
  const React = require('react');
  const { createRoot } = require('react-dom/client');
  const { ReactFlow } = require('./dist/index.js');

  window.log = [];
  window.wheels = [];
  addEventListener('wheel', (event) => window.wheels.push(event), { capture: true, passive: true });

  // copied at once, React Flow may change the objects later
  const report = (name, payload) => window.log.push(structuredClone({ name, ...payload }));
  const moved = ({ id, position }) => ({ id, position });
  const callbacks = {};
  const on = (name, payload = () => ({})) => {
    callbacks[`on${name}`] = (...args) => report(name, payload(...args));
  };

  on('NodesChange', (changes) => ({ changes: changes.toArray() }));
  on('EdgesChange', (changes) => ({ changes: changes.toArray() }));
  for (const name of ['NodeClick', 'NodeDoubleClick', 'NodeContextMenu', 'NodeMouseEnter', 'NodeMouseLeave']) {
    on(name, (_, node) => ({ node: node.id }));
  }
  for (const name of ['EdgeClick', 'EdgeDoubleClick', 'EdgeContextMenu', 'EdgeMouseEnter', 'EdgeMouseLeave']) {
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

  window.mount = (flow) =>
    createRoot(document.getElementById('root')).render(
      React.createElement(ReactFlow, {
        ...flow,
        ...callbacks,
        onInit: (instance) => (window.instance = instance),
      })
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

async function record({ name, flow, os, steps }) {
  const page = await browser.newPage({ viewport: WINDOW, userAgent: AGENTS[os ?? 'linux'] });
  const errors = [];
  page.on('pageerror', (error) => errors.push(error));
  await page.clock.install({ time: 0 });
  await page.setContent(
    `<style>${style} body { margin: 0 } #root { width: ${PANE.width}px; height: ${PANE.height}px }</style><div id="root"></div>`
  );
  await page.addScriptTag({ content: script });
  await page.evaluate((flow) => window.mount(flow), flow);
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
  const recorded = [];
  let pointer;
  for (let input of steps.flat()) {
    const { animated, ...step } = input;
    input = step;
    if (input.type === 'move') {
      pointer = input;
      await page.mouse.move(input.x, input.y);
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
    } else if (input.type === 'key') {
      await page.keyboard[input.down ? 'down' : 'up'](input.key);
    } else {
      await page.clock.runFor(input.ms);
    }
    if (input.type !== 'wait') await page.clock.runFor(FRAME);
    const result = await page.evaluate(() => ({
      events: window.log.splice(0),
      viewport: window.instance.getViewport(),
    }));
    recorded.push({ input, ...(animated && { animated }), ...result });
  }
  await page.close();
  if (errors.length) throw errors[0];
  return { name, flow, ...(os && { os }), steps: recorded };
}

const check = process.argv.includes('--check');
mkdirSync(folder, { recursive: true });
let differs = false;
for (const [area, cases] of Object.entries(areas)) {
  const recorded = [];
  for (const one of cases) recorded.push(await record(one));
  const text = `${JSON.stringify(recorded, null, 1)}\n`;
  const file = new URL(`${area}.json`, folder);
  if (!check) writeFileSync(file, text);
  else if (readFileSync(file, 'utf8') !== text) {
    console.error(`${area}.json differs`);
    differs = true;
  }
}
await browser.close();
process.exit(differs ? 1 : 0);
