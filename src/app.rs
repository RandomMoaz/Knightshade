use crate::board::{parse_sq, sq, Color, Kind, Move, Position, Status};
use crate::engine::{self, PERSONALITIES};
use crate::net::{self, NetEvent, NetMsg};
use crate::puzzle::{self, Puzzle, THEMES};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use rand::Rng;
use ratatui::layout::Rect;
use std::net::{Shutdown, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Menu,
    AiPick,
    ThemePick,
    NetSetup,
    Game,
}

pub const MENU: &[&str] = &["Play local (2 players)", "Play vs computer", "Tactics puzzles", "Play online", "Quit"];

pub struct AiState {
    pub personality: usize,
    pub human: Color,
    pub thinking: Option<Receiver<Option<Move>>>,
}

pub struct PuzzleState {
    pub theme: String,
    pub list: Vec<Puzzle>,
    pub idx: usize,
    pub step: usize,
    pub player: Color,
    pub solved: bool,
    pub attempts: u32,
    pub hint_level: u8,
    pub pending: Option<Instant>,
    pub solved_count: u32,
    pub streak: u32,
    pub source: String,
}

impl PuzzleState {
    pub fn current(&self) -> &Puzzle {
        &self.list[self.idx]
    }
}

pub struct OnlineState {
    pub rx: Receiver<NetEvent>,
    pub stream: Option<TcpStream>,
    pub cancel: Arc<AtomicBool>,
    pub is_host: bool,
    pub my_color: Color,
    pub started: bool,
    pub my_name: String,
    pub opp_name: String,
    pub chat: Vec<(String, String)>,
    pub info: String,
}

pub enum Mode {
    Local,
    Ai(AiState),
    Puzzle(PuzzleState),
    Online(OnlineState),
}

pub struct Game {
    pub pos: Position,
    pub history: Vec<Position>,
    pub moves: Vec<(Move, String)>,
    pub cursor: u8,
    pub selected: Option<u8>,
    pub targets: Vec<Move>,
    pub last_move: Option<Move>,
    pub flipped: bool,
    pub status: Status,
    pub resigned: Option<Color>,
    pub message: String,
    pub promo_pending: Option<Vec<Move>>,
    pub mode: Mode,
}

impl Game {
    fn new(mode: Mode) -> Game {
        Game {
            pos: Position::start(),
            history: vec![],
            moves: vec![],
            cursor: sq(4, 1),
            selected: None,
            targets: vec![],
            last_move: None,
            flipped: false,
            status: Status::Ongoing,
            resigned: None,
            message: "White to move".into(),
            promo_pending: None,
            mode,
        }
    }

    fn reset_board(&mut self, pos: Position) {
        self.pos = pos;
        self.history.clear();
        self.moves.clear();
        self.selected = None;
        self.targets.clear();
        self.last_move = None;
        self.status = self.pos.status();
        self.resigned = None;
        self.promo_pending = None;
    }

    fn orient(&mut self, side: Color) {
        self.flipped = side == Color::Black;
        self.cursor = if self.flipped { sq(4, 6) } else { sq(4, 1) };
    }

    pub fn is_over(&self) -> bool {
        self.status.is_over() || self.resigned.is_some()
    }

    pub fn result_text(&self) -> Option<String> {
        if let Some(c) = self.resigned {
            Some(format!("{} resigned — {} wins", c.name(), c.opp().name()))
        } else if self.status.is_over() {
            Some(self.status.describe())
        } else {
            None
        }
    }

    fn turn_message(&self) -> String {
        if let Some(r) = self.result_text() {
            return r;
        }
        format!("{} to move{}", self.pos.side.name(), if self.pos.in_check() { " — check!" } else { "" })
    }

    fn can_move(&self) -> bool {
        if self.is_over() {
            return false;
        }
        match &self.mode {
            Mode::Local => true,
            Mode::Ai(a) => self.pos.side == a.human && a.thinking.is_none(),
            Mode::Puzzle(p) => !p.solved && p.pending.is_none() && self.pos.side == p.player,
            Mode::Online(o) => o.started && o.stream.is_some() && self.pos.side == o.my_color,
        }
    }

