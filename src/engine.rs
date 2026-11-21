use crate::board::*;
use rand::seq::SliceRandom;
use rand::Rng;
use std::time::{Duration, Instant};

pub const MATE: i32 = 100_000;
const INF: i32 = 1_000_000;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Style {
    Balanced,
    Aggressive,
    Defensive,
    Materialist,
}

#[derive(Clone, Debug)]
pub struct Personality {
    pub name: &'static str,
    pub blurb: &'static str,
    pub depth: i32,
    pub think_ms: u64,
    /// Random centipawns added to each root move's score.
    pub noise: i32,
    /// Percent chance of playing a random legal move.
    pub blunder_pct: u32,
    pub style: Style,
}

pub const PERSONALITIES: &[Personality] = &[
    Personality { name: "Kitten", blurb: "Just learning. Hangs pieces, chases shiny things.", depth: 1, think_ms: 300, noise: 250, blunder_pct: 30, style: Style::Balanced },
    Personality { name: "Casual", blurb: "Plays for fun. Sees one move ahead, sometimes.", depth: 2, think_ms: 500, noise: 120, blunder_pct: 12, style: Style::Balanced },
    Personality { name: "Coffeehouse", blurb: "Loves a cheap trick and a loud sacrifice.", depth: 2, think_ms: 600, noise: 60, blunder_pct: 6, style: Style::Aggressive },
    Personality { name: "Club Player", blurb: "Solid fundamentals, occasional slip.", depth: 3, think_ms: 1000, noise: 30, blunder_pct: 3, style: Style::Balanced },
    Personality { name: "The Wall", blurb: "Castles early, keeps pawns tight, waits for you.", depth: 3, think_ms: 1000, noise: 20, blunder_pct: 2, style: Style::Defensive },
    Personality { name: "Bean Counter", blurb: "Grabs every pawn it can count.", depth: 3, think_ms: 1000, noise: 15, blunder_pct: 2, style: Style::Materialist },
    Personality { name: "Attacker", blurb: "Pieces swarm toward your king.", depth: 4, think_ms: 1500, noise: 20, blunder_pct: 1, style: Style::Aggressive },
    Personality { name: "Tactician", blurb: "Sharp calculation, punishes loose pieces.", depth: 4, think_ms: 2000, noise: 8, blunder_pct: 0, style: Style::Balanced },
    Personality { name: "Expert", blurb: "Deep and patient.", depth: 5, think_ms: 3000, noise: 3, blunder_pct: 0, style: Style::Balanced },
    Personality { name: "Cheshire Cat", blurb: "Full strength. Grins while it calculates.", depth: 7, think_ms: 5000, noise: 0, blunder_pct: 0, style: Style::Balanced },
];

const VALUE: [i32; 6] = [100, 320, 330, 500, 900, 0];

// Piece-square tables from White's view, written a8..h8 first (visual order).
#[rustfmt::skip]
const PST: [[i32; 64]; 6] = [
    [ 0,  0,  0,  0,  0,  0,  0,  0,
     50, 50, 50, 50, 50, 50, 50, 50,
     10, 10, 20, 30, 30, 20, 10, 10,
      5,  5, 10, 25, 25, 10,  5,  5,
      0,  0,  0, 20, 20,  0,  0,  0,
      5, -5,-10,  0,  0,-10, -5,  5,
      5, 10, 10,-20,-20, 10, 10,  5,
      0,  0,  0,  0,  0,  0,  0,  0],
    [-50,-40,-30,-30,-30,-30,-40,-50,
     -40,-20,  0,  0,  0,  0,-20,-40,
     -30,  0, 10, 15, 15, 10,  0,-30,
     -30,  5, 15, 20, 20, 15,  5,-30,
     -30,  0, 15, 20, 20, 15,  0,-30,
     -30,  5, 10, 15, 15, 10,  5,-30,
     -40,-20,  0,  5,  5,  0,-20,-40,
     -50,-40,-30,-30,-30,-30,-40,-50],
    [-20,-10,-10,-10,-10,-10,-10,-20,
     -10,  0,  0,  0,  0,  0,  0,-10,
     -10,  0,  5, 10, 10,  5,  0,-10,
     -10,  5,  5, 10, 10,  5,  5,-10,
     -10,  0, 10, 10, 10, 10,  0,-10,
     -10, 10, 10, 10, 10, 10, 10,-10,
     -10,  5,  0,  0,  0,  0,  5,-10,
     -20,-10,-10,-10,-10,-10,-10,-20],
    [ 0,  0,  0,  0,  0,  0,  0,  0,
      5, 10, 10, 10, 10, 10, 10,  5,
     -5,  0,  0,  0,  0,  0,  0, -5,
     -5,  0,  0,  0,  0,  0,  0, -5,
     -5,  0,  0,  0,  0,  0,  0, -5,
     -5,  0,  0,  0,  0,  0,  0, -5,
     -5,  0,  0,  0,  0,  0,  0, -5,
      0,  0,  0,  5,  5,  0,  0,  0],
    [-20,-10,-10, -5, -5,-10,-10,-20,
     -10,  0,  0,  0,  0,  0,  0,-10,
     -10,  0,  5,  5,  5,  5,  0,-10,
      -5,  0,  5,  5,  5,  5,  0, -5,
       0,  0,  5,  5,  5,  5,  0, -5,
     -10,  5,  5,  5,  5,  5,  0,-10,
     -10,  0,  5,  0,  0,  0,  0,-10,
     -20,-10,-10, -5, -5,-10,-10,-20],
    [-30,-40,-40,-50,-50,-40,-40,-30,
     -30,-40,-40,-50,-50,-40,-40,-30,
     -30,-40,-40,-50,-50,-40,-40,-30,
     -30,-40,-40,-50,-50,-40,-40,-30,
     -20,-30,-30,-40,-40,-30,-30,-20,
     -10,-20,-20,-20,-20,-20,-20,-10,
      20, 20,  0,  0,  0,  0, 20, 20,
      20, 30, 10,  0,  0, 10, 30, 20],
];

