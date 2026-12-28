// What the film of the three ways shows: one team and one shop, the same each time, built by the live rules.
module.exports=S=>{const m=S.make,ok=(u,n)=>{if(!u)throw Error('lesson: '+n);return u};
let a=m('u1','Caster',2,5,'dealt','shot','R');
a=ok(S.fuse(a,m('u1b','Detective',1,5,'strike','expose','R'),'dealt'),'expose');
a=ok(S.fuse(a,m('u1c','Guardian',1,6,'taken','shield','U'),'dealt'),'shield');
// The shield on itself, the next hit doubled, and then that hit on the same target.
a=ok(S.move(a,'u1c',{from:'trigger',dir:'U'})||a,'up');
a=ok(S.move(a,'u1b',{before:'u1'})||a,'before');
const at=k=>a.nodes.find(n=>n.key===k),want=(k,to)=>{const n=at(k),up=n.parent<0?'trigger':a.nodes[n.parent].key;if(up!==to.from||n.dir!==to.dir)a=ok(S.move(a,k,to),k)};
want('u1b',{from:'trigger',dir:'R'});want('u1',{from:'u1b',dir:'U'});want('u1c',{from:'trigger',dir:'U'});
return{team:[a,m('u2','Nurse',1,6,'ahp','heal','U'),m('u3','Injector',2,5,'strike','plague','R')],
 offers:[m('o1','Pit',3,3,'adeath','bone','R'),m('o2','Wizard',3,3,'taken','ricochet','R'),m('o3','Planter',1,6,'asummon','treant','U')]}};