    fn apply_move(&mut self, m: Move) {
        let san = self.pos.san(m);
        self.history.push(self.pos.clone());
        self.pos.make_move(m);
        self.moves.push((m, san));
        self.last_move = Some(m);
        self.selected = None;
        self.targets.clear();
        self.status = self.pos.status();
    }

    fn pop(&mut self) -> bool {
        match self.history.pop() {
            Some(p) => {
                self.pos = p;
                self.moves.pop();
                self.last_move = self.moves.last().map(|x| x.0);
                self.status = self.pos.status();
                self.resigned = None;
                self.selected = None;
                self.targets.clear();
                true
            }
            None => false,
        }
    }

    pub fn hint_squares(&self) -> Vec<u8> {
        let mut v = vec![];
        if let Mode::Puzzle(p) = &self.mode {
            if p.hint_level > 0 && !p.solved {
                if let Some(u) = p.current().moves.get(p.step).filter(|u| u.len() >= 4) {
                    v.extend(parse_sq(&u[0..2]));
                    if p.hint_level > 1 {
                        v.extend(parse_sq(&u[2..4]));
                    }
                }
            }
        }
        v
    }

    fn move_cursor(&mut self, df: i8, dr: i8) {
        let (df, dr) = if self.flipped { (-df, -dr) } else { (df, dr) };
        let f = ((self.cursor % 8) as i8 + df).clamp(0, 7) as u8;
        let r = ((self.cursor / 8) as i8 + dr).clamp(0, 7) as u8;
        self.cursor = sq(f, r);
    }

    pub fn activate(&mut self, s: u8) {
        self.cursor = s;
        if !self.can_move() {
            return;
        }
        if let Some(sel) = self.selected {
            let opts: Vec<Move> = self.targets.iter().copied().filter(|m| m.to == s).collect();
            if opts.len() > 1 {
                self.promo_pending = Some(opts);
                self.message = "Promote to: (q)ueen (r)ook (b)ishop k(n)ight".into();
                return;
            }
            if let Some(&m) = opts.first() {
                self.user_move(m);
                return;
            }
            if sel == s {
                self.selected = None;
                self.targets.clear();
                return;
            }
        }
        match self.pos.piece(s) {
            Some(p) if p.color == self.pos.side => {
                self.selected = Some(s);
                self.targets = self.pos.legal_from(s);
                if self.targets.is_empty() {
                    self.message = "That piece has no legal moves".into();
                }
            }
            _ => {
                self.selected = None;
                self.targets.clear();
            }
        }
    }

    fn user_move(&mut self, m: Move) {
        if matches!(self.mode, Mode::Puzzle(_)) {
            self.puzzle_attempt(m);
            return;
        }
        self.apply_move(m);
        self.message = self.turn_message();
        if let Mode::Online(o) = &mut self.mode {
            if let Some(s) = o.stream.as_mut() {
                if net::send(s, &NetMsg::Move { uci: m.uci() }).is_err() {
                    self.message = "Failed to send move — connection lost?".into();
                }
            }
        }
        self.start_ai_if_needed();
    }

    // ---------- vs computer ----------

    fn start_ai_if_needed(&mut self) {
        let over = self.is_over();
        let pos = self.pos.clone();
        if let Mode::Ai(a) = &mut self.mode {
            if over || pos.side == a.human || a.thinking.is_some() {
                return;
            }
            let p = PERSONALITIES[a.personality].clone();
            self.message = format!("{} is thinking…", p.name);
            let (tx, rx) = channel();
            thread::spawn(move || {
                let t = Instant::now();
                let m = engine::choose_move(&pos, &p);
                let min = Duration::from_millis(400);
                if t.elapsed() < min {
                    thread::sleep(min - t.elapsed());
                }
                let _ = tx.send(m);
            });
            a.thinking = Some(rx);
        }
    }

    // ---------- puzzles ----------

