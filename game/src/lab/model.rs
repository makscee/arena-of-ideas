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
