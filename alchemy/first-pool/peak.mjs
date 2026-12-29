// Peak is a separate regression fixture, never a packaged game or additional measurement.
import fs from 'node:fs';
import assert from 'node:assert/strict';
import {launch,open} from '../hand.mjs';
const [dir,file]=process.argv.slice(2);
const {origin,fight}=JSON.parse(fs.readFileSync(file));
const browser=await launch();
try{
 const h=await open(browser,{seed:origin.seed,page:dir+'/out/play.html',hash:'&try=peak'});
 await h.step(65);
 assert.equal(h.st.floor,10);
 assert(!h.st.units.some(u=>u.home.startsWith('Foe')));
 await h.click(h.st.start);
 for(let i=0;i<90&&!h.st.playing;i++)await h.step(5);
 assert(h.st.playing);
 const trace=await h.p.evaluate(()=>game.trace);
 assert.deepEqual(trace,fight);
 await h.click(h.st.skip);
 for(let i=0;i<60&&!h.st.done;i++)await h.step(10);
 assert(h.st.done);
 await h.step(60);
 await h.shot(dir+'/peak.png');
 assert.deepEqual(h.errors,[]);
 console.log({peak:trace.biggest_hit,events:trace.events.length,turns:trace.turns,bad:h.st.bad,record:h.st.record});
}finally{await browser.close()}
