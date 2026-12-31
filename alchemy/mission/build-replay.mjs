import {readFileSync, writeFileSync} from 'node:fs';
import {gzipSync} from 'node:zlib';
import {player} from './history.mjs';

const dir = 'target/guest-test/';
const read = path => readFileSync(dir+path);
const content = JSON.parse(read('content.json'));
const versions = {rules:content.rules_version, content:JSON.parse(read('tower.json')).fingerprint,
  engine:process.env.ARENA_ENGINE};
const source = path => readFileSync('alchemy/mission/'+path,'utf8');
const colors = JSON.parse(readFileSync('game/src/alchemy/ui.json')).colours;
const icons = {};
for (const [prefix,parts] of [['a',content.abilities],['t',content.triggers]]) {
  for (const id of Object.keys(parts)) {
    const key = prefix+id;
    icons[key] = readFileSync('game/src/alchemy/icons/'+key+'.alpha').toString('base64');
  }
}
const portraits = JSON.parse(read('portraits.json'));
const template = readFileSync('alchemy/mission/replay.html','utf8')
  .replace('REPLAY_STYLE',()=>source('replay.css'))
  .replace('REPLAY_FONT',()=>readFileSync('game/assets/fonts/SometypeMono-Bold.ttf').toString('base64'))
  .replace('REPLAY_EDITOR',()=>source('editor.mjs'))
  .replace('REPLAY_ART',()=>JSON.stringify({colors,icons,portraits}))
  .replace('REPLAY_VERSIONS',()=>JSON.stringify(versions))
  .replace('REPLAY_CONTENT',()=>JSON.stringify(content).replaceAll('<','\\u003c'))
  .replace('REPLAY_JS',()=>read('out/lab/game.js').toString('base64'))
  .replace('REPLAY_WASM',()=>gzipSync(read('out/lab/game_bg.wasm')).toString('base64'));
writeFileSync(dir+'out/replay.html', template);
writeFileSync(dir+'out/example.html',player(template)(JSON.parse(read('sample.json'))));
