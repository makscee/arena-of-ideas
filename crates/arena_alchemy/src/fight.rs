use crate::*;
use serde::{Deserialize,Serialize};
use std::collections::{BTreeMap,VecDeque};

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Log {Full,Result}
#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize,Deserialize)]
pub enum Winner {A,B,#[serde(rename="draw")]Draw,#[cfg(test)]#[serde(rename="unfinished")]Unfinished}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
pub struct Fight {
 pub name:String,pub seed:u32,pub budget:u32,pub units:Vec<BattleUnit>,pub events:Vec<Event>,
 pub winner:Winner,pub turns:u32,pub triggers_per_turn:Vec<u32>,pub spent:bool,pub biggest_hit:u32,
 pub survivors:[usize;2],pub stats:Vec<Stats>,
}
#[derive(Clone,Copy,Default,Debug,PartialEq,Eq,Serialize,Deserialize)]
pub struct Stats {pub side:usize,pub index:usize,pub triggers:u32,pub damage:u32}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
pub struct BattleUnit {pub id:String,pub side:String,pub look:String,pub looks:Vec<String>,pub trigger:Option<Trigger>,pub nodes:Vec<Node>, pub spots:Vec<Spot>}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq,Serialize,Deserialize)]
pub struct State {pub alive:bool,pub rank:i8,pub p:u32,pub hp:i32,pub max:u32,pub sh:u32,pub expose:u32,pub plague:u32,pub bomb:u32}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
pub struct Event {pub i:usize,pub turn:u32,pub round:u32,pub budget:u32,
 #[serde(skip_serializing_if="Option::is_none")]pub cause:Option<usize>,pub after:BTreeMap<String,State>,pub queue:Vec<String>,
 #[serde(flatten)]pub kind:EventKind}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(tag="type",rename_all="lowercase")]
pub enum EventKind {
 Begin,Turn{n:u32},End{winner:Winner},
 Strike{unit:String,target:String,a:u32},
 Queue{unit:String,trigger:Trigger,a:u32,c:u32},
 Trigger{unit:String,trigger:Trigger,a:u32,c:u32},
 Node{unit:String,node:usize,parent:i8,ability:Ability,level:u32,from:Number,a:u32,c:u32,targets:Vec<Effect>,
 #[serde(skip_serializing_if="Option::is_none")]sacrifice:Option<String>,
 #[serde(default,skip_serializing_if="std::ops::Not::not")]fizzle:bool},
 Done{unit:String},Spent{dropped:Vec<String>},Slam{kind:String,hits:Vec<Hit>},
 Death{unit:String,killer:Option<String>},Bomb{unit:String,n:u32,targets:Vec<String>},
 Summon{unit:String,n:u32},Fatigue{percent:u32,hits:Vec<Hit>},
}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
pub struct Hit {pub unit:String,pub total:u32,pub soak:u32,pub lost:u32,pub parts:Vec<Part>}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
pub struct Part {pub src:Option<String>,pub node:OriginNode,pub a:u32,pub c:u32}
#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(untagged)]
pub enum OriginNode {Index(usize),Kind(DamageKind)}
#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="lowercase")]
pub enum DamageKind {Strike,Bomb,Plague,Fatigue}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
pub struct Effect {pub unit:String,#[serde(flatten)]pub effect:Change}
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(untagged)]
pub enum Change {
 Damage{a:u32,c:u32,damage:u32,exposed:bool},Shield{shield:u32},Heal{heal:u32},Vitality{vitality:u32},Strength{strength:u32},Plague{plague:u32},Bomb{bomb:u32},Expose{expose:u32},Summon{summon:u32,#[serde(default,skip_serializing_if="std::ops::Not::not")]revived:bool}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize,Deserialize)]
pub struct Number {pub a:u32,pub c:u32}
impl Number {
 fn one(a:u32)->Self{Self{a,c:1}}
 fn cap(a:u32,c:u32)->Self{let a=a.min(CAP);Self{a,c:c.clamp(1,CAP/a.max(1))}}
 fn total(self)->u32{mul(self.a,self.c)}
}
