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
import { mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { reference } from './reference.mjs';

const ref = reference();
const folder = new URL('../crates/gpui-flow/src/tests/recorded/', import.meta.url);

/** Also the pane of the replay. */
const PANE = { width: 800, height: 600 };
const FRAME = 16;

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
const down = (x, y, button = 0) => ({ type: 'down', x, y, button });
const up = (x, y, button = 0) => ({ type: 'up', x, y, button });
/** What React Flow received replaces these values in the file. */
const wheel = (x, y, deltaY, deltaX = 0) => ({ type: 'wheel', x, y, deltaX, deltaY });
const key = (key, down) => ({ type: 'key', key, down });
const wait = (ms) => ({ type: 'wait', ms });

const areas = {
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
  addEventListener(
    'wheel',
    ({ clientX: x, clientY: y, deltaX, deltaY, deltaMode, ctrlKey, shiftKey }) =>
      window.wheels.push({ type: 'wheel', x, y, deltaX, deltaY, deltaMode, ctrlKey, shiftKey }),
    { capture: true, passive: true }
  );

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

async function record({ name, flow, steps }) {
  const page = await browser.newPage({ viewport: PANE });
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
  const measured = (log = window.log) => log.some((event) => event.changes?.some(({ type }) => type === 'dimensions'));
  while (!(await page.evaluate(`(${measured})()`)));
  await page.evaluate(() => (window.log = []));

  const buttons = ['left', 'middle', 'right'];
  const recorded = [];
  let pointer;
  for (let input of steps) {
    if (input.type === 'move') {
      pointer = input;
      await page.mouse.move(input.x, input.y);
    } else if (['down', 'up', 'wheel'].includes(input.type) && (input.x !== pointer?.x || input.y !== pointer?.y)) {
      // moving here would report events that the replay does not cause
      throw new Error(`${name}: move to ${input.x},${input.y} before ${input.type}`);
    } else if (input.type === 'down' || input.type === 'up') {
      await page.mouse[input.type]({ button: buttons[input.button] });
    } else if (input.type === 'wheel') {
      const before = await page.evaluate(() => window.wheels.length);
      await page.mouse.wheel(input.deltaX, input.deltaY);
      // `wheel` does not wait for the page, and `waitForFunction` needs its stopped clock
      while ((await page.evaluate(() => window.wheels.length)) === before);
      input = await page.evaluate(() => window.wheels.at(-1));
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
    recorded.push({ input, ...result });
  }
  await page.close();
  if (errors.length) throw errors[0];
  return { name, flow, steps: recorded };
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
