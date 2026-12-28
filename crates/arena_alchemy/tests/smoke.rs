use arena_alchemy::*;

#[test]
fn hero_duels() {
    let c = Content::default();
    assert_eq!(c.heroes.len(), 37);
    let lethal_turn = c.fatigue_turn - 1 + 100u32.div_ceil(c.fatigue_percent);
    for (i, h) in c.heroes.iter().enumerate() {
        let a = make(&c, 1, h);
        a.validate(&c).unwrap();
        for other in &c.heroes {
            let b = make(&c, 2, other);
            let mut full = fight(
                &c,
                std::slice::from_ref(&a),
                std::slice::from_ref(&b),
                i as u32,
                Log::Full,
            );
            assert!(full.turns <= lethal_turn);
            full.events.clear();
            full.units.clear();
            full.name.clear();
            assert_eq!(
                full,
                fight(
                    &c,
                    std::slice::from_ref(&a),
                    std::slice::from_ref(&b),
                    i as u32,
                    Log::Result
                )
            );
        }
    }
}