    fn load_puzzle(&mut self) {
        for _ in 0..10 {
            let (fen, first) = match &self.mode {
                Mode::Puzzle(p) => (p.current().fen.clone(), p.current().moves[0].clone()),
                _ => return,
            };
            if let Ok(pos) = Position::from_fen(&fen) {
                self.reset_board(pos);
                if let Some(m) = self.pos.parse_uci(&first) {
                    self.apply_move(m);
                    let player = self.pos.side;
                    self.orient(player);
                    if let Mode::Puzzle(p) = &mut self.mode {
                        p.player = player;
                        p.step = 1;
                        p.solved = false;
                        p.attempts = 0;
                        p.hint_level = 0;
                        p.pending = None;
                    }
                    self.message = format!("{} to play — find the best move", player.name());
                    return;
                }
            }
            self.advance_puzzle_index(); 
        }
        self.message = "Could not load a valid puzzle".into();
    }

    fn advance_puzzle_index(&mut self) {
        if let Mode::Puzzle(p) = &mut self.mode {
            p.idx += 1;
            if p.idx >= p.list.len() {
                let (list, source) = puzzle::load_batch(&p.theme, 50);
                p.list = list;
                p.source = source;
                p.idx = 0;
            }
        }
    }

    fn puzzle_attempt(&mut self, m: Move) {
        let (expected, total) = match &self.mode {
            Mode::Puzzle(p) => (p.current().moves.get(p.step).cloned().unwrap_or_default(), p.current().moves.len()),
            _ => return,
        };
        let mut after = self.pos.clone();
        after.make_move(m);
        let mate = matches!(after.status(), Status::Checkmate(_));
        if m.uci() == expected || mate {
            self.apply_move(m);
            let mut msg = String::new();
            if let Mode::Puzzle(p) = &mut self.mode {
                p.step += 1;
                p.hint_level = 0;
                if mate || p.step >= total {
                    p.solved = true;
                    p.solved_count += 1;
                    if p.attempts == 0 {
                        p.streak += 1;
                    }
                    msg = format!("Solved{} Press n for the next puzzle", if p.attempts == 0 { " cleanly!" } else { "!" });
                } else {
                    p.pending = Some(Instant::now() + Duration::from_millis(450));
                    msg = "Correct! Keep going…".into();
                }
            }
            self.message = msg;
        } else {
            let san = self.pos.san(m);
            if let Mode::Puzzle(p) = &mut self.mode {
                p.attempts += 1;
                p.streak = 0;
            }
            self.selected = None;
            self.targets.clear();
            self.message = format!("{san} isn't it — try again (H for a hint)");
        }
    }

    fn show_solution(&mut self) {
        let mut line = vec![];
        if let Mode::Puzzle(p) = &mut self.mode {
            if p.solved {
                return;
            }
            let mut pos = self.pos.clone();
            for u in &p.current().moves[p.step..] {
                let Some(m) = pos.parse_uci(u) else { break };
                line.push(pos.san(m));
                pos.make_move(m);
            }
            p.solved = true;
            p.streak = 0;
        }
        self.message = format!("Solution: {} — r to retry, n for next", line.join(" "));
    }

    // ---------- online ----------

    fn begin_online(&mut self, color: Color) {
        self.reset_board(Position::start());
        self.orient(color);
        if let Mode::Online(o) = &mut self.mode {
            o.my_color = color;
            o.started = true;
        }
        self.message = format!("You are {}. {}", color.name(), self.turn_message());
    }

    fn send_net(&mut self, msg: NetMsg) {
        if let Mode::Online(o) = &mut self.mode {
            if let Some(s) = o.stream.as_mut() {
                let _ = net::send(s, &msg);
            }
        }
    }

    fn host_rematch(&mut self) {
        let next = match &self.mode {
            Mode::Online(o) if o.is_host => o.my_color.opp(),
            _ => return,
        };
        self.send_net(NetMsg::Start { host_is_white: next == Color::White });
        self.begin_online(next);
    }

    fn poll_net(&mut self) {
        let mut events = vec![];
        if let Mode::Online(o) = &self.mode {
            while let Ok(e) = o.rx.try_recv() {
                events.push(e);
            }
        }
        for e in events {
            self.handle_net(e);
        }
    }

