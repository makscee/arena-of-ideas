"""Private, offline entry page. Saved examples stay behind an explicit reveal."""
from pathlib import Path
from html import escape
import json
from zipfile import ZipFile, ZIP_STORED
from study import ROOT

intro="""<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>Arena of Ideas · First pool</title>
<style>
*{box-sizing:border-box}body{margin:auto;max-width:970px;background:#0b101a;color:#ecf0fa;padding:6vh 5vw 64px;font:16px/1.5 system-ui,sans-serif}
h1,h2,h3,p{margin:0 0 .65em}h1{font-size:clamp(34px,6vw,58px);letter-spacing:-.055em;line-height:1.04}
h2{font-size:26px;letter-spacing:-.03em}h3{margin-top:22px;font-size:17px}
small{font:600 12px/1.4 ui-monospace,monospace;text-transform:uppercase;letter-spacing:.12em;color:#9daed0}
a{color:#8ce5f0;text-underline-offset:.18em}a:focus-visible,summary:focus-visible{outline:2px solid #ffc96c;outline-offset:4px}
.play{display:inline-block;background:#8ce5f0;color:#06181d;font-weight:700;text-decoration:none;padding:10px 18px;border-radius:6px;margin:6px 12px 10px 0}
.play:hover{background:#caf8ff}section{border-top:1px solid #344057;padding:24px 0}
header{margin-bottom:28px}summary{cursor:pointer;color:#ecf0fa;font-weight:600;margin:12px 0}
details>details{border-left:2px solid #536280;padding-left:14px}
p,li{color:#c3cee2;max-width:70ch}ol{margin:12px 0;padding-left:22px}li{margin:5px 0}
</style>
<header><small>Private playtest · Rules v2</small><h1>Arena of Ideas</h1>
<p>Try a fresh climb first. Drag a hero onto the ground and press Space to fight. After two heroes have each fought, drag one onto the stars above the other to fuse. You can try both triggers before you seal.</p>
<p>After the run, think back to the first shop. What were you trying to build? What did you expect to happen? Where did you get stuck?</p></header>"""

names=['weave-90','bridge-72']
def entry(name):
    data=json.loads((ROOT/name/'shops.json').read_text())
    base=name+'/out/'
    label='Recommended · 90 heroes' if name==names[0] else 'Smaller fallback · 72 heroes'
    out=f'<section><h2>{label}</h2><a class="play" href="{base}play.html">Play a run ↗</a> <a href="{base}gallery.html">Browse heroes</a>'
    out+='<details><summary>After your run · Try three saved shops</summary><p>Open a shop, take one line and press Space. Reload for the other line. Your unseeded run stays separate. Count your team from the front and offers from the left, including gaps.</p>'
    for s in data['shops']:
        out+=f'<h3>Floor {s["floor"]} · {escape(s["question"])}</h3><a href="{base}play.html{escape(s["hash"])}">Open this shop ↗</a>'
        out+='<ol>'+''.join('<li>'+escape(b['how'])+'</li>'for b in s['branches'])+'</ol>'
        a,b=s['comparison']['wins']
        x,y=s['comparison']['better_in_both_initiatives']
        out+=f'<details><summary>Compare the two lines</summary><p>First line {a} wins, second line {b} wins in 64 matched fights each. Of 32 teams, {x} favoured the first line in both initiatives and {y} favoured the second. The hidden opponent is outside this sample. These examples only score the next fight.</p></details>'
    return out+'</details></section>'

if __name__=='__main__':
    page=ROOT/'Start.html'
    page.write_text(intro+''.join(entry(n) for n in names)+'<small>Local files · No publishing or data collection</small></html>')
    with ZipFile(ROOT/'Arena-private.zip','w',compression=ZIP_STORED) as z:
        for path in [page]+[ROOT/n/'out'/f for n in names for f in ('play.html','gallery.html')]:
            z.write(path,str(path.relative_to(ROOT)))
    with ZipFile(ROOT/'Arena-private.zip') as z:assert z.testzip() is None
