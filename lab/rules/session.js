// The scripted session as data: what the shop offers, in order, and whom the team then fights.
// The film's hand drives the live rules, so nothing else is recorded. The story below replays it to prove it works.
module.exports=(S,show)=>{
const m=S.make;
const caster=m('s1','Caster',2,5,'ashield','shot','R'),guardian=m('s2','Guardian',1,6,'dealt','shield','U'),detective=m('s3','Detective',2,4,'edeath','expose','R'),wizard=m('s4','Wizard',3,3,'taken','ricochet','R'),injector=m('s5','Injector',2,5,'strike','plague','R'),fighter=m('s6','Fighter',2,4,'start','strength','U');
const deals=[
 [m('o1','Nurse',1,5,'ahp','heal','U'),caster,m('o2','Planter',1,6,'asummon','treant','R')],
 [m('o3','Pit',3,3,'adeath','bone','R'),m('o4','Digger',2,4,'strike','expose','R'),m('o5','Spore',1,5,'taken','treant','R')],
 [m('o6','Virus',2,5,'eshield','plague','R'),m('o7','Balista',2,4,'edeath','split','R'),guardian],
 [detective,m('o8','Victim',1,5,'adeath','reanimate','R'),m('o9','Gardener',2,4,'apower','treant','R')],
 [wizard,injector,m('o10','Physician',1,6,'start','vitality','U')],
 [m('o11','Protector',2,4,'taken','shield','U'),m('o12','Cursed',2,5,'adeath','bomb','R'),fighter],
];
const foes=[m('f1','Nurse',3,48,'ahp','heal','U'),m('f2','Fodder',2,200,'adeath','strength','U')];
let team=[caster];const log=(t)=>show&&console.log(t.padEnd(34),team.map(u=>`${u.looks.join('+')} ${u.p}/${u.hp} ${u.trigger}: `+u.nodes.map((n,i)=>`${n.ability}@${u.spots[i]}>${n.who}`).join(' ')).join(' | '),' ropes',S.links(team).map(l=>l.from+'>'+l.to+(l.maybe?'?':'')).join(' '));
log('place Caster');
team=[guardian,caster];log('place Guardian in front');
team=[caster,guardian];log('slide Caster to the front');
team[1]=S.move(guardian,'s2',{from:'trigger',dir:'L'});log('Shield: from itself to an ally');
team.push(detective);log('place Detective at the back');
const wrong=S.fuse(caster,detective,'edeath');team=[wrong,team[1]];log('  (the other trigger)');
team[0]=S.fuse(caster,detective,'ashield');log('fuse, keep ashield');
team[0]=S.move(team[0],'s3',{before:'s1'});log('Expose in front of the hit');
team[0]=S.move(team[0],'s1',{from:'s3',dir:'U'});log('the hit straight up: same target');
if(S.canFuse(team[0],wizard))throw Error('blue into blue');
team.unshift(injector);log('place Injector at the front');
team[0]=S.fuse(injector,fighter,'strike');log('fuse Fighter from the shop');
return{deals,foes,seed:4,battle:S.battle(team,foes,4)}};
