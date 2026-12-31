use super::*;
#[test]
fn every_catalog_default_is_well_typed_and_bounded() {
    let mut doc = Doc::default();
    for (key, s) in doc.lib.clone() {
        let call = s.call(&key);
        doc.roots[0] = if s.output == Shape {
            call
        } else {
            Node::call("Disc", vec![call])
        };
        assert!(doc.render().is_ok(), "{key}");
    }
    doc.lib.get_mut("Orbit").unwrap().body = Some(recipe("Orbit(2,34)"));
    doc.roots[0] = recipe("Orbit(2,34)");
    assert!(doc.render().is_err());
}
