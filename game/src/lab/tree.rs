use super::*;

pub(super) fn token(ui: &mut Ui, label: &str, color: Color32, selected: bool) -> egui::Response {
    let rich = RichText::new(label)
        .monospace()
        .size(14.)
        .color(color)
        .strong();
    ui.add(
        egui::Button::new(rich)
            .min_size(vec2(35., 34.))
            .fill(if selected {
                Color32::from_rgb(39, 81, 79)
            } else {
                Color32::from_rgb(30, 35, 43)
            }),
    )
}

use egui::{Pos2,Rect,Key,TextEdit,text::{CCursor,CCursorRange,LayoutJob,TextFormat}};
use syntax::Text;
#[derive(Default)]
pub struct Code{
    pub block:bool,
    pub hits:Vec<(Rect,Path)>,
    pub typing:Option<f64>,
    pub caret:usize,
    pub select:Option<std::ops::Range<usize>>,
    pub fine:bool,
    pub touch:bool,
    pub scroll:f32,
    pub scroll_to:Option<f32>,
}
impl Lab{
    pub fn parameters<'a>(&self,d:&'a Doc)->&'a [Input]{
        self.edit.as_ref().map_or(&[],|e|&d.lib[&e.key].inputs)
    }
    pub fn text(&self)->&Text{&self.doc.text[self.side]}
    pub fn sync_text(&self,doc:&mut Doc){
        for side in 0..2{
            if doc.text[side]!=self.doc.text[side]{continue}
            if self.edit.is_some(){
                if side==self.side{
                    doc.text[side]=self.text().update(self.root(),self.root_in(doc),&doc.lib,self.parameters(doc));
                }
            }else{
                doc.text[side]=self.doc.text[side].update(&self.doc.roots[side],&doc.roots[side],&doc.lib,&[]);
            }
        }
    }
    pub fn input_text(&mut self,raw:String,now:f64,standalone:bool){
        self.dismiss();
        self.reset_view();
        let was_invalid=self.text().error.is_some();
        let mut d=self.doc.clone();
        let result=Text::parse(&raw,&d.lib,self.parameters(&d)).and_then(|(text,mut root)|{
            let expected=self.edit.as_ref().map_or(Shape,|e|d.lib[&e.key].output);
            let kind=self.kind(&root);
            if kind!=expected{return Err((0,format!("Expected a {expected:?} here")))}
            fn retain(old:&Node,new:&mut Node){
                if old.op==new.op{
                    new.origin.clone_from(&old.origin);
                    new.pipe=old.pipe;
                    for(a,b)in old.args.iter().zip(&mut new.args){retain(a,b)}
                }
            }
            retain(self.root(),&mut root);
            *self.root_mut(&mut d)=root;
            d.text[self.side]=text;
            self.preview(&d).map_err(|e|(0,e))
        });
        let repaired=was_invalid&&result.is_ok();
        match result{
            Ok(r)=>self.show(r),
            Err(error)=>{
                d=self.doc.clone();
                d.text[self.side]=Text{raw,error:Some(error),..default()};
            }
        }
        let old=std::mem::replace(&mut self.doc,d);
        if standalone || repaired || self.code.typing.is_none_or(|t|now-t>0.72){
            self.history.push(old)
        }
        self.code.typing=(!standalone&&!repaired).then_some(now);
    }
    pub fn select_literal(&mut self,p:&[usize]){
        self.code.select=self.text().spans.get(p).map(|s|s.token.clone());
        self.code.typing=None;
    }
    fn hit(&self,p:Pos2,touch:bool)->Option<Path>{
        self.code.hits.iter().filter(|(r,_)|r.distance_to_pos(p)<=if touch{14.}else{0.5})
        .min_by(|(a,_),(b,_)|a.distance_to_pos(p).total_cmp(&b.distance_to_pos(p))).map(|(_,p)|p.clone())
    }
    fn layout(&self,ui:&Ui,raw:&str,width:f32)->std::sync::Arc<egui::Galley>{
        let mut job=LayoutJob::default();
        job.wrap.max_width=width;
        let mut tokens=vec![];
        let text=self.text();
        let active=if self.menus.is_empty(){self.kept.as_ref()}else{Some(&self.path)};
        let mark=active.and_then(|p|text.spans.get(p)).map(|s|s.all.clone());
        let mut bracket=vec![];
        if raw==text.raw{
            for(p,s) in &text.spans {
                let n=self.root().at(p);
                let link=self.doc.lib.get(&n.op).is_some_and(|s|s.body.is_some());
                let color=if n.literal()||n.param().is_some(){GOLD}else if link{LINK}else{MINT};
                tokens.push((s.token.clone(),color,link));
            }
            let mut opens=vec![];
            for(i,c)in raw.char_indices(){
                if c=='(' {opens.push(i)}
                if c==')'&&let Some(a)=opens.pop()&&bracket.is_empty()&&(a..=i+1).contains(&self.code.caret){bracket=vec![a,i]}
            }
        }
        tokens.sort_by_key(|s|s.0.start);
        let mut pos=0;
        for (i,c) in raw.char_indices(){
            while pos<tokens.len()&&i>=tokens[pos].0.end{pos+=1}
            let token=tokens.get(pos).filter(|s|s.0.contains(&i));
            let (mut color,link)=token.map_or((Color32::from_gray(188),false),|t|(t.1,t.2));
            if bracket.contains(&i){color=Color32::WHITE}
            let bg=if bracket.contains(&i){Color32::from_rgb(63,86,118)}else if mark.as_ref().is_some_and(|r|r.contains(&i)){Color32::from_rgb(44,57,79)}else{Color32::TRANSPARENT};
            let mut fmt=TextFormat{font_id:egui::FontId::monospace(14.),line_height:Some(26.),color,background:bg,..default()};
            if link{fmt.underline=egui::Stroke::new(1.,LINK)}
            if text.error.as_ref().is_some_and(|(at,_)|*at==i){fmt.underline=egui::Stroke::new(2.,Color32::LIGHT_RED)}
            if let Some(last)=job.sections.last_mut() && last.format==fmt{
                job.text.push(c);last.byte_range.end+=c.len_utf8();
            }else{job.append(&raw[i..i+c.len_utf8()],0.,fmt)}
        }
        ui.fonts_mut(|f|f.layout_job(job))
    }
    pub fn tree(&mut self,ui:&mut Ui,height:f32){
        let id=ui.make_persistent_id(("code",self.side,self.edit.is_some()));
        let ctx=ui.ctx().clone();
        let (press,shift,touch,now)=ui.input(|i|(i.events.iter().find_map(|e|if let egui::Event::PointerButton{pressed:true,pos,..}=e{Some(*pos)}else{None}),i.modifiers.shift,i.has_touch_screen(),i.time));
        self.code.touch=touch;
        if let Some(at)=press && let Some(p)=self.hit(at,touch) && !shift && self.text().error.is_none() {
            self.code.typing=None;
            if self.root().at(&p).literal(){
                self.code.block=true;self.down(p,at);
                if ui.input(|i|i.pointer.primary_released()){self.gestures(&ctx)}
            }
        }
        let blocked=self.gesture.is_some()||self.code.block;
        if !blocked && let Some(range)=self.code.select.take(){
            let mut state=TextEdit::load_state(&ctx,id).unwrap_or_default();
            state.cursor.set_char_range(Some(CCursorRange::two(CCursor::new(range.start),CCursor::new(range.end))));
            state.store(&ctx,id);
            if !touch{ctx.memory_mut(|m|m.request_focus(id));}
        }
        let mut raw=self.text().raw.clone();
        let mut scroll=egui::ScrollArea::vertical().id_salt(id).max_height(height).auto_shrink([false,false]);
        if let Some(y)=self.code.scroll_to.take(){scroll=scroll.vertical_scroll_offset(y)}
        let area=scroll.show(ui,|ui|{
            ui.horizontal_top(|ui|{
                ui.add_space(22.);
                let mut layouter=|ui:&Ui,t:&dyn egui::TextBuffer,w:f32|self.layout(ui,t.as_str(),w);
                TextEdit::multiline(&mut raw).font(egui::FontId::monospace(14.)).id(id)
                    .desired_width(ui.available_width()).desired_rows(1).min_size(vec2(ui.available_width(),height-5.))
                    .frame(false).margin(0).interactive(!blocked).lock_focus(true).layouter(&mut layouter).show(ui)
            }).inner
        });
        self.code.scroll=area.state.offset.y;
        let out=area.inner;
        self.code.hits.clear();
        if let Some(c)=out.cursor_range{self.code.caret=c.primary.index}
        if out.response.changed(){
            self.input_text(raw,now,ui.input(|i|i.events.iter().any(|e|matches!(e,egui::Event::Paste(_)|egui::Event::Cut))));
            return
        }
        let mut hits=vec![];
        for(p,s)in &self.doc.text[self.side].spans{
            let rect=|i|out.galley.pos_from_cursor(CCursor::new(i)).translate(out.galley_pos.to_vec2());
            let token=rect(s.token.start).union(rect(s.token.end));
            if self.scroll_target.as_ref()==Some(p)&&!area.inner_rect.contains_rect(token){
                self.code.scroll_to=Some((self.code.scroll+token.center().y-area.inner_rect.center().y).max(0.))
            }
            let clipped=token.intersect(area.inner_rect);
            if clipped.is_positive(){hits.push((clipped,p.clone()))}
        }
        self.scroll_target=None;
        self.code.hits=hits;
        if blocked{return}
        if out.response.clicked()&&!shift{
            if let Some(p)=out.response.interact_pointer_pos().and_then(|p|self.hit(p,touch)){
                if !self.root().at(&p).literal(){
                    self.select(p);
                    if touch{out.response.surrender_focus()}
                }
            }else{self.dismiss()}
        }
        if ui.input(|i|i.key_pressed(Key::F6)||(i.modifiers.command&&i.key_pressed(Key::Period))) &&
            let Some((p,_))=self.text().spans.iter().filter(|(_,s)|s.all.contains(&self.code.caret)).max_by_key(|(p,_)|p.len()){
            self.select(p.clone())
        }
    }
}