#[rustfmt::skip]
const KING_END: [i32; 64] = [
    -50,-40,-30,-20,-20,-30,-40,-50,
    -30,-20,-10,  0,  0,-10,-20,-30,
    -30,-10, 20, 30, 30, 20,-10,-30,
    -30,-10, 30, 40, 40, 30,-10,-30,
    -30,-10, 30, 40, 40, 30,-10,-30,
    -30,-10, 20, 30, 30, 20,-10,-30,
    -30,-30,  0,  0,  0,  0,-30,-30,
    -50,-30,-30,-30,-30,-30,-30,-50];

fn pst_index(s: u8, c: Color) -> usize {
    let (f, r) = (file_of(s) as usize, rank_of(s) as usize);
    match c {
        Color::White => (7 - r) * 8 + f,
        Color::Black => r * 8 + f,
    }
}

fn dist(a: u8, b: u8) -> i32 {
    let df = (file_of(a) as i32 - file_of(b) as i32).abs();
    let dr = (rank_of(a) as i32 - rank_of(b) as i32).abs();
    df.max(dr)
}

pub fn evaluate(pos: &Position, style: Style) -> i32 {
    let mut phase_material = 0;
    for p in pos.board.iter().flatten() {
        if p.kind != Kind::Pawn && p.kind != Kind::King {
            phase_material += VALUE[p.kind as usize];
        }
    }
    let endgame = phase_material <= 2600;
    let mat_w = if style == Style::Materialist { 115 } else { 100 };
    let kings = [pos.king_sq(Color::White), pos.king_sq(Color::Black)];

    let mut score = [0i32; 2];
    for s in 0..64u8 {
        let Some(p) = pos.board[s as usize] else { continue };
        let ci = p.color.idx();
        let idx = pst_index(s, p.color);
        let mut v = VALUE[p.kind as usize] * mat_w / 100;
        v += if p.kind == Kind::King && endgame { KING_END[idx] } else { PST[p.kind as usize][idx] };

        match style {
            Style::Aggressive if p.kind != Kind::Pawn && p.kind != Kind::King => {
                if let Some(ek) = kings[p.color.opp().idx()] {
                    v += (7 - dist(s, ek)) * 5;
                }
            }
            Style::Defensive if p.kind != Kind::King => {
                if let Some(ok) = kings[ci] {
                    if dist(s, ok) <= 2 {
                        v += if p.kind == Kind::Pawn { 12 } else { 6 };
                    }
                }
            }
            _ => {}
        }
        score[ci] += v;
    }
    let white = score[0] - score[1];
    if pos.side == Color::White {
        white
    } else {
        -white
    }
}

fn order_moves(pos: &Position, moves: &mut [Move]) {
    moves.sort_by_cached_key(|&m| {
        let mut key = 0;
        if let Some(v) = pos.board[m.to as usize] {
            let a = pos.board[m.from as usize].map(|p| VALUE[p.kind as usize]).unwrap_or(0);
            key += 10 * VALUE[v.kind as usize] - a / 10 + 1000;
        }
        if let Some(k) = m.promo {
            key += VALUE[k as usize];
        }
        -key
    });
}

struct Search {
    style: Style,
    deadline: Instant,
    nodes: u64,
    stopped: bool,
}

impl Search {
    fn tick(&mut self) -> bool {
        self.nodes += 1;
        if self.nodes & 1023 == 0 && Instant::now() >= self.deadline {
            self.stopped = true;
        }
        self.stopped
    }

