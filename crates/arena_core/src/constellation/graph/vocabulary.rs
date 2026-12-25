//! Library 04 placement vocabulary. Sides assume ordinary opposing attackers
//! and same-side sources. A port does not promise a combat target or a hit.
use super::Direction::{self, *};

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Input {
    Trigger,
    Live,
    Dead,
    Either,
    Friendly,
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Life {
    Live,
    Dead,
    Contact,
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Relation {
    Same,
    Opposite,
    Ally,
    Foe,
}

macro_rules! labels {
    ($name:ident { $($variant:ident => $text:literal),+ $(,)? }) => {
        #[derive(Debug, Copy, Clone, PartialEq, Eq)]
        pub enum $name { $($variant),+ }

        impl $name {
            pub fn label(self) -> &'static str {
                match self { $(Self::$variant => $text),+ }
            }
        }
    };
}

labels!(Moment {
    Triggered => "",
    Apply => "on application",
    Absorb => "on each absorption",
    Impact => "on impact",
    Exchange => "on exchange",
    Retaliate => "when Thorns hits",
    Wounded => "when the bearer loses HP",
    Arrival => "when the Treant arrives",
    TreantHurt => "when the Treant loses HP",
    TreantDeath => "when the Treant dies",
    Infection => "each time Plague deals damage",
    Strike => "each time the Skeleton strikes",
    SkeletonDeath => "when the Skeleton dies",
    Return => "on a successful return",
    Sacrifice => "on sacrifice",
    Shard => "on each shard hit",
    Theft => "when HP is stolen",
    ForcedHit => "on each forced hit",
    Blast => "on each blast hit",
    Death => "when the bearer dies",
    Prevent => "whenever Silence prevents an activation",
    Amplify => "after each amplified hit",
    CurseDamage => "after Curse deals damage",
});

labels!(Role {
    Owner => "self",
    Opponent => "the opponent just struck",
    Attacker => "the attacker",
    Killer => "the killer",
    FallenAlly => "the fallen ally",
    FallenSelf => "this fallen unit",
    NewEnemy => "the new enemy",
    Summoner => "its summoner",
    HurtAlly => "the hurt ally",
    AllyAttacker => "the attacker who hurt the ally",
    NewAlly => "the new ally",
    FallenEnemy => "the fallen enemy",
    Previous => "the living previous occupant",
    Unshielded => "the ally whose Shield broke",
    Breaker => "the attacker who broke the Shield",
    WoundedEnemy => "the wounded enemy",
    DamageSource => "the source of damage",
    Healed => "the healed ally",
    Healer => "the healer",
    Hit => "the unit hit",
    ShieldBearer => "the shield bearer",
    Original => "the original unit",
    Neighbor => "the neighbor",
    Bearer => "the bearer",
    Treant => "the Treant",
    TreantAttacker => "its attacker",
    FallenTreant => "the fallen Treant",
    TreantSummoner => "the unit that summoned it",
    Infected => "the infected unit",
    SkeletonOpponent => "the opponent it struck",
    FallenSkeleton => "the fallen Skeleton",
    Rescuer => "the unit that cast Revive",
    EnemyHit => "the enemy hit",
    Prey => "the marked prey",
    Thief => "the ally who stole HP",
    ForcedAttacker => "the forced attacker",
    NeighborHit => "the neighbor hit",
    FallenBearer => "the fallen bearer",
    Silenced => "the silenced unit",
    Exposed => "the exposed unit",
    Cursed => "the cursed unit",
});

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct Output {
    pub direction: Direction,
    pub moment: Moment,
    pub role: Role,
    pub relation: Relation,
    pub life: Life,
}

pub(super) struct Part {
    pub input: Input,
    pub name: &'static str,
    pub action: &'static str,
    pub outputs: &'static [Output],
}

// Direction order is also the stable reading order. Group shared moments
// when reading siblings, independent of the order the player placed them.
macro_rules! part {
    ($input:ident, $name:literal, $action:literal $(, $d:ident $when:ident $who:ident $side:ident $life:ident)* $(,)?) => {
        Part {
            input: Input::$input, name: $name, action: $action,
            outputs: &[$(Output {
                direction: $d, moment: Moment::$when, role: Role::$who,
                relation: Relation::$side, life: Life::$life,
            }),*],
        }
    };
}

pub(super) fn part(key: &str) -> Option<Part> {
    Some(match key {
        "strike" => part!(Trigger, "After surviving a strike", "",
            Up Triggered Owner Same Live, Right Triggered Opponent Foe Live),
        "hurt" => part!(Trigger, "When this unit loses HP and survives", "",
            Up Triggered Owner Same Live, Right Triggered Attacker Foe Live),
        "falls" => part!(Trigger, "When another ally dies", "",
            Up Triggered Owner Same Live, Right Triggered Killer Foe Live, Down Triggered FallenAlly Same Dead),
        "death" => part!(Trigger, "When this unit dies", "",
            Right Triggered Killer Foe Live, Down Triggered FallenSelf Same Dead),
        "arrive" => part!(Trigger, "When an enemy is summoned", "",
            Up Triggered Owner Same Live, Right Triggered NewEnemy Foe Live, Left Triggered Summoner Foe Live),
        "wound" => {
            part!(Trigger, "When this unit survives and another ally loses HP, even on a lethal hit", "",
            Up Triggered Owner Same Live, Right Triggered HurtAlly Ally Live, Left Triggered AllyAttacker Foe Live)
        }
        "join" => part!(Trigger, "When another ally is summoned", "",
            Up Triggered Owner Same Live, Right Triggered NewAlly Ally Live, Left Triggered Summoner Ally Live),
        "slain" => part!(Trigger, "When an enemy dies", "",
            Up Triggered Owner Same Live, Right Triggered Killer Ally Live, Down Triggered FallenEnemy Foe Dead),
        "move" => part!(Trigger, "When this unit changes slots", "",
            Up Triggered Owner Same Live, Right Triggered Previous Ally Live),
        "shatter" => part!(Trigger, "When another ally loses its last Shield point", "",
            Up Triggered Owner Same Live, Right Triggered Unshielded Ally Live, Left Triggered Breaker Foe Live),
        "blood" => {
            part!(Trigger, "When this unit survives and an enemy loses HP outside a strike, even on a lethal hit", "",
            Up Triggered Owner Same Live, Right Triggered WoundedEnemy Foe Live, Left Triggered DamageSource Ally Live)
        }
        "recovery" => {
            part!(Trigger, "When Heal restores HP to another ally (Feast does not trigger Recovery)", "",
            Up Triggered Owner Same Live, Right Triggered Healed Ally Live, Left Triggered Healer Ally Live)
        }
        "shot" => part!(Live, "Missile", "hit @ for {X}",
            Up Impact Hit Same Contact),
        "shield" => part!(Live, "Shield", "give @ {X} Shield",
            Up Apply ShieldBearer Same Live, Right Absorb Attacker Opposite Live, Down Absorb ShieldBearer Same Live),
        "swap" => {
            part!(Live, "Swap", "move @ one slot per swap, up to {X} in total, stopping at the edge",
            Up Exchange Original Same Live, Right Exchange Neighbor Same Live)
        }
        "thorn" => part!(Live, "Thorns", "give @ Thorns {X} (return damage on HP loss)",
            Right Retaliate Attacker Opposite Contact, Down Wounded Bearer Same Live),
        "summon" => part!(Either, "Treant", "summon a 1/{X} Treant on the side of @",
            Up Arrival Treant Same Live, Right TreantHurt TreantAttacker Opposite Live,
            Down TreantDeath FallenTreant Same Dead, Left Arrival TreantSummoner Ally Live),
        "plague" => {
            part!(Live, "Plague", "infect @ for {X} per turn (marked death raises a friendly 1/4 Skeleton)",
            Up Infection Infected Same Live, Right Strike SkeletonOpponent Foe Contact, Down SkeletonDeath FallenSkeleton Ally Dead)
        }
        "revive" => part!(Dead, "Revive", "revive @ once with {X} HP",
            Left Return Rescuer Ally Live),
        "bone" => {
            part!(Friendly, "Bone Cannon", "sacrifice @ and fire one {X}-damage shard per remaining HP at distinct enemies",
            Right Shard EnemyHit Foe Contact, Down Sacrifice FallenAlly Ally Dead)
        }
        "heal" => part!(Live, "Heal", "restore {X} HP to @"),
        "feast" => {
            part!(Live, "Feast", "mark @ so the next surviving ally striking it steals up to {X} HP left after strikes",
            Up Theft Prey Same Live, Right Theft Thief Ally Live)
        }
        "betray" => {
            part!(Live, "Betray", "force @ to hit each adjacent ally once for {X}× the forced attacker’s power",
            Up ForcedHit ForcedAttacker Same Live, Right ForcedHit NeighborHit Same Contact)
        }
        "bomb" => {
            part!(Live, "Bomb", "arm @ to explode for {X} damage against its neighbors on death",
            Right Blast NeighborHit Same Contact, Down Death FallenBearer Same Dead)
        }
        "silence" => part!(Live, "Silence", "prevent the next {X} ability activation(s) by @",
            Up Apply Silenced Same Live, Down Prevent Silenced Same Live),
        "expose" => {
            part!(Live, "Expose", "double damage on the next {X} hit(s) against @ for this source",
            Up Apply Exposed Same Live, Down Amplify Exposed Same Live)
        }
        "curse" => part!(Live, "Curse", "deal {X} damage to @ on its next activation",
            Up Apply Cursed Same Live, Down CurseDamage Cursed Same Live),
        _ => return None,
    })
}

pub fn outputs(key: &str) -> Option<&'static [Output]> {
    Some(part(key)?.outputs)
}
