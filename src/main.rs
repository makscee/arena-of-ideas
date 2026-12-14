//! Arena 4×3 game, walkthrough and replay.

use std::path::PathBuf;

enum Launch {
    Chains {
        seed: u64,
        size: Option<(u32, u32)>,
        walk: Option<PathBuf>,
    },
    Replay(PathBuf),
}

fn parse_cli(args: &[String]) -> Result<Launch, String> {
    use arena_of_ideas::campaign;
    if let [flag, path] = args
        && flag == "--replay-log"
        && !path.starts_with("--")
    {
        return Ok(Launch::Replay(path.into()));
    }
    let mut args = args.iter().map(String::as_str);
    let mut walk = None;
    let mut explicit_seed = None;
    let mut window_size = None;
    while let Some(arg) = args.next() {
        let mut value = || {
            args.next()
                .filter(|s| !s.starts_with("--"))
                .ok_or_else(|| format!("missing value for {arg}"))
        };
        match arg {
            "--chains" => {}
            "--seed" => explicit_seed = Some(value()?.parse().map_err(|_| "invalid seed")?),
            "--window" => {
                let (w, h) = value()?.split_once('x').ok_or("expected WxH")?;
                window_size = Some((
                    w.parse::<u32>().map_err(|_| "invalid width")?.max(640),
                    h.parse::<u32>().map_err(|_| "invalid height")?.max(360),
                ));
            }
            "--chain-walk" if walk.is_none() => walk = Some(PathBuf::from(value()?)),
            _ => return Err(format!("unknown or incompatible option {arg}")),
        }
    }
    let seed = explicit_seed.unwrap_or_else(|| {
        if walk.is_some() {
            28
        } else {
            campaign::fresh_seed()
        }
    });
    Ok(Launch::Chains {
        seed,
        size: window_size,
        walk,
    })
}

fn main() {
    use arena_of_ideas::chains;
    let args: Vec<_> = std::env::args().skip(1).collect();
    match parse_cli(&args) {
        Ok(Launch::Chains { seed, size, walk }) => chains::launch(seed, size, walk),
        Ok(Launch::Replay(path)) => {
            if let Err(e) = chains::replay(&path) {
                eprintln!("{e}");
                std::process::exit(2);
            }
        }
        Err(e) => {
            eprintln!(
                "{e}\nUse [--seed N] [--window WxH] [--chain-walk DIR] or --replay-log FILE."
            );
            std::process::exit(2);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn parse(flags: &str) -> Result<Launch, String> {
        parse_cli(
            &flags
                .split_whitespace()
                .map(str::to_owned)
                .collect::<Vec<_>>(),
        )
    }
    #[test]
    fn local_game_walk_and_replay() {
        assert!(matches!(parse(""), Ok(Launch::Chains { .. })));
        assert!(matches!(
            parse("--seed 28"),
            Ok(Launch::Chains { seed: 28, .. })
        ));
        assert!(matches!(
            parse("--chains --chain-walk shots"),
            Ok(Launch::Chains {
                seed: 28,
                walk: Some(_),
                ..
            })
        ));
        assert!(matches!(parse("--replay-log log"), Ok(Launch::Replay(_))));
        for args in [
            "--chain-walk x --chain-walk y",
            "--chain-walk",
            "--seed 3 --replay-log log",
            "--seed",
            "--window big",
        ] {
            assert!(parse(args).is_err(), "{args}");
        }
    }

    #[test]
    fn retired_tabletop_options_are_rejected() {
        for args in [
            "--legacy",
            "--rounds 8",
            "--grid-walk x",
            "--opening-walk x",
            "--action-walk x",
            "--playback-walk x",
            "--blackletter-walk x",
            "--blackletter-showcase x",
        ] {
            assert!(parse(args).is_err(), "{args}");
            assert!(parse(&format!("--chains {args}")).is_err(), "{args}");
        }
    }
}
