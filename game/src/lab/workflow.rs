use super::*;
use egui::{Context, Event, PointerButton, Pos2, RawInput, Rect, vec2};

struct View {
    lab: Lab,
    ctx: Context,
    width: f32,
}
impl Default for View {
    fn default() -> Self {
        Self { lab: Lab::default(), ctx: Context::default(), width: 410. }
    }
}
impl View {
    fn frame(&mut self, events: Vec<Event>) -> Vec<(String, Pos2)> {
        let input = RawInput { screen_rect:Some(Rect::from_min_size(Pos2::ZERO,vec2(self.width,700.))),events,..default() };
        self.ctx.run(input,|ctx|{
            egui::CentralPanel::default().show(ctx,|ui|self.lab.panel(ui));
        }).shapes.into_iter().filter_map(|s| match s.shape {
            egui::Shape::Text(t) => Some((t.galley.text().into(),t.visual_bounding_rect().center())),
            _=>None,
        }).collect()
    }
    fn pos(&mut self, name:&str)->Pos2{
        self.frame(vec![]);
        let labels=self.frame(vec![]);
        labels.iter().find(|(n,_)|n==name).unwrap_or_else(||panic!("missing {name}: {labels:?}")).1
    }
    fn press(&mut self, pos:Pos2, pressed:bool){
        self.frame(vec![Event::PointerMoved(pos),Event::PointerButton{pos,button:PointerButton::Primary,pressed,modifiers:default()}]);
    }
    fn click(&mut self, name:&str) {
        let pos=self.pos(name); self.press(pos,true); self.press(pos,false);
    }
    fn clicks(&mut self,names:&[&str]) {for name in names {self.click(name)}}
}
#[test]
fn orbit_walk() {
    let mut v=View::default();
    v.clicks(&["Orbit","Source","Repeat","Back","Expand","9","−","−","Close","Repeat","Save as…","count 7","Save & collapse","Undo"]);
    v.pos("Repeat");v.pos("7");
    v.clicks(&["Redo","Orbit2","Wrap","Spin","Use","Join","Add","Ring","Use"]);
    for label in ["Spin","Orbit2","Sparks","Halo","Ring"]{v.pos(label);}
}

#[test]
fn scrub_owns_the_pointer_until_release(){
    let mut v=View::default();
    let start=v.pos("9");
    let program=v.lab.program.clone();
    v.press(start,true);
    v.frame(vec![Event::PointerMoved(start-vec2(40.,0.))]);
    assert_eq!(v.lab.program.code,program.code);
    assert_ne!(v.lab.program.values,program.values);
    assert!(v.ctx.memory(|m|m.focused().is_none()));
    v.frame(vec![Event::PointerMoved(start)]);
    v.press(start,false);
    assert_eq!(v.lab.program,program);
    assert!(!v.frame(vec![]).iter().any(|(n,_)|n=="Set value"));
    v.press(start,true);
    v.frame(vec![Event::PointerMoved(start-vec2(20.,0.))]);
    v.press(start-vec2(20.,70.),false);
    assert_eq!(v.lab.program,program);
}
