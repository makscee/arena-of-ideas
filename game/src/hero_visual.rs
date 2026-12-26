//! Shared hero visual expression catalog and WGSL form compiler.
//! Reuses the Visual Lab compiler modules directly so `arena-review` compiles the
//! exact same `.expr` hero visuals into `spirit.wgsl` without pulling in the Lab UI.
#![allow(dead_code)]

use crate::expression::{self, Program};
use bevy::prelude::default;
use std::collections::BTreeMap;

#[path = "lab/catalog.rs"]
mod catalog;
#[path = "lab/model.rs"]
mod model;
#[path = "lab/render.rs"]
mod render;
#[path = "lab/syntax.rs"]
mod syntax;

use catalog::*;
use model::*;

#[path = "lab/hero_form.rs"]
mod hero_form;
pub(crate) use hero_form::Visual;
pub use hero_form::{VISUALS, compile_hero_form, visual_index, visual_linear};
pub(crate) use render::reserve_forms;
