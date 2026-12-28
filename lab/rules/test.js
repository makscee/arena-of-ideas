// node lab/rules/test.js   random building, then the scripted session
const S=require('./shop.js'),{say}=require('./battle.js'),A=require('assert');let ops=0,refused=0,sizes={};
const ok=u=>{A(u);A.equal(new Set(u.colors).size,u.colors.length);A.equal(new Set(u.nodes.map(n=>n.ability)).size,u.nodes.length);A.equal(new Set(['0,0',...u.spots.map(String)]).size,u.nodes.length+1);A.deepEqual(u.nodes.map(n=>S.colorOf(n.ability)).sort(),[...u.colors].sort());for(const n of u.nodes)A(u.arrows.some(a=>a.child===n.key));return u};
for(let s=1;s<4000;s++){let u=ok(S.roll(s));for(let k=0;k<6;k++){const v=S.roll(s*7+k),t=k%2?u.trigger:v.trigger,f=S.fuse(u,v,t);A.equal(!!f,S.canFuse(u,v),'fuse '+JSON.stringify([u,v,t]));if(!f){refused++;continue}u=ok(f);A.equal(u.trigger,t);ops++;
 const n=u.nodes[(s+k)%u.nodes.length],bare=S.without(u,n.key);A(bare);const fr=bare.arrows.filter(a=>a.free),to=fr[(s*3+k)%fr.length],m=S.move(u,n.key,(s+k)%3||u.nodes.length<2?{from:to.from,dir:to.dir}:{before:bare.nodes[0].key});ok(m);A.deepEqual(m.nodes.map(x=>x.key).sort(),u.nodes.map(x=>x.key).sort());u=m}
 sizes[u.nodes.length]=(sizes[u.nodes.length]||0)+1;if(s%10===0){const team=[u,S.roll(s+1),S.roll(s+2)],a=S.links(team),b=S.links([team[2],team[0],team[1]]),k=l=>l.map(x=>JSON.stringify(x)).sort();A.deepEqual(k(a),k(b));S.battle(team,S.foes(s%5,s),s)}}
// An open fusion: swapping there and back changes nothing, and a move made in between survives both ways when its arrow exists.
let kept=0,lost=0;const same=(a,b)=>JSON.stringify([...a.nodes.map((n,i)=>[n.key,a.spots[i]])].sort())===JSON.stringify([...b.nodes.map((n,i)=>[n.key,b.spots[i]])].sort());
for(let s=1;s<3000;s++){const a=S.fuse(S.roll(s),S.roll(s+9000),'x')||S.roll(s),b=S.roll(s*3+1);if(!S.canFuse(a,b)||a.trigger===b.trigger)continue;const A1=S.fuse(a,b,a.trigger),B1=ok(S.swap(A1,b.trigger,S.fuse(a,b,b.trigger)));A.equal(B1.trigger,b.trigger);A(same(B1,S.fuse(a,b,b.trigger)));A(same(ok(S.swap(B1,a.trigger,A1)),A1));
 const n=B1.nodes[s%B1.nodes.length],fr=S.without(B1,n.key).arrows.filter(x=>x.free),to=fr[s%fr.length],B2=ok(S.move(B1,n.key,{from:to.from,dir:to.dir})),A2=ok(S.swap(B2,a.trigger,A1,[n.key]));const p=x=>{const m=x.nodes.find(y=>y.key===n.key);return(m.parent<0?'trigger':x.nodes[m.parent].key)+m.dir};p(A2)===p(B2)?kept++:lost++;A(same(S.swap(A2,b.trigger,B2),B2))}
console.log({ops,refused,sizes,swap:{kept,lost}});
const story=require('./session.js')(S,process.argv[2]==='show');if(process.argv[2]==='show')console.log(say(story.battle));console.log('session ok, winner',story.battle.events.at(-1).winner,'turns',story.battle.events.at(-1).turn);

// Every trigger, ability and target the rules know has its words, a node's hover never says more than twelve, and its line has two to five.
{const C=require('../content.json'),{TRIG,ABIL}=S.engine,n=t=>t.split(/\s+/).filter(Boolean).length,worst=[0,''];
 for(const[g,R]of[['triggers',TRIG],['abilities',ABIL]]){for(const k in C[g])A(R[k],'unknown '+k);for(const k in R){const c=C[g][k];A(c&&c.name&&c.line,'no words for '+k);for(const o of Object.values(R[k].io))A(C.whom[o[1]],'no words for '+o[1])}}
 for(let s=1;s<20000;s++){const u=S.roll(s);for(const key of['trigger',...u.nodes.map(x=>x.key)]){const x=u.nodes.find(x=>x.key===key),c=x?C.abilities[x.ability]:C.triggers[u.trigger],line=c.line.replace('{}',x?C.whom[x.whom][0]:'');A(n(line)>1||x,'line '+line);A(n(line)<6&&n(line)>1,'line '+line);
  const w=n(c.name)+n(line)+u.arrows.filter(a=>a.from===key&&a.free).reduce((q,a)=>q+n(C.whom[a.says][1]),0);if(w>worst[0]){worst[0]=w;worst[1]=c.name+' '+line}}}
 console.log('most words on one hover',...worst);A(worst[0]<=12)}
