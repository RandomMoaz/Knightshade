use rand::seq::SliceRandom;
use rand::Rng;
use std::fs::File;
use std::io::{BufRead, BufReader, Seek, SeekFrom};

pub const PUZZLE_PATH: &str = "data/lichess_puzzles.csv";

#[derive(Clone, Debug)]
pub struct Puzzle {
    pub id: String,
    pub fen: String,
    pub moves: Vec<String>,
    pub rating: u32,
    pub themes: Vec<String>,
}

pub const THEMES: &[(&str, &str)] = &[
    ("any", "Any theme"),
    ("mateIn1", "Mate in 1"),
    ("mateIn2", "Mate in 2"),
    ("mateIn3", "Mate in 3"),
    ("fork", "Fork"),
    ("pin", "Pin"),
    ("skewer", "Skewer"),
    ("discoveredAttack", "Discovered attack"),
    ("doubleCheck", "Double check"),
    ("backRankMate", "Back-rank mate"),
    ("smotheredMate", "Smothered mate"),
    ("hangingPiece", "Hanging piece"),
    ("trappedPiece", "Trapped piece"),
    ("sacrifice", "Sacrifice"),
    ("deflection", "Deflection"),
    ("attraction", "Attraction"),
    ("clearance", "Clearance"),
    ("interference", "Interference"),
    ("xRayAttack", "X-ray attack"),
    ("zugzwang", "Zugzwang"),
    ("promotion", "Promotion"),
    ("endgame", "Endgame"),
    ("opening", "Opening"),
    ("middlegame", "Middlegame"),
    ("crushing", "Crushing advantage"),
    ("short", "Short (2 moves)"),
    ("long", "Long (3+ moves)"),
];

const BUILTIN: &[(&str, &str, &str, u32, &str)] = &[
    ("bi-backrank", "r5k1/5ppp/8/8/8/8/5PPP/3R2K1 b - - 0 1", "a8a2 d1d8", 800, "mateIn1 backRankMate endgame short"),
    ("bi-scholar", "r1bqkbnr/pppp1ppp/2n5/4p2Q/2B1P3/8/PPPP1PPP/RNB1K1NR b KQkq - 3 3", "g8f6 h5f7", 600, "mateIn1 opening short"),
    ("bi-fork", "r3k3/7p/8/1N6/8/8/8/4K3 b - - 0 1", "h7h6 b5c7 e8d7 c7a8", 1000, "fork endgame short"),
    ("bi-queenmate", "7k/8/6K1/8/8/8/8/1Q6 b - - 0 1", "h8g8 b1b8", 700, "mateIn1 endgame short"),
];

pub fn builtin() -> Vec<Puzzle> {
    BUILTIN
        .iter()
        .map(|&(id, fen, moves, rating, themes)| Puzzle {
            id: id.into(),
            fen: fen.into(),
            moves: moves.split_whitespace().map(String::from).collect(),
            rating,
            themes: themes.split_whitespace().map(String::from).collect(),
        })
        .collect()
}

pub fn parse_line(line: &str) -> Option<Puzzle> {
    let f: Vec<&str> = line.split(',').collect();
    if f.len() < 8 || f[0] == "PuzzleId" {
        return None;
    }
    let moves: Vec<String> = f[2].split_whitespace().map(String::from).collect();
    if moves.len() < 2 {
        return None;
    }
    Some(Puzzle {
        id: f[0].into(),
        fen: f[1].into(),
        moves,
        rating: f[3].parse().unwrap_or(1500),
        themes: f[7].split_whitespace().map(String::from).collect(),
    })
}


pub fn load_batch(theme: &str, count: usize) -> (Vec<Puzzle>, String) {
    match scan_database(theme, count) {
        Ok(v) if !v.is_empty() => (v, "Lichess database".into()),
        Ok(_) => fallback(theme, "no matches in database"),
        Err(_) => fallback(theme, "database not found"),
    }
}

fn fallback(theme: &str, why: &str) -> (Vec<Puzzle>, String) {
    let all = builtin();
    let matching: Vec<Puzzle> = all.iter().filter(|p| theme == "any" || p.themes.iter().any(|t| t == theme)).cloned().collect();
    let v = if matching.is_empty() { all } else { matching };
    (v, format!("built-in samples ({why})"))
}


fn scan_database(theme: &str, count: usize) -> std::io::Result<Vec<Puzzle>> {
    let file = File::open(PUZZLE_PATH)?;
    let len = file.metadata()?.len();
    let mut rng = rand::thread_rng();
    let start = if len > 0 { rng.gen_range(0..len) } else { 0 };
    let mut reader = BufReader::new(file);
    reader.seek(SeekFrom::Start(start))?;
    let mut line = String::new();
    reader.read_line(&mut line)?; // discard partial line
    let mut out = Vec::new();
    let mut wrapped = false;
    loop {
        line.clear();
        if reader.read_line(&mut line)? == 0 {
            if wrapped {
                break;
            }
            wrapped = true;
            reader.seek(SeekFrom::Start(0))?;
            continue;
        }
        if wrapped && reader.stream_position()? > start {
            break;
        }
        if let Some(p) = parse_line(line.trim_end()) {
            if theme == "any" || p.themes.iter().any(|t| t == theme) {
                out.push(p);
                if out.len() >= count {
                    break;
                }
            }
        }
    }
    out.shuffle(&mut rng);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::{Position, Status};

    #[test]
    fn builtin_puzzles_are_sound() {
        for p in builtin() {
            let mut pos = Position::from_fen(&p.fen).unwrap();
            for uci in &p.moves {
                let m = pos.parse_uci(uci).unwrap_or_else(|| panic!("{}: illegal move {uci}", p.id));
                pos.make_move(m);
            }
            if p.themes.iter().any(|t| t.starts_with("mateIn")) {
                assert!(matches!(pos.status(), Status::Checkmate(_)), "{} should end in mate", p.id);
            }
        }
    }

    #[test]
    fn parses_lichess_row() {
        let row = "00sHx,q3k1nr/1pp1nQpp/3p4/1P2p3/4P3/B1PP1b2/B5PP/5K2 b k - 0 17,e8d7 a2e6 d7d8 f7f8,1760,80,83,72,mate mateIn2 middlegame short,https://lichess.org/yyznGmXs/black#34,Italian_Game";
        let p = parse_line(row).unwrap();
        assert_eq!(p.moves.len(), 4);
        assert!(p.themes.contains(&"mateIn2".to_string()));
    }
}