    fn handle_net(&mut self, e: NetEvent) {
        let Mode::Online(o) = &mut self.mode else { return };
        match e {
            NetEvent::Listening(port) => {
                let ip = net::lan_ip().unwrap_or_else(|| "<your-ip>".into());
                o.info = format!("Hosting on port {port}. Opponent joins with {ip}:{port}");
                self.message = "Waiting for an opponent…".into();
            }
            NetEvent::Connected(mut s) => {
                let _ = net::send(&mut s, &NetMsg::Hello { name: o.my_name.clone() });
                let host = o.is_host;
                if host {
                    let _ = net::send(&mut s, &NetMsg::Start { host_is_white: true });
                }
                o.stream = Some(s);
                o.info = "Connected".into();
                if host {
                    self.begin_online(Color::White);
                } else {
                    self.message = "Connected — waiting for host to start…".into();
                }
            }
            NetEvent::Msg(NetMsg::Hello { name }) => {
                o.chat.push(("*".into(), format!("{name} joined")));
                o.opp_name = name;
            }
            NetEvent::Msg(NetMsg::Start { host_is_white }) => {
                if !o.is_host {
                    self.begin_online(if host_is_white { Color::Black } else { Color::White });
                }
            }
            NetEvent::Msg(NetMsg::Move { uci }) => {
                let mine = o.my_color;
                if o.started && self.pos.side != mine && !self.is_over() {
                    match self.pos.parse_uci(&uci) {
                        Some(m) => {
                            self.apply_move(m);
                            self.message = self.turn_message();
                        }
                        None => self.message = format!("Opponent sent an illegal move ({uci})"),
                    }
                }
            }
            NetEvent::Msg(NetMsg::Chat { text }) => {
                let who = o.opp_name.clone();
                o.chat.push((who, text));
            }
            NetEvent::Msg(NetMsg::Resign) => {
                let opp = o.my_color.opp();
                if !self.is_over() {
                    self.resigned = Some(opp);
                    self.message = self.turn_message();
                }
            }
            NetEvent::Msg(NetMsg::Rematch) => {
                if o.is_host {
                    self.host_rematch();
                }
            }
            NetEvent::Disconnected => {
                o.stream = None;
                o.chat.push(("*".into(), "Opponent disconnected".into()));
                self.message = "Opponent disconnected — Esc to leave".into();
            }
            NetEvent::Error(err) => {
                o.info = err.clone();
                self.message = err;
            }
        }
    }

    // ---------- shared commands ----------

    fn undo(&mut self) {
        match &mut self.mode {
            Mode::Local => {
                self.pop();
            }
            Mode::Ai(a) => {
                a.thinking = None;
                let human = a.human;
                if self.pop() && self.pos.side != human {
                    self.pop();
                }
            }
            _ => {
                self.message = "Undo isn't available here".into();
                return;
            }
        }
        self.message = self.turn_message();
        self.start_ai_if_needed();
    }

    fn new_game_or_next(&mut self) {
        match &mut self.mode {
            Mode::Local => {
                self.reset_board(Position::start());
                self.message = self.turn_message();
            }
            Mode::Ai(a) => {
                a.thinking = None;
                self.reset_board(Position::start());
                self.message = self.turn_message();
                self.start_ai_if_needed();
            }
            Mode::Puzzle(_) => {
                self.advance_puzzle_index();
                self.load_puzzle();
            }
            Mode::Online(_) => self.message = "Use r to request a rematch".into(),
        }
    }

    fn retry_or_rematch(&mut self) {
        match &self.mode {
            Mode::Puzzle(_) => self.load_puzzle(),
            Mode::Online(o) if self.is_over() || !o.started => {
                if o.is_host {
                    self.host_rematch();
                } else {
                    self.send_net(NetMsg::Rematch);
                    self.message = "Rematch requested…".into();
                }
            }
            _ => {}
        }
    }

    fn resign(&mut self) {
        if self.is_over() {
            return;
        }
        match &self.mode {
            Mode::Local => self.resigned = Some(self.pos.side),
            Mode::Ai(a) => self.resigned = Some(a.human),
            Mode::Online(o) => {
                if !o.started {
                    return;
                }
                self.resigned = Some(o.my_color);
                self.send_net(NetMsg::Resign);
            }
            Mode::Puzzle(_) => {
                self.show_solution();
                return;
            }
        }
        self.message = self.turn_message();
    }

