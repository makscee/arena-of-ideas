// Wrap the archived single-file game. Never write into a release directory.
import { readFileSync, mkdirSync, writeFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { fileURLToPath } from 'node:url';

const source = readFileSync(process.argv[2], 'utf8');
if (createHash('sha256').update(source).digest('hex') !==
    '758b595ba3325fe2213f0125ab4b493e4acbcebeed4be800ac2667ab19149de7') {
  throw Error('Expected the archived 9d9eab033 second-90 play.html');
}
const read = file => readFileSync(new URL(file, import.meta.url), 'utf8');
const out = fileURLToPath(new URL('../../target/offline-review/', import.meta.url));
const marker = '\n}\nbar.value=87;';
if (!source.includes(marker)) throw Error('Missing game menu');
const code = read('measure.mjs').replaceAll('export function ', 'function ') + read('panel.js');
const candidate = source.replace(marker, () => '\n' + code + marker);
for (const [name, html] of Object.entries({original:source, candidate})) {
  mkdirSync(out + name, {recursive:true});
  writeFileSync(out + name + '/index.html', html);
}
console.log(out + 'candidate/index.html');
