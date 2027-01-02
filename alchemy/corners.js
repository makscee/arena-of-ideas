// Inlined by build.sh in the playable game, never in the gallery's canvas.
const corners=document.createElement('nav');
corners.id='corners';
corners.setAttribute('aria-label','Game');
const icon=path=>`<svg viewBox="0 0 24 24" aria-hidden="true"><path d="${path}"/></svg>`;
// Match the eight-tooth silhouette drawn by title.rs.
const teeth=[];
for(let i=0;i<8;i++){
 for(const [delta,radius] of [[-.25,7.65],[-.16,10.05],[.16,10.05],[.25,7.65]]){
  const a=(i+delta)*Math.PI/4;
  teeth.push((12+radius*Math.cos(a)).toFixed(2)+' '+(12+radius*Math.sin(a)).toFixed(2));
 }
}
const gear=icon('M'+teeth.join('L')+'ZM15.2 12a3.2 3.2 0 1 1-6.4 0 3.2 3.2 0 1 1 6.4 0Z');
const slider=(key,label)=>`
 <label><span>${label}</span>
 <input type="range" min="0" max="100" step="1" name="${key}" aria-label="${label}" value="${levels[key]}">
 <output></output></label>`;
corners.innerHTML=`
<style>
 @font-face{font-family:Corner;src:url(CORNER_FONT);font-weight:700}
 #corners{position:fixed;--ice:#c4d6ff;--aqua:#4fe0c8;--edge:clamp(2px,1vw,12px);--top:env(safe-area-inset-top,0px);
  --left:max(var(--edge),env(safe-area-inset-left,0px));--right:max(var(--edge),env(safe-area-inset-right,0px))}
 .on-title #corners>button,#wait~#corners,#corners:has(dialog[open])>button{visibility:hidden}
 #corners [hidden]{display:none}
 #corners,#corners dialog{color:#fff;font:700 16px/1.35 Corner,monospace;user-select:none;-webkit-user-select:none}
 #corners button{display:flex;align-items:center;gap:12px;min-height:44px;background:transparent;
  font:inherit;cursor:pointer;color:inherit;padding:0 12px;border:0;border-radius:6px;touch-action:manipulation}
 #corners svg{width:21px;height:21px;fill:none;stroke:currentColor;stroke-width:1.9;stroke-linecap:round;stroke-linejoin:round}
 #corners .pin{position:fixed;top:var(--top);color:#98a3c2;z-index:1;justify-content:center;width:44px;padding:0}
 #corners .pin svg{width:24px;height:24px}
 #corners .left{left:var(--left)}#corners .right{right:var(--right)}
 #corners button:hover,#corners button:focus-visible{color:var(--aqua);background:#c4d6ff0b}
 #corners :focus-visible{outline:2px solid var(--aqua);outline-offset:-2px}
 #corners dialog{position:fixed;inset:0;width:100%;height:100%;max-width:none;max-height:none;overflow:hidden;
  box-sizing:border-box;background:none;padding:0;margin:0;border:none}
 #corners dialog::backdrop{background:#0002}
 #corners section{position:absolute;top:calc(var(--top) + 46px);box-sizing:border-box;
  max-height:calc(100% - var(--top) - 48px);overflow:auto;border:1px solid #c4d6ff80;border-radius:9px;
  padding:6px;box-shadow:0 0 26px #0009;background:#0b0d18fa;animation:corner-in .2s ease-out}
 #corners .left{--entry:-110%}#corners .right{--entry:110%}
 @keyframes corner-in{from{transform:translateX(var(--entry))}}
 @media(prefers-reduced-motion:reduce){#corners section{animation:none}}
 #corners .actions button{width:100%}
 #corners .actions button svg{color:var(--ice)}
 #corners .actions button+button{border-top:1px solid #c4d6ff33;border-radius:0 0 5px 5px}
 #corners #confirm{color:#ff737f}
 #corners dialog[data-view="audio"]::backdrop{background:rgba(0,2,9,.72)}
 #corners #audio{top:50%;left:50%;translate:-50% -50%;width:min(390px,calc(100% - var(--left) - var(--right) - 12px));
  max-height:calc(100% - 24px);padding:10px 22px 18px;border:1.5px solid #8799bf;border-radius:14px;
  animation-name:settings-in;background:#0b0d18;box-shadow:0 12px 48px #000b}
 #corners #audio header{display:flex;align-items:center;gap:12px;color:var(--ice);font-size:21px;
  border-bottom:1px solid #c4d6ff36;padding-bottom:7px;margin-bottom:10px}
 #corners #audio header>svg{width:24px;height:24px}
 #corners #audio #close-audio{margin-left:auto;margin-right:-12px;color:var(--ice)}
 @keyframes settings-in{from{opacity:0;transform:scale(.965)}}
 @media(prefers-reduced-motion:reduce){#corners #audio{animation:none}}
 #corners label{display:grid;grid-template-columns:5ch minmax(0,1fr) 4ch;align-items:center;gap:14px}
 #corners output{color:var(--ice);text-align:right}
 #corners input{cursor:pointer;appearance:none;margin:0;width:100%;height:44px;touch-action:pan-y;
  background:linear-gradient(to right,var(--aqua) var(--value),#45506b var(--value)) center / 100% 4px no-repeat}
 #corners input:focus-visible{outline:1px solid #c4d6ff70;outline-offset:-3px;border-radius:9px}
 #corners input::-webkit-slider-thumb{appearance:none;width:16px;height:16px;border-radius:50%;background:var(--aqua)}
 #corners input::-moz-range-thumb{width:16px;height:16px;border:0;border-radius:50%;background:var(--aqua)}
 #mute{top:calc(env(safe-area-inset-top,0px) + 8px);right:calc(env(safe-area-inset-right,0px) + 65px);width:27px;height:27px}
 .muted #audio header span::after{display:block;color:#ffc94d;content:"  Muted";padding-left:6px;white-space:nowrap;font-size:14px}
 #corners #book{inset:var(--top) env(safe-area-inset-right,0px) env(safe-area-inset-bottom,0px) env(safe-area-inset-left,0px);
  position:absolute;border:0;border-radius:0;padding:0;max-height:none;background:#000}
 #corners #book button{color:var(--ice)}
 #corners iframe{display:block;width:100%;height:calc(100% - 45px);border:0;border-top:1px solid #262c40}
</style>
<button id="menu-button" class="pin left" aria-controls="menu" aria-haspopup="dialog" aria-label="Game menu" title="Game menu">
 ${icon('M3 6h18M3 12h18M3 18h18')}</button>
<button id="settings-button" class="pin right" aria-controls="audio" aria-haspopup="dialog" aria-label="Audio settings" title="Audio settings">
 ${gear}</button>
<dialog>
 <button id="dismiss" class="pin" aria-label="Close">${icon('M5 5l14 14M5 19L19 5')}</button>
 <section id="menu" class="left actions">
  <button id="browse">${icon('M3 3h7v7H3zM14 3h7v7h-7zM3 14h7v7H3zM14 14h7v7h-7z')}Unit gallery</button>
  <button id="restart">${icon('M3 4v6h6M3 10a9 9 0 1 1 2 8')}Restart run</button>
 </section>
 <section id="restart-check" class="left actions">
  <button id="confirm">Restart this run</button>
  <button id="cancel">Keep playing</button>
 </section>
 <section id="audio">
  <header>${gear}<span>Settings</span>
   <button id="close-audio" aria-label="Close settings">${icon('M5 5l14 14M5 19L19 5')}</button>
  </header>${slider('sound','Sound')}${slider('music','Music')}</section>
 <section id="book" class="left">
  <button id="back">${icon('M10 5l-7 7 7 7M3 12h18')}Back to game</button>
  <span id="notice" role="status"></span>
 </section>
</dialog>`;
document.body.append(corners);
const find=id=>corners.querySelector('#'+id),panel=corners.querySelector('dialog');
document.documentElement.classList.toggle('muted',mute);
for(const input of corners.querySelectorAll('input')){
 const paint=()=>{
  const text=input.value+'%';
  input.style.setProperty('--value',text);
  input.nextElementSibling.value=text;
  input.setAttribute('aria-valuetext',text);
 };
 paint();
 input.oninput=()=>{setVolume(input.name,input.valueAsNumber);paint()};
}