    fn negamax(&mut self, pos: &Position, depth: i32, mut alpha: i32, beta: i32, ply: i32) -> i32 {
        if self.tick() {
            return 0;
        }
        if pos.halfmove >= 100 {
            return 0;
        }
        let in_check = pos.in_check();
        let depth = if in_check { depth + 1 } else { depth }; // check extension
        if depth <= 0 {
            return self.quiesce(pos, alpha, beta);
        }
        let mut moves = Vec::with_capacity(48);
        pos.pseudo_moves(&mut moves);
        order_moves(pos, &mut moves);
        let us = pos.side;
        let mut legal = 0;
        for m in moves {
            let mut c = pos.clone();
            c.make_move(m);
            if c.king_attacked(us) {
                continue;
            }
            legal += 1;
            let score = -self.negamax(&c, depth - 1, -beta, -alpha, ply + 1);
            if self.stopped {
                return 0;
            }
            if score >= beta {
                return beta;
            }
            if score > alpha {
                alpha = score;
            }
        }
        if legal == 0 {
            return if in_check { -MATE + ply } else { 0 };
        }
        alpha
    }

    fn quiesce(&mut self, pos: &Position, mut alpha: i32, beta: i32) -> i32 {
        if self.tick() {
            return 0;
        }
        let stand = evaluate(pos, self.style);
        if stand >= beta {
            return beta;
        }
        if stand > alpha {
            alpha = stand;
        }
        let mut moves = Vec::with_capacity(16);
        pos.pseudo_moves(&mut moves);
        moves.retain(|&m| pos.board[m.to as usize].is_some() || m.promo == Some(Kind::Queen));
        order_moves(pos, &mut moves);
        let us = pos.side;
        for m in moves {
            let mut c = pos.clone();
            c.make_move(m);
            if c.king_attacked(us) {
                continue;
            }
            let score = -self.quiesce(&c, -beta, -alpha);
            if self.stopped {
                return 0;
            }
            if score >= beta {
                return beta;
            }
            if score > alpha {
                alpha = score;
            }
        }
        alpha
    }
}

/// Pick a move for `pos` in the style of personality `p`. Blocking; run it on a thread.
pub fn choose_move(pos: &Position, p: &Personality) -> Option<Move> {
    let mut rng = rand::thread_rng();
    let legal = pos.legal_moves();
    if legal.len() <= 1 {
        return legal.first().copied();
    }
    if rng.gen_range(0..100) < p.blunder_pct {
        return legal.choose(&mut rng).copied();
    }

    let mut search = Search {
        style: p.style,
        deadline: Instant::now() + Duration::from_millis(p.think_ms),
        nodes: 0,
        stopped: false,
    };
    let mut order = legal.clone();
    order_moves(pos, &mut order);
    let mut best = order[0];

    for depth in 1..=p.depth.max(1) {
        let mut scored: Vec<(Move, i32)> = Vec::with_capacity(order.len());
        let mut alpha = -INF;
        for &m in &order {
            let mut c = pos.clone();
            c.make_move(m);
            let beta_for_child = if p.noise > 0 { INF } else { -alpha };
            let score = -search.negamax(&c, depth - 1, -INF, beta_for_child, 1);
            if search.stopped {
                break;
            }
            alpha = alpha.max(score);
            scored.push((m, score));
        }
        if search.stopped && depth > 1 {
            break; 
        }
        if scored.is_empty() {
            break;
        }
        let noisy = scored
            .iter()
            .map(|&(m, s)| (m, if p.noise > 0 && s.abs() < MATE - 1000 { s + rng.gen_range(-p.noise..=p.noise) } else { s }))
            .max_by_key(|x| x.1)
            .unwrap();
        best = noisy.0;
        scored.sort_by_key(|x| -x.1);
        order = scored.iter().map(|x| x.0).chain(order.iter().copied().filter(|m| !scored.iter().any(|s| s.0 == *m))).collect();
        if search.stopped || alpha >= MATE - 1000 {
            break;
        }
    }
    Some(best)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_mate_in_one() {
        // Scholar's mate pattern: Qxf7#
        let pos = Position::from_fen("r1bqkb1r/pppp1ppp/2n2n2/4p2Q/2B1P3/8/PPPP1PPP/RNB1K1NR w KQkq - 4 4").unwrap();
        let p = &PERSONALITIES[PERSONALITIES.len() - 2];
        assert_eq!(choose_move(&pos, p).unwrap().uci(), "h5f7");
    }

    #[test]
    fn takes_free_queen() {
        let pos = Position::from_fen("4k3/8/8/3q4/8/8/8/3QK3 w - - 0 1").unwrap();
        let p = &PERSONALITIES[PERSONALITIES.len() - 3];
        assert_eq!(choose_move(&pos, p).unwrap().uci(), "d1d5");
    }
}

#[cfg(test)]
mod bench {
    use super::*;
    #[test]
    #[ignore]
    fn timing() {
        let pos = Position::from_fen("r1bqkb1r/pppp1ppp/2n2n2/4p3/2B1P3/5N2/PPPP1PPP/RNBQK2R w KQkq - 4 4").unwrap();
        for p in PERSONALITIES {
            let t = Instant::now();
            let m = choose_move(&pos, p).unwrap();
            println!("{:<14} {} in {:?}", p.name, pos.san(m), t.elapsed());
        }
    }
}
