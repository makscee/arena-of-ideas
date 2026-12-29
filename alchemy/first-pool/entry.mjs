// Test the offline links as packaged, including the fragment and startup preload.
import {launch} from '../hand.mjs';
import {pathToFileURL,fileURLToPath} from 'node:url';
import path from 'node:path';
import fs from 'node:fs';
import assert from 'node:assert/strict';
const root=process.env.POOL_HOME,browser=await launch();
try{
 const p=await browser.newPage({viewport:{width:390,height:844}});
 await p.goto(pathToFileURL(path.resolve(root,'Start.html')).href);
 assert.equal(await p.locator('section').count(),2);
 assert.equal(await p.locator('details[open]').count(),0);
 await p.locator('summary').first().click();
 assert(await p.evaluate(()=>document.documentElement.scrollWidth<=390));
 const links=await p.locator('a').evaluateAll(nodes=>nodes.map(a=>a.href));
 assert.equal(links.length,10);
 for(const link of links)assert(fs.existsSync(fileURLToPath(link)));
 await p.setViewportSize({width:1280,height:720});
 await p.locator('a[href*="try=trigger"]').first().click();
 await p.waitForFunction(()=>globalThis.game?.frames>60,null,{timeout:60000});
 const state=await p.evaluate(()=>JSON.parse(gameSetup()).save);
 assert.equal(JSON.parse(state).run.floor,4);
 assert.equal(JSON.parse(state).run.seed,1332113260);
 await p.screenshot({path:path.join(root,'weave-90/trigger-shop.png')});
 console.log('10 local destinations, mobile fit, solutions hidden, floor 4 restored from the launcher');
}finally{await browser.close()}
