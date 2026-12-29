use super::{Action, Best, MAX_CHAMPIONS, Outcome, Run, Save, Tower, rules};

pub(super) fn load(tower: &mut Tower, data: &str, json: &str) -> Option<(Run, Best, Vec<Outcome>)> {
    let Save {
        data: saved,
        mut run,
        top,
        best,
        path,
    } = serde_json::from_str(json).ok()?;
    if saved != data {
        return None;
    }
    // A missing champion would shift every later floor. Install the whole suffix or none.
    let mut extra = Tower { floors: vec![] };
    let skip = top.len().saturating_sub(MAX_CHAMPIONS);
    for mut floor in top.into_iter().skip(skip) {
        if floor.len() != 1 {
            return None;
        }
        extra.add_winner(rules(), floor.pop()?).ok()?;
    }
    tower.floors.extend(extra.floors);
    if run.over {
        return None;
    }
    run.validate(rules()).ok()?;
    // The pre-fusion snapshot is the run that will actually be played.
    if run.fusion.is_some() {
        run.act(rules(), tower, Action::Cancel).ok()?;
    }
    let floor = tower.floors.get(run.floor.checked_sub(1)?)?;
    if run.over || !floor.iter().any(|o| o.team == run.opponent.team) {
        return None;
    }
    Some((run, best, path))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn saved(t: &Tower, count: usize) -> Save {
        let top = (1..=count)
            .map(|i| {
                let mut o = t.champion().clone();
                o.origin.wins = i as u32;
                vec![o]
            })
            .collect();
        Save {
            data: "test".into(),
            run: Run::new(rules(), t, 1),
            top,
            best: Best::default(),
            path: vec![],
        }
    }

    fn resume(t: &mut Tower, s: &Save) -> Option<Run> {
        load(t, "test", &serde_json::to_string(s).unwrap()).map(|r| r.0)
    }

    #[test]
    fn damaged_champions_never_shift_the_tower() {
        let mut t = Tower::default();
        let base = t.floors.len();
        let mut s = saved(&t, 3);
        s.top[1][0].team.clear();
        assert!(resume(&mut t, &s).is_none());
        assert_eq!(t.floors.len(), base);
        s.top[1].clear();
        assert!(resume(&mut t, &s).is_none());
        assert_eq!(t.floors.len(), base);
    }

    #[test]
    fn only_resume_on_an_existing_floor_with_the_saved_team() {
        let mut t = Tower::default();
        let mut s = saved(&t, 1);
        s.run.floor = t.floors.len() + 1;
        s.run.wins = s.run.floor as u32 - 1;
        s.run.spare = rules().lives_banked(s.run.floor);
        s.run.offers.resize(rules().offer_count(s.run.floor), None);
        s.run.opponent = s.top.pop().unwrap().pop().unwrap();
        assert!(s.run.validate(rules()).is_ok());
        assert!(resume(&mut t, &s).is_none());
        s.top.push(vec![s.run.opponent.clone()]);
        assert_eq!(resume(&mut t, &s).unwrap(), s.run);
        s.top.clear();
        s.run.opponent.team[0].hp += 1;
        assert!(resume(&mut t, &s).is_none());
    }

    #[test]
    fn keep_the_newest_champions_even_after_a_finished_run() {
        let mut t = Tower::default();
        let base = t.floors.len();
        let mut s = saved(&t, MAX_CHAMPIONS + 2);
        s.run.over = true;
        assert!(resume(&mut t, &s).is_none());
        assert_eq!(&t.floors[base..], &s.top[2..]);
    }
}
