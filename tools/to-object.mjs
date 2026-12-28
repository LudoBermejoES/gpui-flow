// Records what `toObject` of React Flow gives after `JSON.stringify`, for
// `crates/gpui-flow-core/tests/json.rs`.
//
//   node tools/to-object.mjs
//
// Needs the built reference in `.ref/xyflow`, see CLAUDE.md, and the Chromium of its Playwright.
import { readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { reference } from './reference.mjs';

const ref = reference();

/** Runs in the page. */
function app() {
  const React = require('react');
  const { createRoot } = require('react-dom/client');
  const { ReactFlow } = require('./dist/index.js');

  // made here, `JSON` has no `Infinity` for the arguments of the page
  const any = [
    [-Infinity, -Infinity],
    [Infinity, Infinity],
  ];
  const nodes = [
    {
      id: 'group',
      type: 'group',
      position: { x: 0, y: 0 },
      data: {},
      width: 400,
      height: 300,
      style: { backgroundColor: 'red', width: 400, opacity: 0.5 },
      className: 'dark',
    },
    {
      id: 'child',
      position: { x: 10.5, y: 20 },
      data: { label: 'a', nested: { list: [1, 2.5, null, true], empty: {} } },
      parentId: 'group',
      extent: 'parent',
      selected: false,
      owner: { name: 'custom field', since: 2026 },
      handles: [{ id: null, type: 'source', position: 'bottom', x: 47, y: 37, width: 6, height: 6 }],
    },
    { id: 'free', position: { x: -5, y: 500 }, data: {}, extent: any, zIndex: 3, origin: [0.5, 0.5] },
    {
      id: 'half',
      position: { x: 200, y: 500 },
      data: {},
      extent: [
        [0, -Infinity],
        [Infinity, 900],
      ],
      ariaRole: 'button',
      focusable: false,
      zIndex: 1.5,
    },
  ];
  const edges = [
    { id: 'bare', source: 'child', target: 'free' },
    // a label and marker fields that the types of the port do not hold
    { id: 'loose', source: 'child', target: 'half', label: 3, markerStart: { type: 'arrow', color: null, meta: 1 } },
    {
      id: 'full',
      source: 'free',
      target: 'half',
      sourceHandle: null,
      targetHandle: null,
      data: { weight: 2, tags: ['x'] },
      style: { stroke: '#f00', strokeWidth: 3 },
      className: 'thick',
      label: 'to',
      labelStyle: { fill: 'blue' },
      markerEnd: { type: 'arrowclosed', color: '#f00', width: 20 },
      reconnectable: 'target',
      pathOptions: { curvature: 0.5 },
      animated: true,
      meta: [1, 2],
    },
    // a custom type, whose `pathOptions` can be anything
    {
      id: 'routed',
      type: 'routed',
      source: 'child',
      target: 'free',
      data: null,
      zIndex: 2.5,
      pathOptions: { curvature: null, offset: '10%', borderRadius: 4, points: [[1, 2.5]], via: null },
    },
  ];

  window.mount = () =>
    createRoot(document.getElementById('root')).render(
      React.createElement(ReactFlow, {
        defaultNodes: nodes,
        defaultEdges: edges,
        defaultViewport: { x: 10, y: -20.5, zoom: 1.5 },
        onInit: (instance) => (window.instance = instance),
      })
    );
}

const pnpm = `${ref}/node_modules/.pnpm`;
const esbuild = readdirSync(pnpm).find((name) => name.startsWith('esbuild@'));
const { build } = createRequire(import.meta.url)(`${pnpm}/${esbuild}/node_modules/esbuild`);
const bundle = await build({
  stdin: { contents: `(${app})()`, resolveDir: `${ref}/packages/react` },
  bundle: true,
  write: false,
  define: { 'process.env.NODE_ENV': '"production"' },
  logLevel: 'error',
});

const { chromium } = createRequire(`${ref}/tests/playwright/package.json`)('@playwright/test');
const browser = await chromium.launch();
const page = await browser.newPage();
await page.setContent(
  `<style>${readFileSync(`${ref}/packages/react/dist/style.css`, 'utf8')} #root { width: 800px; height: 600px }</style><div id="root"></div>`
);
await page.addScriptTag({ content: bundle.outputFiles[0].text });
await page.evaluate(() => window.mount());
// once measured
await page.waitForFunction(() => window.instance?.getNodes().every((node) => node.measured));
const text = await page.evaluate(() => JSON.stringify(window.instance.toObject(), null, 1));
await browser.close();
writeFileSync(new URL('../crates/gpui-flow-core/tests/recorded/to-object.json', import.meta.url), `${text}\n`);
