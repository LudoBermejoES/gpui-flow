// Lists what xyflow has, with what the port did with it. Running again keeps the statuses.
//   docs/api-ledger.tsv   props, fields, methods, hooks and exports, read from its types
//   docs/test-ledger.tsv  unit tests and end-to-end tests of React Flow
// A status is `ported:<file>::<test fn>`, `recorded:<case file>` or `n/a:<reason>`, with a test or
// a recording that fails if the port ignores the row. A new row starts as `pending`, which
// `cargo test` refuses.
// Usage: node tools/ledger.mjs [xyflow checkout]   (default .ref/xyflow of the main checkout, installed and built)
import { execFileSync } from 'node:child_process'
import { existsSync, readFileSync, writeFileSync } from 'node:fs'
import { createRequire } from 'node:module'
import { join, resolve } from 'node:path'
import { reference } from './reference.mjs'

const ref = process.argv[2] ? resolve(process.argv[2]) : reference()
const ts = createRequire(join(ref, 'package.json'))('typescript')

function write(file, header, rows, statusOf = () => 'pending') {
  const old = new Map()
  if (existsSync(file)) {
    for (const line of readFileSync(file, 'utf8').trimEnd().split('\n').slice(1)) {
      const row = line.split('\t')
      const key = row.slice(0, -1).join('\t')
      old.set(key, [...(old.get(key) ?? []), row.at(-1)])
    }
  }
  const lines = rows
    .map(row => row.join('\t'))
    .sort()
    .map(key => `${key}\t${old.get(key)?.shift() ?? statusOf(key.split('\t'))}`)
  const lost = [...old].flatMap(([key, statuses]) => statuses.filter(s => s !== 'pending').map(s => `${key}\t${s}`))
  if (lost.length) throw new Error(`${file}: xyflow no longer has these rows:\n${lost.join('\n')}`)
  writeFileSync(file, [[...header, 'status'].join('\t'), ...lines].join('\n') + '\n')
  const count = kind => lines.filter(line => line.split('\t').at(-1).split(':')[0] === kind).length
  console.log(file, lines.length, 'rows:', ['pending', 'ported', 'recorded', 'n/a'].map(k => `${count(k)} ${k}`).join(', '))
}

// --- API

const entry = {
  react: join(ref, 'packages/react/dist/index.d.ts'),
  system: join(ref, 'packages/system/dist/index.d.ts'),
}
const program = ts.createProgram(Object.values(entry), { module: 99, moduleResolution: 100, jsx: 4, strict: true, skipLibCheck: true })
const checker = program.getTypeChecker()
const exportsOf = file => checker.getExportsOfModule(checker.getSymbolAtLocation(program.getSourceFile(file)))
const resolved = symbol => (symbol.flags & ts.SymbolFlags.Alias ? checker.getAliasedSymbol(symbol) : symbol)
const isValue = symbol => !!(resolved(symbol).flags & ts.SymbolFlags.Value)

// Attributes that every DOM element takes are not part of xyflow.
const ownProperties = type =>
  (type.isUnion() ? type.types : [type])
    .flatMap(t => checker.getPropertiesOfType(t))
    .filter(p => !p.declarations || p.declarations.some(d => /packages\/(react|system)\//.test(d.getSourceFile().fileName)))
    .map(p => p.name)

const react = new Map(exportsOf(entry.react).map(s => [s.name, s]))
const system = new Map(exportsOf(entry.system).map(s => [s.name, s]))
const api = new Set()
const add = (area, owner, name) => api.add([area, owner, name].join('\t'))

const types = {
  prop: ['ReactFlowProps', 'HandleProps', 'BackgroundProps', 'ControlProps', 'ControlButtonProps', 'MiniMapProps', 'MiniMapNodeProps',
    'NodeResizerProps', 'ResizeControlProps', 'NodeToolbarProps', 'EdgeToolbarProps', 'PanelProps', 'EdgeLabelRendererProps',
    'BaseEdgeProps', 'EdgeTextProps', 'NodeProps', 'EdgeProps', 'ConnectionLineComponentProps'],
  field: ['Node', 'InternalNode', 'Edge', 'DefaultEdgeOptions', 'NodeHandle', 'EdgeMarker', 'FitViewOptions', 'AriaLabelConfig',
    'ConnectionInProgress', 'FinalConnectionState', 'ViewportHelperFunctionOptions', 'ProOptions'],
  method: ['ReactFlowInstance'],
}
for (const [area, names] of Object.entries(types)) {
  for (const name of names) {
    const symbol = react.get(name) ?? system.get(name)
    if (!symbol) throw new Error(`no type ${name}`)
    for (const property of ownProperties(checker.getDeclaredTypeOfSymbol(resolved(symbol)))) add(area, name, property)
  }
}
for (const [name, symbol] of react) if (isValue(symbol)) add(name.startsWith('use') || name.startsWith('experimental') ? 'hook' : 'export', 'react', name)
for (const [name, symbol] of system) if (isValue(symbol) && !react.has(name)) add('export', 'system', name)

// What only the Svelte or Vue version has: names of their entry files and props of their main component.
const exported = file => {
  const source = readFileSync(file, 'utf8').replace(/\/\/.*|\/\*[\s\S]*?\*\//g, '')
  const listed = [...source.matchAll(/export\s*\{([^}]*)\}/g)]
    .flatMap(m => m[1].split(','))
    .map(item => item.trim())
    .filter(item => item && !item.startsWith('type '))
    .map(item => item.split(/\s+/).at(-1))
  const declared = [...source.matchAll(/export\s+(?:async\s+)?(?:const|function)\s+(\w+)/g)].map(m => m[1])
  const nested = [...source.matchAll(/export\s*\*\s*from\s*'#lib\/(.*?)\.js'/g)]
    .flatMap(m => exported(join(ref, 'packages/svelte/src/lib', `${m[1]}.ts`)))
  return [...listed, ...declared, ...nested]
}
for (const [owner, file] of [['svelte', 'packages/svelte/src/lib/index.ts'], ['vue', 'packages/vue/src/index.ts']]) {
  for (const name of exported(join(ref, file))) if (!react.has(name) && !system.has(name)) add('export', owner, name)
}
write('docs/api-ledger.tsv', ['area', 'owner', 'name'], [...api].map(row => row.split('\t')))

// --- Tests

const run = (cwd, ...args) =>
  execFileSync('pnpm', ['exec', ...args], { cwd: join(ref, cwd), encoding: 'utf8', maxBuffer: 1 << 28, env: { ...process.env, FRAMEWORK: 'react' } })
const json = text => JSON.parse(text.slice(text.indexOf('{')))
const clean = title => title.replace(/\s+/g, ' ').trim()
const tests = []
for (const suite of json(run('packages/system', 'vitest', 'run', '--reporter=json')).testResults) {
  for (const test of suite.assertionResults) tests.push(['unit', suite.name.slice(ref.length + 1), clean(test.fullName)])
}
const walk = (suite, titles) => {
  for (const spec of suite.specs ?? []) tests.push(['e2e', `tests/playwright/e2e/${spec.file}`, clean([...titles, spec.title].join(' > '))])
  for (const child of suite.suites ?? []) walk(child, [...titles, child.title])
}
for (const file of json(run('tests/playwright', 'playwright', 'test', '-c', 'playwright.react.config.ts', '--list', '--reporter=json', '--project=chromium')).suites) walk(file, [])
write('docs/test-ledger.tsv', ['kind', 'file', 'test'], tests)
