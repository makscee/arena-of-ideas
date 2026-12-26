//! Arrow vocabulary is shared between the full board and a firing wave.
use super::rules;
use arena_core::constellation::Direction;

pub fn words(key: &str, dir: Direction) -> (&'static str, &'static str) {
    let port = rules::port_spec(key, dir).expect("a placed edge has a port");
    let when = match key {
        "wound" => "another ally loses HP",
        "hurt" => "loses HP",
        "strike" => "after strike",
        "shatter" => "Shield breaks",
        "falls" => "ally dies",
        "recovery" => "ally heals",
        "move" => "this unit changes slots",
        "shield" | "expose" if dir == Direction::Up => "at once",
        "shield" => "on block",
        "expose" => "after hit",
        "thorn" if dir == Direction::Down => "on HP loss",
        "thorn" | "shot" => "on hit",
        _ => &port.moment,
    };
    let who = match port.recipient.as_str() {
        "the hurt ally" => "that ally",
        "the shield bearer" => "this unit",
        "the attacker who hurt the ally" | "the attacker who broke the Shield" => "attacker",
        "the opponent just struck" => "opponent",
        "the living previous occupant" => "previous occupant",
        other => other.trim_start_matches("the "),
    };
    (when, who)
}

pub fn root_recipient(key: &str) -> &'static str {
    if rules::entry_spec(key).is_some_and(|e| e.is_trigger) {
        "self"
    } else {
        "this unit"
    }
}

pub fn recipient(parent: &str, dir: Direction, who: &'static str) -> &'static str {
    match (parent, dir) {
        ("wound" | "hurt", Direction::Up) => "self",
        ("shield" | "thorn", Direction::Right) => {
            if who == "attacker" {
                "its attacker"
            } else {
                "attacker"
            }
        }
        ("shield" | "thorn" | "shot" | "expose", _) => who,
        _ => words(parent, dir).1,
    }
}
