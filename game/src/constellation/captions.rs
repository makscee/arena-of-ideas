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
        "recovery" => "Heal restores HP",
        "death" => "this unit dies",
        "slain" => "enemy dies",
        "arrive" => "enemy summoned",
        "join" => "ally summoned",
        "blood" => "enemy wounded outside strike",
        "move" => "this unit changes slots",
        "shield" | "expose" if dir == Direction::Up => "at once",
        "shield" => "on block",
        "expose" => "after hit",
        "thorn" if dir == Direction::Down => "on HP loss",
        "thorn" | "shot" => "on hit",
        "silence" | "curse" if dir == Direction::Up => "at once",
        "silence" => "on prevention",
        "curse" => "on damage",
        "summon" => match dir {
            Direction::Up | Direction::Left => "on arrival",
            Direction::Right => "on HP loss",
            Direction::Down => "on death",
        },
        "plague" => match dir {
            Direction::Up => "on damage",
            Direction::Right => "Skeleton strikes",
            _ => "Skeleton dies",
        },
        "revive" => "on return",
        "feast" => "on theft",
        "bone" if dir == Direction::Right => "shard hits",
        "betray" => "forced hit",
        "bomb" if dir == Direction::Right => "blast hits",
        "bomb" => "on death",
        _ => &port.moment,
    };
    let who = match port.recipient.as_str() {
        "the hurt ally" => "that ally",
        "the shield bearer" => "this unit",
        "the attacker who hurt the ally" | "the attacker who broke the Shield" => "attacker",
        "the opponent just struck" => "opponent",
        "the living previous occupant" => "previous occupant",
        "the ally whose Shield broke" => "that ally",
        "the unit that cast Revive" => "rescuer",
        "the unit that summoned it" => "summoner",
        "the ally who stole HP" => "thief",
        "the neighbor" => "neighbour",
        "the neighbor hit" => "neighbour hit",
        "the opponent it struck" => "its opponent",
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
            if matches!(who, "attacker" | "opponent" | "its opponent") {
                "its attacker"
            } else {
                "attacker"
            }
        }
        ("shield" | "thorn" | "shot" | "expose" | "curse" | "silence", _) => who,
        _ => words(parent, dir).1,
    }
}
