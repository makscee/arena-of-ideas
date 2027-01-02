// The game's ears. Rust says what happens (a kind, how hard, how high, where), this file knows how it sounds.
// The same graph plays live and into a file: `mixer` only needs a context and the time of each event.
// Per kind: file, level in dB, own pitch in semitones, the longest it rings, the shortest pause between two,
// how much more quietly the next one comes while the last ones still ring, and a high pass that takes away mud.
const KINDS={
 // Shop
 land:['insert_start',-3,-3,.4,.05,.5],grab:['shape_sides_open',3,0,.2,.05,0],coin:['coin',-17,0,.25,.035,.45],sell:['coin',-9,-2.2,.4,0,0],
 roll:['move_attached_rotate_left_1',-1,0,.3,0,0],no:['insert_wrong',-7,0,.3,.15,0],freeze:['shape_sides_close',4,0,.2,0,0],thaw:['shape_sides_open',3,3,.2,0,0],
 swap:['move_attached_rotate_right_1',0,0,.3,0,0],put:['move_attached_left_1',-2,0,.2,0,0],fuse:['merge',-8,0,1,0,0],seal:['level_up',-9,-2,1.3,0,0],stack:['level_up',-9,0,1.3,0,0],
 go:['field_open',5,0,2.2,0,0],step:['click',-12,0,.1,0,0],new:['start_game',-9,0,2,0,0],
 // What a fight leaves behind
 floor:['level_up',-9,-16.3,.9,0,.1,220],light:['level_up',-8,-16.3,1.1,0,.1,220],crack:['insert_main',-13,5,.5,0,0],heart:['debuff',-4,-2,.8,0,0],won:['win_game',-3,0,2.4,0,0],lost:['lose_game',-9,0,2.7,0,0],
 // Fight. `node` is the string a chain climbs on: a clear bell, in the key of the music.
 wake:['click',-21,-3,.08,.06,.6],trigger:['insert_start',-13,0,.3,.05,.5],node:['level_up',-13,-16.3,.42,.045,.32,240],swing:['move_attached_rotate_right_1',-7,3,.25,.05,0],strike:['insert_main',-10,3,.8,.05,.2],
 hit:['insert_main',-10,0,1.5,.06,.55],deep:['insert_main',-10,-12,1.5,.1,.5],hurt:['face_hit',-9,0,.4,.06,.5],soak:['absorb',-14,0,.6,.08,.5],
 death:['debuff',-13,2,.6,.08,.5],born:['merge',-17,3,.7,.09,.5],bomb:['remote_attack',-8,-5,.4,.06,.5],spent:['undo',-1,-5,.4,0,0],tire:['move_attached_rotate_left_1',-7,-9,.9,0,0],
 first:['level_up',-6,-16.3,1.3,0,.1,220],win:['field_complete',2,0,3.6,0,0],loss:['field_close',2,0,1.9,0,0]};
