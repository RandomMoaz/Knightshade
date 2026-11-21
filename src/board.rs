#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Color {
    White,
    Black,
}

impl Color {
    pub fn opp(self) -> Color {
        match self {
            Color::White => Color::Black,
            Color::Black => Color::White,
        }
    }
    pub fn idx(self) -> usize {
        self as usize
    }
    pub fn name(self) -> &'static str {
        match self {
            Color::White => "White",
            Color::Black => "Black",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Kind {
    Pawn,
    Knight,
    Bishop,
    Rook,
    Queen,
    King,
}

impl Kind {
    pub fn from_char(c: char) -> Option<Kind> {
        match c.to_ascii_lowercase() {
            'p' => Some(Kind::Pawn),
            'n' => Some(Kind::Knight),
            'b' => Some(Kind::Bishop),
            'r' => Some(Kind::Rook),
            'q' => Some(Kind::Queen),
            'k' => Some(Kind::King),
            _ => None,
        }
    }
    pub fn to_char(self) -> char {
        match self {
            Kind::Pawn => 'p',
            Kind::Knight => 'n',
            Kind::Bishop => 'b',
            Kind::Rook => 'r',
            Kind::Queen => 'q',
            Kind::King => 'k',
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub struct Piece {
    pub color: Color,
    pub kind: Kind,
}

impl Piece {
    pub const fn new(color: Color, kind: Kind) -> Piece {
        Piece { color, kind }
    }
    pub fn to_char(self) -> char {
        let c = self.kind.to_char();
        if self.color == Color::White {
            c.to_ascii_uppercase()
        } else {
            c
        }
    }
    /// Filled glyphs for both sides; the UI colors them.
    pub fn glyph(self) -> char {
        match self.kind {
            Kind::King => '♚',
            Kind::Queen => '♛',
            Kind::Rook => '♜',
            Kind::Bishop => '♝',
            Kind::Knight => '♞',
            Kind::Pawn => '♟',
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub struct Move {
    pub from: u8,
    pub to: u8,
    pub promo: Option<Kind>,
}

impl Move {
    pub fn new(from: u8, to: u8) -> Move {
        Move { from, to, promo: None }
    }
    pub fn uci(&self) -> String {
        let mut s = format!("{}{}", sq_name(self.from), sq_name(self.to));
        if let Some(k) = self.promo {
            s.push(k.to_char());
        }
        s
    }
}

pub fn sq(file: u8, rank: u8) -> u8 {
    rank * 8 + file
}
pub fn file_of(s: u8) -> u8 {
    s % 8
}
pub fn rank_of(s: u8) -> u8 {
    s / 8
}
pub fn sq_name(s: u8) -> String {
    format!("{}{}", (b'a' + file_of(s)) as char, rank_of(s) + 1)
}
pub fn parse_sq(s: &str) -> Option<u8> {
    let b = s.as_bytes();
    if b.len() != 2 || !(b'a'..=b'h').contains(&b[0]) || !(b'1'..=b'8').contains(&b[1]) {
        return None;
    }
    Some(sq(b[0] - b'a', b[1] - b'1'))
}

pub const WK: u8 = 1;
pub const WQ: u8 = 2;
pub const BK: u8 = 4;
pub const BQ: u8 = 8;
pub const START_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
const NO_SQ: u8 = 64;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Status {
    Ongoing,
    Checkmate(Color), // winner
    Stalemate,
    FiftyMove,
    Insufficient,
}

impl Status {
    pub fn is_over(self) -> bool {
        self != Status::Ongoing
    }
    pub fn describe(self) -> String {
        match self {
            Status::Ongoing => "In progress".into(),
            Status::Checkmate(w) => format!("Checkmate — {} wins", w.name()),
            Status::Stalemate => "Stalemate — draw".into(),
            Status::FiftyMove => "Fifty-move rule — draw".into(),
            Status::Insufficient => "Insufficient material — draw".into(),
        }
    }
}

const KNIGHT_D: [(i8, i8); 8] = [(1, 2), (2, 1), (2, -1), (1, -2), (-1, -2), (-2, -1), (-2, 1), (-1, 2)];
const KING_D: [(i8, i8); 8] = [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)];
const ROOK_D: [(i8, i8); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
const BISHOP_D: [(i8, i8); 4] = [(1, 1), (1, -1), (-1, 1), (-1, -1)];

#[inline]
fn offset(s: u8, df: i8, dr: i8) -> Option<u8> {
    let f = (s % 8) as i8 + df;
    let r = (s / 8) as i8 + dr;
    if (0..8).contains(&f) && (0..8).contains(&r) {
        Some((r * 8 + f) as u8)
    } else {
        None
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Hash)]
pub struct Position {
    pub board: [Option<Piece>; 64],
    pub side: Color,
    pub castling: u8,
    pub ep: Option<u8>,
    pub halfmove: u32,
    pub fullmove: u32,
    kings: [u8; 2],
}

impl Position {
    pub fn start() -> Self {
        Self::from_fen(START_FEN).expect("start FEN is valid")
    }

    pub fn from_fen(fen: &str) -> Result<Self, String> {
        let parts: Vec<&str> = fen.split_whitespace().collect();
        if parts.len() < 4 {
            return Err("FEN needs at least 4 fields".into());
        }
        let mut board = [None; 64];
        let rows: Vec<&str> = parts[0].split('/').collect();
        if rows.len() != 8 {
            return Err("FEN board must have 8 ranks".into());
        }
        let mut kings = [NO_SQ; 2];
        for (i, row) in rows.iter().enumerate() {
            let rank = 7 - i as u8;
            let mut file = 0u8;
            for c in row.chars() {
                if let Some(d) = c.to_digit(10) {
                    file += d as u8;
                } else {
                    let kind = Kind::from_char(c).ok_or(format!("bad piece '{c}'"))?;
                    if file > 7 {
                        return Err("rank overflows".into());
                    }
                    let color = if c.is_ascii_uppercase() { Color::White } else { Color::Black };
                    let s = sq(file, rank);
                    board[s as usize] = Some(Piece::new(color, kind));
                    if kind == Kind::King {
                        kings[color.idx()] = s;
                    }
                    file += 1;
                }
            }
            if file != 8 {
                return Err(format!("rank {} has {} files", rank + 1, file));
            }
        }
        let side = match parts[1] {
            "w" => Color::White,
            "b" => Color::Black,
            _ => return Err("side must be w or b".into()),
        };
        let mut castling = 0;
        for c in parts[2].chars() {
            castling |= match c {
                'K' => WK,
                'Q' => WQ,
                'k' => BK,
                'q' => BQ,
                '-' => 0,
                _ => return Err(format!("bad castling flag '{c}'")),
            };
        }
        let ep = if parts[3] == "-" {
            None
        } else {
            Some(parse_sq(parts[3]).ok_or("bad en-passant square")?)
        };
        let halfmove = parts.get(4).and_then(|s| s.parse().ok()).unwrap_or(0);
        let fullmove = parts.get(5).and_then(|s| s.parse().ok()).unwrap_or(1);
        Ok(Position { board, side, castling, ep, halfmove, fullmove, kings })
    }

    #[allow(dead_code)]
    pub fn to_fen(&self) -> String {
        let mut s = String::new();
        for rank in (0..8).rev() {
            let mut empty = 0;
            for file in 0..8 {
                match self.board[sq(file, rank) as usize] {
                    Some(p) => {
                        if empty > 0 {
                            s.push_str(&empty.to_string());
                            empty = 0;
                        }
                        s.push(p.to_char());
                    }
                    None => empty += 1,
                }
            }
            if empty > 0 {
                s.push_str(&empty.to_string());
            }
            if rank > 0 {
                s.push('/');
            }
        }
        s.push_str(if self.side == Color::White { " w " } else { " b " });
        let mut c = String::new();
        for (flag, ch) in [(WK, 'K'), (WQ, 'Q'), (BK, 'k'), (BQ, 'q')] {
            if self.castling & flag != 0 {
                c.push(ch);
            }
        }
        s.push_str(if c.is_empty() { "-" } else { &c });
        s.push(' ');
        s.push_str(&self.ep.map(sq_name).unwrap_or("-".into()));
        s.push_str(&format!(" {} {}", self.halfmove, self.fullmove));
        s
    }

    pub fn piece(&self, s: u8) -> Option<Piece> {
        self.board[s as usize]
    }

    pub fn king_sq(&self, c: Color) -> Option<u8> {
        let k = self.kings[c.idx()];
        (k != NO_SQ).then_some(k)
    }

    pub fn is_attacked(&self, s: u8, by: Color) -> bool {
        // Pawns: a `by` pawn attacks diagonally forward, so look one rank "behind" s.
        let back: i8 = if by == Color::White { -1 } else { 1 };
        for df in [-1, 1] {
            if let Some(t) = offset(s, df, back) {
                if self.board[t as usize] == Some(Piece::new(by, Kind::Pawn)) {
                    return true;
                }
            }
        }
        for &(df, dr) in &KNIGHT_D {
            if let Some(t) = offset(s, df, dr) {
                if self.board[t as usize] == Some(Piece::new(by, Kind::Knight)) {
                    return true;
                }
            }
        }
        for &(df, dr) in &KING_D {
            if let Some(t) = offset(s, df, dr) {
                if self.board[t as usize] == Some(Piece::new(by, Kind::King)) {
                    return true;
                }
            }
        }
        for (dirs, a) in [(&ROOK_D, Kind::Rook), (&BISHOP_D, Kind::Bishop)] {
            for &(df, dr) in dirs.iter() {
                let mut cur = s;
                while let Some(t) = offset(cur, df, dr) {
                    if let Some(p) = self.board[t as usize] {
                        if p.color == by && (p.kind == a || p.kind == Kind::Queen) {
                            return true;
                        }
                        break;
                    }
                    cur = t;
                }
            }
        }
        false
    }

    pub fn king_attacked(&self, c: Color) -> bool {
        match self.king_sq(c) {
            Some(k) => self.is_attacked(k, c.opp()),
            None => false,
        }
    }

    pub fn in_check(&self) -> bool {
        self.king_attacked(self.side)
    }

    /// Pseudo-legal moves (may leave own king in check). Castling is fully checked.
    pub fn pseudo_moves(&self, out: &mut Vec<Move>) {
        for s in 0..64u8 {
            let Some(p) = self.board[s as usize] else { continue };
            if p.color != self.side {
                continue;
            }
            match p.kind {
                Kind::Pawn => self.pawn_moves(s, out),
                Kind::Knight => self.step_moves(s, &KNIGHT_D, out),
                Kind::King => {
                    self.step_moves(s, &KING_D, out);
                    self.castle_moves(s, out);
                }
                Kind::Bishop => self.slide_moves(s, &BISHOP_D, out),
                Kind::Rook => self.slide_moves(s, &ROOK_D, out),
                Kind::Queen => {
                    self.slide_moves(s, &BISHOP_D, out);
                    self.slide_moves(s, &ROOK_D, out);
                }
            }
        }
    }

    fn push_pawn(from: u8, to: u8, out: &mut Vec<Move>) {
        if rank_of(to) == 7 || rank_of(to) == 0 {
            for k in [Kind::Queen, Kind::Rook, Kind::Bishop, Kind::Knight] {
                out.push(Move { from, to, promo: Some(k) });
            }
        } else {
            out.push(Move::new(from, to));
        }
    }

    fn pawn_moves(&self, s: u8, out: &mut Vec<Move>) {
        let us = self.side;
        let dir: i8 = if us == Color::White { 1 } else { -1 };
        let start_rank = if us == Color::White { 1 } else { 6 };
        if let Some(t) = offset(s, 0, dir) {
            if self.board[t as usize].is_none() {
                Self::push_pawn(s, t, out);
                if rank_of(s) == start_rank {
                    if let Some(t2) = offset(s, 0, 2 * dir) {
                        if self.board[t2 as usize].is_none() {
                            out.push(Move::new(s, t2));
                        }
                    }
                }
            }
        }
        for df in [-1, 1] {
            if let Some(t) = offset(s, df, dir) {
                match self.board[t as usize] {
                    Some(q) if q.color != us => Self::push_pawn(s, t, out),
                    None if self.ep == Some(t) => out.push(Move::new(s, t)),
                    _ => {}
                }
            }
        }
    }

    fn step_moves(&self, s: u8, dirs: &[(i8, i8)], out: &mut Vec<Move>) {
        for &(df, dr) in dirs {
            if let Some(t) = offset(s, df, dr) {
                match self.board[t as usize] {
                    Some(q) if q.color == self.side => {}
                    _ => out.push(Move::new(s, t)),
                }
            }
        }
    }

    fn slide_moves(&self, s: u8, dirs: &[(i8, i8)], out: &mut Vec<Move>) {
        for &(df, dr) in dirs {
            let mut cur = s;
            while let Some(t) = offset(cur, df, dr) {
                match self.board[t as usize] {
                    None => out.push(Move::new(s, t)),
                    Some(q) => {
                        if q.color != self.side {
                            out.push(Move::new(s, t));
                        }
                        break;
                    }
                }
                cur = t;
            }
        }
    }

    fn castle_moves(&self, s: u8, out: &mut Vec<Move>) {
        let us = self.side;
        let them = us.opp();
        let (rank, kflag, qflag) = if us == Color::White { (0, WK, WQ) } else { (7, BK, BQ) };
        if s != sq(4, rank) {
            return;
        }
        let empty = |f: u8| self.board[sq(f, rank) as usize].is_none();
        let rook = Some(Piece::new(us, Kind::Rook));
        let safe = |f: u8| !self.is_attacked(sq(f, rank), them);
        if self.castling & kflag != 0
            && empty(5)
            && empty(6)
            && self.board[sq(7, rank) as usize] == rook
            && safe(4)
            && safe(5)
            && safe(6)
        {
            out.push(Move::new(s, sq(6, rank)));
        }
        if self.castling & qflag != 0
            && empty(1)
            && empty(2)
            && empty(3)
            && self.board[sq(0, rank) as usize] == rook
            && safe(4)
            && safe(3)
            && safe(2)
        {
            out.push(Move::new(s, sq(2, rank)));
        }
    }

    pub fn is_capture(&self, m: Move) -> bool {
        self.board[m.to as usize].is_some()
            || (self.board[m.from as usize].map(|p| p.kind) == Some(Kind::Pawn) && file_of(m.from) != file_of(m.to))
    }

    pub fn make_move(&mut self, m: Move) {
        let p = self.board[m.from as usize].expect("make_move: no piece on from-square");
        let captured = self.board[m.to as usize];
        let mut is_capture = captured.is_some();
        self.board[m.from as usize] = None;

        if p.kind == Kind::Pawn && Some(m.to) == self.ep && captured.is_none() && file_of(m.from) != file_of(m.to) {
            self.board[sq(file_of(m.to), rank_of(m.from)) as usize] = None;
            is_capture = true;
        }
        if p.kind == Kind::King {
            self.kings[p.color.idx()] = m.to;
            if (file_of(m.to) as i8 - file_of(m.from) as i8).abs() == 2 {
                let r = rank_of(m.from);
                let (rf, rt) = if file_of(m.to) == 6 { (7, 5) } else { (0, 3) };
                self.board[sq(rt, r) as usize] = self.board[sq(rf, r) as usize].take();
            }
        }
        self.board[m.to as usize] = Some(match m.promo {
            Some(k) => Piece::new(p.color, k),
            None => p,
        });
        self.ep = if p.kind == Kind::Pawn && (rank_of(m.to) as i8 - rank_of(m.from) as i8).abs() == 2 {
            Some(sq(file_of(m.from), (rank_of(m.from) + rank_of(m.to)) / 2))
        } else {
            None
        };
        for s in [m.from, m.to] {
            self.castling &= match s {
                0 => !WQ,
                7 => !WK,
                4 => !(WK | WQ),
                56 => !BQ,
                63 => !BK,
                60 => !(BK | BQ),
                _ => 0xFF,
            };
        }
        self.halfmove = if p.kind == Kind::Pawn || is_capture { 0 } else { self.halfmove + 1 };
        if self.side == Color::Black {
            self.fullmove += 1;
        }
        self.side = self.side.opp();
    }

    pub fn legal_moves(&self) -> Vec<Move> {
        let mut v = Vec::with_capacity(48);
        self.pseudo_moves(&mut v);
        let us = self.side;
        v.retain(|&m| {
            let mut p = self.clone();
            p.make_move(m);
            !p.king_attacked(us)
        });
        v
    }

    pub fn legal_from(&self, s: u8) -> Vec<Move> {
        self.legal_moves().into_iter().filter(|m| m.from == s).collect()
    }

    fn insufficient(&self) -> bool {
        let others: Vec<Kind> = self.board.iter().flatten().map(|p| p.kind).filter(|&k| k != Kind::King).collect();
        match others.as_slice() {
            [] => true,
            [k] => *k == Kind::Knight || *k == Kind::Bishop,
            _ => false,
        }
    }

    pub fn status(&self) -> Status {
        if self.legal_moves().is_empty() {
            if self.in_check() {
                Status::Checkmate(self.side.opp())
            } else {
                Status::Stalemate
            }
        } else if self.halfmove >= 100 {
            Status::FiftyMove
        } else if self.insufficient() {
            Status::Insufficient
        } else {
            Status::Ongoing
        }
    }

    pub fn parse_uci(&self, s: &str) -> Option<Move> {
        self.legal_moves().into_iter().find(|m| m.uci() == s)
    }

    /// Standard algebraic notation for a legal move in this position.
    pub fn san(&self, m: Move) -> String {
        let Some(p) = self.board[m.from as usize] else { return m.uci() };
        let mut s = String::new();
        if p.kind == Kind::King && (file_of(m.to) as i8 - file_of(m.from) as i8).abs() == 2 {
            s.push_str(if file_of(m.to) == 6 { "O-O" } else { "O-O-O" });
        } else {
            let capture = self.is_capture(m);
            if p.kind == Kind::Pawn {
                if capture {
                    s.push((b'a' + file_of(m.from)) as char);
                }
            } else {
                s.push(p.kind.to_char().to_ascii_uppercase());
                let others: Vec<Move> = self
                    .legal_moves()
                    .into_iter()
                    .filter(|o| o.to == m.to && o.from != m.from && self.board[o.from as usize] == Some(p))
                    .collect();
                if !others.is_empty() {
                    let same_file = others.iter().any(|o| file_of(o.from) == file_of(m.from));
                    let same_rank = others.iter().any(|o| rank_of(o.from) == rank_of(m.from));
                    if !same_file {
                        s.push((b'a' + file_of(m.from)) as char);
                    } else if !same_rank {
                        s.push((b'1' + rank_of(m.from)) as char);
                    } else {
                        s.push_str(&sq_name(m.from));
                    }
                }
            }
            if capture {
                s.push('x');
            }
            s.push_str(&sq_name(m.to));
            if let Some(k) = m.promo {
                s.push('=');
                s.push(k.to_char().to_ascii_uppercase());
            }
        }
        let mut after = self.clone();
        after.make_move(m);
        if after.in_check() {
            s.push(if after.legal_moves().is_empty() { '#' } else { '+' });
        }
        s
    }

    #[allow(dead_code)]
    pub fn perft(&self, depth: u32) -> u64 {
        if depth == 0 {
            return 1;
        }
        let moves = self.legal_moves();
        if depth == 1 {
            return moves.len() as u64;
        }
        moves
            .iter()
            .map(|&m| {
                let mut p = self.clone();
                p.make_move(m);
                p.perft(depth - 1)
            })
            .sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn perft(fen: &str, depth: u32) -> u64 {
        Position::from_fen(fen).unwrap().perft(depth)
    }

    #[test]
    fn perft_start() {
        assert_eq!(perft(START_FEN, 1), 20);
        assert_eq!(perft(START_FEN, 2), 400);
        assert_eq!(perft(START_FEN, 3), 8902);
        assert_eq!(perft(START_FEN, 4), 197_281);
    }

    #[test]
    fn perft_kiwipete() {
        let f = "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1";
        assert_eq!(perft(f, 1), 48);
        assert_eq!(perft(f, 2), 2039);
        assert_eq!(perft(f, 3), 97_862);
    }

    #[test]
    fn perft_endgame_ep() {
        let f = "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1";
        assert_eq!(perft(f, 1), 14);
        assert_eq!(perft(f, 2), 191);
        assert_eq!(perft(f, 3), 2812);
        assert_eq!(perft(f, 4), 43_238);
    }

    #[test]
    fn perft_promotions() {
        let f = "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1";
        assert_eq!(perft(f, 1), 6);
        assert_eq!(perft(f, 2), 264);
        assert_eq!(perft(f, 3), 9467);
    }

    #[test]
    fn fen_roundtrip() {
        let f = "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1";
        assert_eq!(Position::from_fen(f).unwrap().to_fen(), f);
    }

    #[test]
    fn san_basics() {
        let p = Position::start();
        assert_eq!(p.san(p.parse_uci("g1f3").unwrap()), "Nf3");
        assert_eq!(p.san(p.parse_uci("e2e4").unwrap()), "e4");
    }
}
