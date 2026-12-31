// Private game records. The disposable arena owns these for the same lifetime
// as its saves. Nothing here depends on the research writer or its retention.
function summary() {
  return {runs:0, best:0, fights:0, wins:0, draws:0, titles:0, defenses:0, held:0, heroes:{}};
}

export class Records {
  #profiles = new Map();

  #both(player, season) {
    if (!this.#profiles.has(player)) this.#profiles.set(player, {career:summary(), seasons:new Map()});
    const p = this.#profiles.get(player);
    if (!p.seasons.has(season)) p.seasons.set(season,summary());
    return [p.career, p.seasons.get(season)];
  }

  archive(season, unfinished) {
    for (const [id,floor] of Object.entries(unfinished)) {
      this.#profiles.get(Number(id)).seasons.get(season).archivedFloor = floor;
    }
  }

  read(player, season) {
    const [career, current] = this.#both(player,season);
    const past = [...this.#profiles.get(player).seasons]
      .filter(([id])=>id !== season).map(([id,record])=>({season:id,record})).reverse();
    return {current,career,past};
  }

  // Called exactly once for each Rust commit, including opening a new run.
  commit(season, {guest, run, battle:b, command}) {
    for (const s of this.#both(guest,season)) {
      if (command === 'Start' || command === 'Restart') s.runs++;
      s.best = Math.max(s.best,run.floor);
      if (!b) continue;
      s.fights++;
      if (b.winner === 'draw') s.draws++;
      if (b.winner === 'A') {
        s.wins++;
        if (b.challenge) s.titles++;
      }
      // A hero counts once per fielded fight, even with copies or fusion.
      for (const hero of new Set(b.a.flatMap(u => u.looks))) {
        const row = s.heroes[hero] ??= {fights:0, wins:0};
        row.fights++;
        if (b.winner === 'A') row.wins++;
      }
    }
    if (b?.challenge && b.defender && b.defender !== guest) {
      for (const s of this.#both(b.defender,season)) {
        s.defenses++;
        if (b.winner !== 'A') s.held++;
      }
    }
  }
}