const SHOP=new Set(['land','grab','coin','sell','roll','no','freeze','thaw','swap','put','fuse','seal','stack','step']);
const db=v=>10**(v/20);
export function mixer(ctx,buffers,{mute=false,sound=1,music:score=1}={}){
 const g=(v=1)=>{const n=ctx.createGain();n.gain.value=v;return n};
 // Everything runs into a limiter, and what gets through that is rounded off below full scale.
 const out=g(mute?0:1),clip=ctx.createWaveShaper(),limit=ctx.createDynamicsCompressor(),bus=g(1);
 limit.threshold.value=-9;limit.knee.value=5;limit.ratio.value=14;limit.attack.value=.002;limit.release.value=.16;
 const n=2049,top=.84,from=.6;clip.curve=Float32Array.from({length:n},(_,i)=>{const x=i/(n-1)*2-1,a=Math.abs(x);return Math.sign(x)*(a<from?a:from+(top-from)*Math.tanh((a-from)/(top-from)))});
 bus.connect(limit).connect(clip).connect(out).connect(ctx.destination);
 // Preferences are separate from the music's changing level and from the master mute.
 const effects=g(sound),song=g(score);
 effects.connect(bus);song.connect(bus);
 const shop=g(db(-12)),fight=g(1),duck=g(1),level=g(0),tone=ctx.createBiquadFilter();shop.connect(effects);fight.connect(effects);
 tone.type='lowpass';tone.frequency.value=500;tone.Q.value=.4;tone.connect(level).connect(duck).connect(song);
 let music=null;const last={},heat={};
 // Reach zero exactly, without a click or a queue of pending slider changes.
 function fade(n,v){
   const t=ctx.currentTime,gain=n.gain,from=gain.value;
   gain.cancelScheduledValues(t);gain.setValueAtTime(from,t);gain.linearRampToValueAtTime(v,t+.02)}
 return{out,
  levels({sound,music,mute}){fade(effects,sound);fade(song,music);fade(out,mute?0:1)},
  start(t){if(music||!buffers.music)return;music=ctx.createBufferSource();music.buffer=buffers.music;music.loop=true;music.connect(tone);music.start(t,0);level.gain.setValueAtTime(0,t);level.gain.setTargetAtTime(db(-18),t,1.2)},
  /** `fight` 0 in the shop, 1 in a fight. `strain` 0 while triggers are plenty, 1 when the turn has none left. */
  mood(t,fight,strain){
   // The fewer triggers are left the further the music goes under water. In the shop it is behind a door.
   const f=Math.exp((1-fight)*Math.log(620)+fight*((1-strain)*Math.log(9000)+strain*Math.log(260)));
   tone.frequency.setTargetAtTime(f,t,.12);level.gain.setTargetAtTime(db((1-fight)*-18+fight*(-9-3*strain)),t,.25)},
  play(t,[kind,hard=1,pitch=0,pan=0]){
   const k=KINDS[kind];if(!k||!buffers[k[0]])return;const[file,level,own,ring,gap,crowd,high]=k;
   if(t-(last[kind]??-9)<gap)return;
   const h=heat[kind]=(heat[kind]||0)*Math.exp(-(t-(last[kind]??t))/.35);last[kind]=t;heat[kind]=h+1;
   const v=db(level)*hard/(1+crowd*h),s=ctx.createBufferSource(),e=g(v),rate=2**((own+pitch)/12);s.buffer=buffers[file];s.playbackRate.value=rate;
   const long=Math.min(ring,s.buffer.duration/rate);e.gain.setValueAtTime(v,t);e.gain.setValueAtTime(v,t+long*.45);e.gain.exponentialRampToValueAtTime(v*.001,t+long);
   let node=s;if(high){const f=ctx.createBiquadFilter();f.type='highpass';f.frequency.value=high;node=node.connect(f)}
   node=node.connect(e);if(ctx.createStereoPanner){const p=ctx.createStereoPanner();p.pan.value=Math.max(-1,Math.min(1,pan))*.55;node=node.connect(p)}
   node.connect(SHOP.has(kind)?shop:fight);s.start(t);s.stop(t+long+.02);
   // A blow pushes the music down, the bigger the further and longer.
   if(kind==='hit'||kind==='strike'){const d=Math.min(1,hard)*(kind==='hit'?1:.5);duck.gain.cancelScheduledValues(t);duck.gain.setTargetAtTime(db(-3-15*d),t,.012);duck.gain.setTargetAtTime(1,t+.08+.55*d,.12+.4*d)}
   if(kind==='heart'||kind==='won'||kind==='lost'){duck.gain.cancelScheduledValues(t);duck.gain.setTargetAtTime(db(-10),t,.05);duck.gain.setTargetAtTime(1,t+1.6,.8)}}}}
/** Needs no click: the files are ready before the first sound is allowed. The music does with fewer samples, it is long. */
/** A callback for each byte of the music would hold up a picture. */
const bytes=v=>{const s=atob(v),b=new Uint8Array(s.length);for(let i=0;i<b.length;i++)b[i]=s.charCodeAt(i);return b};
export async function decode(data){const out={},ctx=new OfflineAudioContext(2,1,48000),low=new OfflineAudioContext(2,1,32000);await Promise.all(Object.entries(data).map(async([k,v])=>{try{out[k]=await(k==='music'?low:ctx).decodeAudioData(bytes(v).buffer)}catch{}}));return out}
/** A list of [seconds, {mood:[fight,strain], play:[[kind,hard,pitch,pan],…]}] as one stereo recording. */
export async function render(log,seconds,data,rate=48000,levels={}){
 const ctx=new OfflineAudioContext(2,Math.ceil(seconds*rate),rate),m=mixer(ctx,await decode(data),levels);m.start(0);
 for(const[t,e]of log){if(t>=seconds)break;if(e.mood)m.mood(t,...e.mood);for(const p of e.play||[])m.play(t,p)}
 return ctx.startRendering()}
/** 16 bit WAV, as base64. */
export function wav(b){const n=b.length,v=new DataView(new ArrayBuffer(44+n*4)),s=(o,t)=>{for(let i=0;i<t.length;i++)v.setUint8(o+i,t.charCodeAt(i))};
 s(0,'RIFF');v.setUint32(4,36+n*4,true);s(8,'WAVEfmt ');v.setUint32(16,16,true);v.setUint16(20,1,true);v.setUint16(22,2,true);v.setUint32(24,b.sampleRate,true);v.setUint32(28,b.sampleRate*4,true);v.setUint16(32,4,true);v.setUint16(34,16,true);s(36,'data');v.setUint32(40,n*4,true);
 const l=b.getChannelData(0),r=b.getChannelData(1);for(let i=0;i<n;i++){v.setInt16(44+i*4,Math.max(-1,Math.min(1,l[i]))*32767,true);v.setInt16(46+i*4,Math.max(-1,Math.min(1,r[i]))*32767,true)}
 const u=new Uint8Array(v.buffer);let o='';for(let i=0;i<u.length;i+=32768)o+=String.fromCharCode(...u.subarray(i,i+32768));return btoa(o)}
export const FILES=[...new Set(Object.values(KINDS).map(k=>k[0]))];