    fn send_chat(&mut self, text: String) {
        if let Mode::Online(o) = &mut self.mode {
            if let Some(s) = o.stream.as_mut() {
                let _ = net::send(s, &NetMsg::Chat { text: text.clone() });
                o.chat.push(("You".into(), text));
            }
        }
    }

    fn tick(&mut self) {
        
        let mut ai_result = None;
        if let Mode::Ai(a) = &mut self.mode {
            if let Some(rx) = &a.thinking {
                match rx.try_recv() {
                    Ok(m) => {
                        ai_result = Some(m);
                        a.thinking = None;
                    }
                    Err(TryRecvError::Empty) => {}
                    Err(TryRecvError::Disconnected) => a.thinking = None,
                }
            }
        }
        if let Some(Some(m)) = ai_result {
            if self.pos.legal_moves().contains(&m) {
                self.apply_move(m);
                self.message = self.turn_message();
            }
        }

        // Puzzle opponent reply due?
        let mut reply = None;
        if let Mode::Puzzle(p) = &mut self.mode {
            if p.pending.is_some_and(|t| Instant::now() >= t) {
                p.pending = None;
                reply = p.current().moves.get(p.step).cloned();
                p.step += 1;
            }
        }
        if let Some(u) = reply {
            if let Some(m) = self.pos.parse_uci(&u) {
                self.apply_move(m);
            }
            self.message = "Your move — find the follow-up".into();
        }

        self.poll_net();
    }

    fn shutdown(&mut self) {
        if let Mode::Online(o) = &mut self.mode {
            o.cancel.store(true, Ordering::Relaxed);
            if let Some(s) = &o.stream {
                let _ = s.shutdown(Shutdown::Both);
            }
        }
    }
}

pub struct NetForm {
    pub name: String,
    pub port: String,
    pub addr: String,
    pub field: usize,
    pub error: String,
}

pub struct App {
    pub screen: Screen,
    pub running: bool,
    pub menu_idx: usize,
    pub ai_idx: usize,
    pub theme_idx: usize,
    pub net: NetForm,
    pub game: Option<Game>,
    pub letters: bool,
    pub chat_input: Option<String>,
    pub board_inner: Rect,
    pub cell: (u16, u16),
}

fn nav(idx: &mut usize, len: usize, code: KeyCode) {
    match code {
        KeyCode::Up | KeyCode::Char('k') => *idx = (*idx + len - 1) % len,
        KeyCode::Down | KeyCode::Char('j') => *idx = (*idx + 1) % len,
        _ => {}
    }
}

impl App {
    pub fn new() -> App {
        App {
            screen: Screen::Menu,
            running: true,
            menu_idx: 0,
            ai_idx: 3,
            theme_idx: 0,
            net: NetForm {
                name: std::env::var("USER").unwrap_or_else(|_| "Player".into()),
                port: "7777".into(),
                addr: "127.0.0.1:7777".into(),
                field: 1,
                error: String::new(),
            },
            game: None,
            letters: false,
            chat_input: None,
            board_inner: Rect::default(),
            cell: (7, 3),
        }
    }

    pub fn tick(&mut self) {
        if let Some(g) = self.game.as_mut() {
            g.tick();
        }
    }

    pub fn shutdown(&mut self) {
        if let Some(g) = self.game.as_mut() {
            g.shutdown();
        }
    }

    fn leave_game(&mut self) {
        self.shutdown();
        self.game = None;
        self.chat_input = None;
        self.screen = Screen::Menu;
    }

    pub fn on_key(&mut self, k: KeyEvent) {
        if k.code == KeyCode::Char('c') && k.modifiers.contains(KeyModifiers::CONTROL) {
            self.shutdown();
            self.running = false;
            return;
        }
        match self.screen {
            Screen::Menu => self.key_menu(k.code),
            Screen::AiPick => self.key_ai_pick(k.code),
            Screen::ThemePick => self.key_theme(k.code),
            Screen::NetSetup => self.key_net(k.code),
            Screen::Game => self.key_game(k.code),
        }
    }

