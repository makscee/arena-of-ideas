//! Only accepted, in-game actions are recorded. One line per transition,
//! including automatic advances, so playback needs no wall clock.
use super::app::{Action, Choice, Game};
use bevy::prelude::Resource;
use serde::{Deserialize, Serialize};
use std::{
    fs::File,
    io::{BufRead, BufReader, Write},
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};
#[derive(Serialize, Deserialize)]
struct Header {
    seed: u64,
    build: String,
}
#[derive(Serialize, Deserialize)]
struct Entry {
    action: Action,
    checksum: u64,
}

fn checksum(game: &Game) -> u64 {
    // Stable FNV-1a over the run (including all tick snapshots) and UI cursor.
    serde_json::to_vec(game)
        .unwrap()
        .iter()
        .fold(0xcbf29ce484222325, |h, b| {
            (h ^ u64::from(*b)).wrapping_mul(0x100000001b3)
        })
}
#[derive(Resource)]
pub struct Journal {
    pub cue: Option<(Choice, Action)>,
    file: Option<File>,
    pub path: std::path::PathBuf,
}
impl Journal {
    pub fn new(seed: u64) -> Self {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("arena-chains-{stamp}.jsonl"));
        let build = format!("{}-{}", env!("CARGO_PKG_VERSION"), env!("CHAIN_BUILD"));
        let file = File::create_new(&path)
            .and_then(|mut file| {
                writeln!(file, "{}", serde_json::to_string(&Header { seed, build })?)?;
                Ok(file)
            })
            .map_err(|e| eprintln!("Cannot record playtest: {e}"))
            .ok();
        if file.is_some() {
            println!("Playtest log: {}", path.display());
        }
        Self {
            file,
            path,
            cue: None,
        }
    }
    pub fn apply(&mut self, game: &mut Game, action: Action) -> bool {
        let choice = game.choice;
        if !game.accept(action) {
            return false;
        }
        self.cue = Some((choice, action));
        if let Some(f) = &mut self.file {
            let entry = Entry {
                action,
                checksum: checksum(game),
            };
            if let Err(e) = writeln!(f, "{}", serde_json::to_string(&entry).unwrap()) {
                eprintln!("Stopped recording: {e}");
                self.file = None;
            }
        }
        true
    }
}

pub fn replay(path: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let mut lines = BufReader::new(File::open(path)?).lines();
    let h: Header = serde_json::from_str(&lines.next().ok_or("missing replay header")??)?;
    let mut game = Game::new(h.seed);
    let mut count = 0;
    for line in lines {
        let entry: Entry = serde_json::from_str(&line?)?;
        count += 1;
        if !game.accept(entry.action) || checksum(&game) != entry.checksum {
            return Err(format!("replay diverged at command {count}: {:?}", entry.action).into());
        }
    }
    println!(
        "chain_replay_ok seed={} build={} commands={count} round={} gold={} checksum={}",
        h.seed,
        h.build,
        game.run.round,
        game.run.shop.gold,
        checksum(&game)
    );
    Ok(())
}