// Keep the same WASM game alive behind either panel. Leave its event queue alone
// while the browser is handling a menu, in particular on a very quick drag → menu.
const hand=globalThis.gameHand,keys=globalThis.gameKeys;
globalThis.gameHand=()=>panel.open?new Float32Array():hand();
globalThis.gameKeys=()=>panel.open?'q':keys();
for(const name of ['pointerdown','pointermove','pointerup','pointercancel']){
 corners.addEventListener(name,e=>e.stopPropagation());
}
// Tab can momentarily move focus to the document after the last dialog control.
// Stop shortcuts there too, before they can reach the game on window.
document.addEventListener('keydown',e=>{
 if(e.code!=='KeyM'&&(panel.open||e.code==='Space'&&corners.contains(e.target)))e.stopPropagation();
});
let gallery;
globalThis.gameCovered=()=>!!gallery;
function closeMenu(){
 if(gallery){
  if(gallery.src.startsWith('blob:'))URL.revokeObjectURL(gallery.src.split('#')[0]);
  gallery.remove();
  gallery=null;
 }
 panel.close();
 document.getElementById('arena').focus({preventScroll:true});
}
function showMenu(id,label,focus){
 if(game.last[2]===1)return;
 panel.setAttribute('aria-label',label);
 for(const section of panel.querySelectorAll('section'))section.hidden=section.id!==id;
 panel.dataset.view=id;
 find('dismiss').hidden=id==='book'||id==='audio';
 find('dismiss').className='pin left';
 if(!panel.open)panel.showModal();
 find(id).querySelector(focus).focus({preventScroll:true});
}
let outside=false;
panel.onpointerdown=e=>{outside=e.target===panel};
panel.onclick=e=>{if(outside&&e.target===panel)closeMenu()};
panel.oncancel=e=>{e.preventDefault();closeMenu()};
find('menu-button').onclick=()=>showMenu('menu','Game menu','#browse');
find('settings-button').onclick=()=>showMenu('audio','Audio settings','input');
find('close-audio').onclick=find('dismiss').onclick=find('cancel').onclick=find('back').onclick=closeMenu;
if(puzzleMode){
 const button=document.createElement('button');
 button.id='puzzle-menu';
 button.innerHTML=icon('M4 19L12 5l8 14M4 19h16M9 5h6M2 19h4M18 19h4')+'Puzzles';
 find('menu').insertBefore(button,find('restart'));
 button.onclick=()=>{game.keys='l';closeMenu()};
}
find('restart').onclick=()=>showMenu('restart-check','Restart run?','#cancel');
find('confirm').onclick=()=>{game.keys='x';closeMenu()};
find('browse').onclick=async()=>{
 find('back').lastChild.textContent=document.documentElement.classList.contains('on-title')?'Back':'Back to game';
 showMenu('book','Unit gallery','#back');
 const frame=gallery=document.createElement('iframe');
 frame.title='Unit gallery';
 const notice=find('notice');
 notice.textContent='Loading…';
 try{
  const url=await globalThis.arenaGalleryURL();
  if(frame!==gallery){
   if(url.startsWith('blob:'))URL.revokeObjectURL(url.split('#')[0]);
   return;
  }
  frame.onload=()=>{if(frame===gallery)notice.textContent=''};
  frame.src=url;
  find('book').append(frame);
 }catch{if(frame===gallery)notice.textContent='Gallery unavailable'}
};
addEventListener('message',e=>{
 if(gallery&&e.source===gallery.contentWindow&&e.data?.arena==='close')closeMenu();
});