    fn key_menu(&mut self, code: KeyCode) {
        nav(&mut self.menu_idx, MENU.len(), code);
        match code {
            KeyCode::Enter => match self.menu_idx {
                0 => {
                    self.game = Some(Game::new(Mode::Local));
                    self.screen = Screen::Game;
                }
                1 => self.screen = Screen::AiPick,
                2 => self.screen = Screen::ThemePick,
                3 => {
                    self.net.error.clear();
                    self.screen = Screen::NetSetup;
                }
                _ => self.running = false,
            },
            KeyCode::Char('q') => self.running = false,
            _ => {}
        }
    }

    fn key_ai_pick(&mut self, code: KeyCode) {
        nav(&mut self.ai_idx, PERSONALITIES.len(), code);
        let human = match code {
            KeyCode::Enter | KeyCode::Char('w') => Color::White,
            KeyCode::Char('b') => Color::Black,
            KeyCode::Char('r') => {
                if rand::thread_rng().gen_bool(0.5) {
                    Color::White
                } else {
                    Color::Black
                }
            }
            KeyCode::Esc => {
                self.screen = Screen::Menu;
                return;
            }
            _ => return,
        };
        let mut g = Game::new(Mode::Ai(AiState { personality: self.ai_idx, human, thinking: None }));
        g.orient(human);
        g.start_ai_if_needed();
        self.game = Some(g);
        self.screen = Screen::Game;
    }

    fn key_theme(&mut self, code: KeyCode) {
        nav(&mut self.theme_idx, THEMES.len(), code);
        match code {
            KeyCode::Enter => {
                let theme = THEMES[self.theme_idx].0.to_string();
                let (list, source) = puzzle::load_batch(&theme, 50);
                let ps = PuzzleState {
                    theme,
                    list,
                    idx: 0,
                    step: 1,
                    player: Color::White,
                    solved: false,
                    attempts: 0,
                    hint_level: 0,
                    pending: None,
                    solved_count: 0,
                    streak: 0,
                    source,
                };
                let mut g = Game::new(Mode::Puzzle(ps));
                g.load_puzzle();
                self.game = Some(g);
                self.screen = Screen::Game;
            }
            KeyCode::Esc => self.screen = Screen::Menu,
            _ => {}
        }
    }

    fn key_net(&mut self, code: KeyCode) {
        let field = match self.net.field {
            0 => &mut self.net.name,
            1 => &mut self.net.port,
            _ => &mut self.net.addr,
        };
        match code {
            KeyCode::Up | KeyCode::BackTab => self.net.field = (self.net.field + 2) % 3,
            KeyCode::Down | KeyCode::Tab => self.net.field = (self.net.field + 1) % 3,
            KeyCode::Backspace => {
                field.pop();
            }
            KeyCode::Char(c) if field.len() < 40 && !c.is_control() => field.push(c),
            KeyCode::Esc => self.screen = Screen::Menu,
            KeyCode::Enter => match self.net.field {
                0 => self.net.field = 1,
                1 => self.start_host(),
                _ => self.start_join(),
            },
            _ => {}
        }
    }

    fn online_state(&self, rx: Receiver<NetEvent>, cancel: Arc<AtomicBool>, is_host: bool, info: String) -> OnlineState {
        OnlineState {
            rx,
            stream: None,
            cancel,
            is_host,
            my_color: Color::White,
            started: false,
            my_name: if self.net.name.trim().is_empty() { "Player".into() } else { self.net.name.trim().into() },
            opp_name: "Opponent".into(),
            chat: vec![],
            info,
        }
    }

    fn start_host(&mut self) {
        let Ok(port) = self.net.port.trim().parse::<u16>() else {
            self.net.error = "Port must be a number like 7777".into();
            return;
        };
        let (tx, rx) = channel();
        let cancel = Arc::new(AtomicBool::new(false));
        net::host(port, tx, cancel.clone());
        let o = self.online_state(rx, cancel, true, format!("Starting server on port {port}…"));
        let mut g = Game::new(Mode::Online(o));
        g.message = "Starting server…".into();
        self.game = Some(g);
        self.screen = Screen::Game;
    }

