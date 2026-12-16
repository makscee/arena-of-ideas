//! Replacement is a single visit. Every trial is derived from the same
//! call and source, even after previewing a shorter signature.
use super::*;
use syntax::{Text, symbol};
pub struct Visit {
    pub before: Doc,
    scroll: f32,
    caret: usize,
    pub summary: String,
}
#[derive(Default)]
pub struct Match {
    slots: Vec<Option<usize>>,
    pub rank: (usize, usize, usize),
    info: String,
}
impl Lab {
    pub fn begin_replace(&mut self) {
        self.finish_replace(false);
        self.visit = Some(Visit {
            before: self.doc.clone(),
            scroll: self.code.scroll,
            caret: self.code.caret,
            summary: String::new(),
        });
        self.code.typing = None;
    }
    pub fn finish_replace(&mut self, cancel: bool) {
        let Some(v) = self.visit.take() else { return };
        if cancel {
            self.doc = v.before;
            self.code.scroll_to = Some(v.scroll);
            self.code.select = Some(v.caret..v.caret);
            self.show(self.preview(&self.doc).unwrap());
        } else if self.doc != v.before {
            self.history.push(v.before);
            self.kept = Some(self.path.clone());
        }
    }
    pub fn original(&self) -> &Node {
        self.visit.as_ref().map_or_else(
            || self.selected(),
            |v| self.root_in(&v.before).at(&self.path),
        )
    }
    pub fn matching(&self, spec: &Spec) -> Match {
        let n = self.original();
        let old = self.doc.lib.get(&n.op);
        let name = |i: usize| {
            old.and_then(|s| s.inputs.get(i))
                .map_or("part", |s| &s.name)
        };
        let mut slots = vec![None; spec.inputs.len()];
        let mut taken = vec![false; n.args.len()];
        let legal = |j: usize, i: usize| {
            let slot = &spec.inputs[j];
            let arg = &n.args[i];
            if self.kind(arg) != slot.kind {
                return false;
            }
            if slot.kind == Shape {
                return true;
            }
            let mut variable = false;
            arg.walk(&mut vec![], &mut |_, v| {
                variable |= v.param().is_some()
                    || matches!(v.op.as_str(), "Time" | "Index" | "Wave")
                    || self.doc.lib.get(&v.op).is_some_and(|s| s.body.is_some());
            });
            if variable {
                // A changing angle, width, etc. has no whole-count guarantee.
                // Keep dynamic counts only when the old slot is itself a count.
                return slot.range.max != 24.
                    || old
                        .and_then(|s| s.inputs.get(i))
                        .is_some_and(|s| s.range.max == 24.);
            }
            slot.range
                .valid(thumbs::evaluate(&self.doc.lib, arg, 0., 0.))
        };
        let mut named = 0;
        for (j, slot) in spec.inputs.iter().enumerate() {
            if let Some(i) =
                (0..n.args.len()).find(|&i| !taken[i] && name(i) == slot.name && legal(j, i))
            {
                slots[j] = Some(i);
                taken[i] = true;
                named += 1;
            }
        }
        // Augment the assignment if a constrained slot needs an earlier
        // choice. First prefer free inputs in their original positions.
        fn assign(
            j: usize,
            slots: &mut [Option<usize>],
            seen: &mut [bool],
            legal: &impl Fn(usize, usize) -> bool,
        ) -> bool {
            let mut candidates = (0..seen.len())
                .filter(|&i| !seen[i] && legal(j, i))
                .collect::<Vec<_>>();
            candidates.sort_by_key(|&i| (slots.contains(&Some(i)), i != j));
            for i in candidates {
                if seen[i] {
                    continue;
                }
                seen[i] = true;
                if let Some(other) = slots.iter().position(|k| *k == Some(i))
                    && !assign(other, slots, seen, legal)
                {
                    continue;
                }
                slots[j] = Some(i);
                return true;
            }
            false
        }
        for j in 0..slots.len() {
            if slots[j].is_none() {
                assign(j, &mut slots, &mut taken.clone(), &legal);
            }
        }
        let count = slots.iter().flatten().count();
        let changes = slots.len() + n.args.len() - 2 * count;
        let group = if changes == 0 && count == named {
            0
        } else if count == n.args.len() && count > 0 {
            1
        } else if count > 0 {
            2
        } else {
            3
        };
        let mut notes = vec![];
        for (j, i) in slots.iter().enumerate() {
            match i {
                None => notes.push(format!("+ {}", spec.inputs[j].name)),
                Some(i) if name(*i) != spec.inputs[j].name => {
                    notes.push(format!("{} → {}", name(*i), spec.inputs[j].name))
                }
                _ => {}
            }
        }
        for i in 0..n.args.len() {
            if !slots.contains(&Some(i)) {
                notes.push(format!("− {}", name(i)))
            }
        }
        Match {
            slots,
            rank: (group, usize::MAX - named, changes),
            info: if notes.is_empty() {
                "All inputs kept".into()
            } else {
                notes.join(" · ")
            },
        }
    }
    pub fn trial(&mut self, key: &str) {
        let v = self.visit.as_ref().unwrap();
        let mut d = v.before.clone();
        let old = self.original();
        let spec = &d.lib[key];
        let m = self.matching(spec);
        let mut new = spec.call(key);
        let text = &d.text[self.side];
        let span = text.spans[&self.path].clone();
        let mut pieces = vec![];
        for (j, i) in m.slots.iter().enumerate() {
            let piece = if let Some(i) = i {
                new.args[j] = old.args[*i].clone();
                text.raw[text.spans[&child(&self.path, *i)].all.clone()].to_owned()
            } else {
                syntax::print(&new.args[j], &d.lib, self.parameters(&d), 0, usize::MAX)
            };
            pieces.push(piece)
        }
        let mut raw = text.raw.clone();
        let name = symbol(&spec.name);
        let token = &raw[span.token.clone()];
        let same = pieces.len() == old.args.len()
            && m.slots.iter().copied().eq((0..pieces.len()).map(Some));
        if same && !pieces.is_empty() && expression::identifier(token) {
            raw.replace_range(span.token.clone(), name)
        } else {
            let s = if matches!(name, "t" | "i") {
                name.to_owned()
            } else {
                format!("{name}({})", pieces.join(", "))
            };
            raw.replace_range(span.all.clone(), &s)
        }
        let result = Text::parse(&raw, &d.lib, self.parameters(&d)).and_then(|(text, _)| {
            *self.root_mut(&mut d).at_mut(&self.path) = new;
            d.text[self.side] = text;
            self.preview(&d).map_err(|e| (0, e))
        });
        match result {
            Ok(r) => {
                self.doc = d;
                self.show(r);
                self.focus = 0.;
                self.picked = key.into();
                self.error.clear();
                self.visit.as_mut().unwrap().summary = m.info;
                self.code.select = Some(span.token.start..span.token.start);
            }
            Err((_, e)) => self.error = e,
        }
    }
}
