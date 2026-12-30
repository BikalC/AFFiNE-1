// Fail when a prebuilt server-native module lacks something that this source
// tree's index.d.ts declares, i.e. when the two come from different versions.
// It compares names only: changed arguments or behaviour are not detected.
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';

const dir = new URL('../packages/backend/native/', import.meta.url);
const types = readFileSync(new URL('index.d.ts', dir), 'utf8');
const binding = createRequire(import.meta.url)(
  new URL('index.js', dir).pathname
);

const missing = [];
let checked = 0;
let currentClass = null;
for (const line of types.split('\n')) {
  const declaration =
    /^export (?:declare )?(?:const enum|const|function|class|enum) (\w+)/.exec(
      line
    );
  if (declaration) {
    const name = declaration[1];
    // `const enum`s are types only, and an unset key is a legitimate `null`.
    if (/ enum /.test(line)) continue;
    checked += 1;
    if (!(name in binding)) missing.push(name);
    currentClass = / class /.test(line) ? name : null;
  } else if (line.startsWith('}')) {
    currentClass = null;
  } else if (currentClass && binding[currentClass]) {
    const method = /^ {2}(static )?(?:get |set )?(\w+)\(/.exec(line);
    if (!method || method[2] === 'constructor') continue;
    checked += 1;
    const owner = method[1]
      ? binding[currentClass]
      : binding[currentClass].prototype;
    if (!(method[2] in owner)) missing.push(`${currentClass}.${method[2]}`);
  }
}

if (missing.length) {
  console.error(
    `server-native does not match this source. Missing: ${missing.join(', ')}`
  );
  process.exit(1);
}
console.log(`server-native provides all ${checked} declared names.`);