    fn start_join(&mut self) {
        let addr = self.net.addr.trim().to_string();
        if !addr.contains(':') {
            self.net.error = "Address should look like 192.168.1.20:7777".into();
            return;
        }
        let (tx, rx) = channel();
        net::join(addr.clone(), tx);
        let o = self.online_state(rx, Arc::new(AtomicBool::new(false)), false, format!("Connecting to {addr}…"));
        let mut g = Game::new(Mode::Online(o));
        g.message = format!("Connecting to {addr}…");
        self.game = Some(g);
        self.screen = Screen::Game;
    }

    fn key_game(&mut self, code: KeyCode) {
        let Some(g) = self.game.as_mut() else {
            self.screen = Screen::Menu;
            return;
        };

        // Typing a chat message.
        if let Some(buf) = self.chat_input.as_mut() {
            match code {
                KeyCode::Esc => self.chat_input = None,
                KeyCode::Enter => {
                    let text = buf.trim().to_string();
                    self.chat_input = None;
                    if !text.is_empty() {
                        g.send_chat(text);
                    }
                }
                KeyCode::Backspace => {
                    buf.pop();
                }
                KeyCode::Char(c) if buf.len() < 200 => buf.push(c),
                _ => {}
            }
            return;
        }

        // Choosing a promotion piece.
        if let Some(opts) = g.promo_pending.clone() {
            let kind = match code {
                KeyCode::Char('q') | KeyCode::Enter => Kind::Queen,
                KeyCode::Char('r') => Kind::Rook,
                KeyCode::Char('b') => Kind::Bishop,
                KeyCode::Char('n') => Kind::Knight,
                KeyCode::Esc => {
                    g.promo_pending = None;
                    g.message = "Promotion cancelled".into();
                    return;
                }
                _ => return,
            };
            if let Some(&m) = opts.iter().find(|m| m.promo == Some(kind)) {
                g.promo_pending = None;
                g.user_move(m);
            }
            return;
        }

        match code {
            KeyCode::Left | KeyCode::Char('h') => g.move_cursor(-1, 0),
            KeyCode::Right | KeyCode::Char('l') => g.move_cursor(1, 0),
            KeyCode::Up | KeyCode::Char('k') => g.move_cursor(0, 1),
            KeyCode::Down | KeyCode::Char('j') => g.move_cursor(0, -1),
            KeyCode::Enter | KeyCode::Char(' ') => {
                let c = g.cursor;
                g.activate(c);
            }
            KeyCode::Esc | KeyCode::Char('q') => {
                if g.selected.is_some() {
                    g.selected = None;
                    g.targets.clear();
                } else {
                    self.leave_game();
                }
            }
            KeyCode::Char('f') => g.flipped = !g.flipped,
            KeyCode::Char('p') => self.letters = !self.letters,
            KeyCode::Char('u') => g.undo(),
            KeyCode::Char('n') => g.new_game_or_next(),
            KeyCode::Char('r') => g.retry_or_rematch(),
            KeyCode::Char('x') => g.resign(),
            KeyCode::Char('H') => {
                if let Mode::Puzzle(p) = &mut g.mode {
                    if !p.solved {
                        p.hint_level = (p.hint_level + 1).min(2);
                        p.attempts += 1;
                        g.message = if p.hint_level == 1 { "Hint: move the highlighted piece".into() } else { "Hint: there's the target square too".into() };
                    }
                }
            }
            KeyCode::Char('t') => {
                if matches!(g.mode, Mode::Online(_)) {
                    self.chat_input = Some(String::new());
                }
            }
            _ => {}
        }
    }

    pub fn on_mouse(&mut self, ev: MouseEvent) {
        if self.screen != Screen::Game || self.chat_input.is_some() {
            return;
        }
        let MouseEventKind::Down(MouseButton::Left) = ev.kind else { return };
        let r = self.board_inner;
        let (cw, ch) = self.cell;
        if ev.column < r.x + 3 || ev.row < r.y {
            return;
        }
        let col = (ev.column - r.x - 3) / cw;
        let row = (ev.row - r.y) / ch;
        if col >= 8 || row >= 8 {
            return;
        }
        if let Some(g) = self.game.as_mut() {
            if g.promo_pending.is_some() {
                return;
            }
            let file = if g.flipped { 7 - col } else { col } as u8;
            let rank = if g.flipped { row } else { 7 - row } as u8;
            g.activate(sq(file, rank));
        }
    }
}
