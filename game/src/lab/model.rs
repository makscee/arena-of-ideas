use super::*;

pub type Path = Vec<usize>;
pub fn child(path: &[usize], i: usize) -> Path {
    let mut next = path.to_vec();
    next.push(i);
    next
}
#[derive(Clone, PartialEq, Debug)]
pub struct Doc {
    pub roots: [Node; 2],
    pub text: [syntax::Text; 2],
    pub lib: Library,
}
impl Default for Doc {
    fn default() -> Self {
        let lib = library();
        let (left, a) = syntax::Text::parse(syntax::START, &lib, &[]).unwrap();
        let (right, b) = syntax::Text::parse("Jelly(91, 67)", &lib, &[]).unwrap();
        Self {
            roots: [a, b],
            text: [left, right],
            lib,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Wrap,
    Swap,
    Add,
    Replace,
}
impl Action {
    pub fn title(self) -> &'static str {
        match self {
            Self::Wrap => "Wrap",
            Self::Swap => "Swap wrapper",
            Self::Add => "Add",
            Self::Replace => "Replace",
        }
    }
}
const MAX_NAME: usize = 30;

impl Doc {
    pub fn name(&self, n: &Node) -> String {
        if n.literal() {
            format!("{}", n.value)
        } else {
            self.lib
                .get(&n.op)
                .map_or_else(|| n.op.clone(), |s| s.name.clone())
        }
    }
    pub fn fresh(&self, base: &str) -> String {
        let stem = base.trim_end_matches(|c: char| c.is_ascii_digit());
        (2..)
            .map(|i| {
                let suffix = i.to_string();
                let prefix = &stem[..stem.len().min(MAX_NAME - suffix.len())];
                format!("{prefix}{suffix}")
            })
            .find(|k| self.available(k))
            .unwrap()
    }
    pub fn available(&self, name: &str) -> bool {
        name.len() <= MAX_NAME
            && expression::identifier(name)
            && syntax::alias(name) == name
            && !self.lib.values().any(|s| s.name.eq_ignore_ascii_case(name))
    }
    pub fn expand(&self, n: &Node) -> Node {
        let spec = &self.lib[&n.op];
        let mut body = spec.body.as_ref().unwrap().bind(&n.args);
        body.origin = Some(spec.name.clone());
        body
    }
    pub fn uses(&self, key: &str) -> (usize, Vec<String>) {
        fn count(n: &Node, key: &str, lib: &Library, cache: &mut BTreeMap<String, usize>) -> usize {
            let mut total = usize::from(n.op == key);
            if let Some(body) = lib.get(&n.op).and_then(|s| s.body.as_ref()) {
                let nested = if let Some(&v) = cache.get(&n.op) {
                    v
                } else {
                    cache.insert(n.op.clone(), 0);
                    let v = count(body, key, lib, cache);
                    cache.insert(n.op.clone(), v);
                    v
                };
                total = total.saturating_add(nested);
            }
            n.args.iter().fold(total, |sum, a| {
                sum.saturating_add(count(a, key, lib, cache))
            })
        }
        let mut cache = BTreeMap::new();
        let mut names = vec![];
        let mut total = 0usize;
        for (root, side) in self.roots.iter().zip(["Left", "Right"]) {
            let uses = count(root, key, &self.lib, &mut cache);
            if uses > 0 {
                names.push(format!("{side} × {uses}"));
                total = total.saturating_add(uses)
            }
        }
        for spec in self.lib.values() {
            if spec
                .body
                .iter()
                .chain(spec.inputs.iter().map(|s| &s.sample))
                .any(|body| count(body, key, &self.lib, &mut cache) > 0)
            {
                names.push(spec.name.clone());
            }
        }
        (total, names)
    }
    // A definition can be reachable only from another library item. Validate
    // those paths too, including defaults, before publishing a shared edit.
    pub fn validate_recipes(&self) -> Result<(), String> {
        let mut check = self.clone();
        for (key, spec) in &self.lib {
            if spec.body.is_none() {
                continue;
            }
            let mut call = spec.call(key);
            if spec.output == Number {
                call = Node::call("Disc", vec![call]);
            }
            check.roots = [call, recipe("Disc(1)")];
            check.render().map_err(|e| format!("{} · {e}", spec.name))?;
        }
        Ok(())
    }
    pub fn new_key(&self) -> String {
        (self.lib.len()..)
            .map(|i| format!("user{i}"))
            .find(|key| !self.lib.contains_key(key))
            .unwrap()
    }
    // A saved recipe outlives Undo, even when it uses a newly duplicated
    // dependency or an optional argument that did not yet exist.
    pub fn retain_recipe(&mut self, current: &Library, key: &str) {
        if self.lib.contains_key(key) {
            return;
        }
        let mut spec = current[key].clone();
        if !self.available(&spec.name) {
            spec.name = self.fresh(&spec.name);
        }
        fn reconcile(old: &mut Doc, current: &Library, n: &mut Node) {
            if n.literal() || n.param().is_some() {
                return;
            }
            old.retain_recipe(current, &n.op);
            let caller = &old.lib[&n.op];
            if caller.body.is_some() {
                n.args.truncate(caller.inputs.len());
            }
            for arg in &mut n.args {
                reconcile(old, current, arg);
            }
        }
        for node in spec
            .body
            .iter_mut()
            .chain(spec.inputs.iter_mut().map(|s| &mut s.sample))
        {
            reconcile(self, current, node);
        }
        self.lib.insert(key.into(), spec);
    }
    pub fn expose(&mut self, key: &str, path: &[usize], slot: Input) {
        let s = self.lib.get_mut(key).unwrap();
        let index = s.inputs.len();
        *s.body.as_mut().unwrap().at_mut(path) = Node::call(&format!("${index}"), vec![]);
        s.inputs.push(slot.clone());
        for root in &mut self.roots {
            supply(root, key, &slot)
        }
        for spec in self.lib.values_mut() {
            if let Some(body) = &mut spec.body {
                supply(body, key, &slot)
            }
            for input in &mut spec.inputs {
                supply(&mut input.sample, key, &slot)
            }
        }
    }
}

pub fn unique(inputs: &[Input], name: &str) -> String {
    std::iter::once(name.to_owned())
        .chain((2..).map(|i| format!("{name}{i}")))
        .find(|s| inputs.iter().all(|i| i.name != *s))
        .unwrap()
}

impl Lab {
    pub fn root_in<'a>(&self, doc: &'a Doc) -> &'a Node {
        if let Some(edit) = &self.edit {
            doc.lib[&edit.key].body.as_ref().unwrap()
        } else {
            &doc.roots[self.side]
        }
    }
    pub fn root_mut<'a>(&self, doc: &'a mut Doc) -> &'a mut Node {
        if let Some(edit) = &self.edit {
            doc.lib.get_mut(&edit.key).unwrap().body.as_mut().unwrap()
        } else {
            &mut doc.roots[self.side]
        }
    }
    pub fn root(&self) -> &Node {
        self.root_in(&self.doc)
    }
    pub fn selected(&self) -> &Node {
        self.root().at(&self.path)
    }
    pub fn kind(&self, n: &Node) -> Kind {
        if n.literal() {
            Number
        } else if let Some(i) = n.param() {
            self.doc.lib[&self.edit.as_ref().unwrap().key].inputs[i].kind
        } else {
            self.doc.lib[&n.op].output
        }
    }
    pub fn slot(&self, path: &[usize]) -> Input {
        let n = self.root().at(path);
        if let Some((i, parent)) = path.split_last() {
            let owner = self.root().at(parent);
            if owner.op != "Join" {
                let mut input = self.doc.lib[&owner.op].inputs[*i].clone();
                if *i == 0 && matches!(owner.op.as_str(), "Wave" | "Plus" | "Times" | "Minus") {
                    input.range = self.slot(parent).range;
                }
                return input;
            }
        }
        Input::new(
            if self.kind(n) == Shape {
                "part"
            } else {
                "value"
            },
            self.kind(n),
            n.clone(),
        )
    }
    pub fn label(&self, n: &Node) -> String {
        if let Some(i) = n.param() {
            self.doc.lib[&self.edit.as_ref().unwrap().key].inputs[i]
                .name
                .clone()
        } else {
            self.doc.name(n)
        }
    }
    pub fn wrapper(&self, n: &Node) -> Option<usize> {
        if let Some(i) = n.pipe {
            return Some(i);
        }
        let s = self.doc.lib.get(&n.op)?;
        if n.op == "Join" || s.body.is_some() {
            return None;
        }
        let slots = s.slots(s.output);
        if s.output == Number {
            return slots.first().copied();
        }
        if slots.len() == 1 {
            Some(slots[0])
        } else {
            None
        }
    }
    pub fn choices(&self, action: Action, key: &str) -> Vec<usize> {
        let target = self.selected();
        let spec = &self.doc.lib[key];
        if spec.hidden
            || spec.output != self.kind(target)
            || self.edit.as_ref().is_some_and(|e| e.key == key)
        {
            return vec![];
        }
        if matches!(action, Action::Add | Action::Replace) {
            return vec![0];
        }
        if key == "Join" && action == Action::Swap {
            return vec![];
        }
        spec.slots(self.kind(target))
    }
    pub fn offer(&self, action: Action, key: &str, slot: usize) -> (Doc, Path) {
        let mut doc = self.doc.clone();
        let mut path = self.path.clone();
        let node = self.selected();
        let mut new = doc.lib[key].call(key);
        let root = self.root_mut(&mut doc);
        match action {
            Action::Wrap | Action::Swap => {
                let inside = if action == Action::Swap {
                    &node.args[self.wrapper(node).unwrap()]
                } else {
                    node
                };
                new.args[slot] = inside.clone();
                new.pipe = Some(slot);
            }
            Action::Replace => {}
            Action::Add if self.kind(node) == Number => {
                new = Node::call("Plus", vec![node.clone(), new]);
                *root.at_mut(&path) = new;
                path.push(1);
                return (doc, path);
            }
            Action::Add => {
                let mut insert = None;
                if node.op != "Join"
                    && let Some((&idx, parent)) = path.split_last()
                    && root.at(parent).op == "Join"
                    && root.at(parent).args.len() < 8
                {
                    insert = Some(idx + 1);
                    path.pop();
                }
                let group = root.at_mut(&path);
                let joined = group.op == "Join" && group.args.len() < 8;
                let count = if joined { group.args.len() } else { 1 };
                let offset = if key == "Eye" {
                    let mut eyes = 0;
                    group.walk(&mut vec![], &mut |_, n| eyes += usize::from(n.op == "Eye"));
                    Some((if eyes % 2 == 0 { 28. } else { -28. }, 10.))
                } else if matches!(
                    key,
                    "Disc" | "Tile" | "Diamond" | "Oval" | "Thread" | "Fin" | "Ring"
                ) && !(key == "Ring"
                    && joined
                    && group.args.iter().all(|n| n.op != "Ring" && n.op != "Move")
                    && group
                        .args
                        .iter()
                        .any(|n| matches!(n.op.as_str(), "Repeat" | "Orbit" | "Spin" | "Sparks")))
                {
                    let offsets = [
                        (114., 0.),
                        (-114., 0.),
                        (0., 114.),
                        (0., -114.),
                        (103., 103.),
                        (-103., 103.),
                        (103., -103.),
                    ];
                    new = Node::call("Scale", vec![Node::number(0.4), new]);
                    Some(offsets[count - 1])
                } else if group == &new || group.args.contains(&new) {
                    Some((30., 0.))
                } else {
                    None
                };
                if let Some((x, y)) = offset {
                    new = Node::call("Move", vec![Node::number(x), Node::number(y), new]);
                }
                if joined {
                    let i = insert.unwrap_or(count);
                    group.args.insert(i, new);
                    path.push(i);
                } else {
                    *group = Node::call("Join", vec![group.clone(), new]);
                    path.push(1);
                }
                return (doc, path);
            }
        }
        *root.at_mut(&path) = new;
        (doc, path)
    }
    pub fn remove(&self) -> Option<(Doc, Path)> {
        let mut doc = self.doc.clone();
        let mut path = self.path.clone();
        let root = self.root_mut(&mut doc);
        while let Some(i) = path.pop() {
            let parent = root.at_mut(&path);
            if parent.op == "Join" {
                parent.args.remove(i);
                if parent.args.len() == 1 {
                    *parent = parent.args.remove(0)
                }
                return Some((doc, path));
            }
            if self.wrapper(parent) != Some(i) {
                break;
            }
        }
        None
    }
    pub fn extract(&self, name: &str, exposed: &[Path]) -> (Spec, Node) {
        let mut body = self.selected().clone();
        let mut inputs = vec![];
        let mut arguments = vec![];
        let mut covered: Vec<Path> = vec![];
        self.selected().walk(&mut vec![], &mut |rel, n| {
            if covered.iter().any(|p| rel.starts_with(p)) {
                return;
            }
            if exposed.contains(rel)
                || n.param().is_some()
                || matches!(n.op.as_str(), "Index" | "Time")
            {
                let mut path = self.path.clone();
                path.extend(rel);
                let mut slot = self.slot(&path);
                slot.name = unique(&inputs, &slot.name);
                slot.sample = n.clone();
                if let Some(e) = &self.edit {
                    slot.sample = n.bind(&self.doc.roots[self.side].at(&e.path).args);
                }
                *body.at_mut(rel) = Node::call(&format!("${}", inputs.len()), vec![]);
                inputs.push(slot);
                arguments.push(n.clone());
                covered.push(rel.clone());
            }
        });
        (
            Spec {
                name: name.into(),
                group: "Mine",
                help: "Saved for this session.",
                inputs,
                body: Some(body),
                revision: 0,
                hidden: false,
                output: self.kind(self.selected()),
            },
            Node::call(&self.doc.new_key(), arguments),
        )
    }
}

pub fn supply(n: &mut Node, key: &str, slot: &Input) {
    for arg in &mut n.args {
        supply(arg, key, slot)
    }
    if n.op == key {
        n.args.push(slot.sample.clone());
    }
}
