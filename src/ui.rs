use crate::app::{App, Game, Mode, Screen, MENU};
use crate::board::{sq, Color as Side};
use crate::engine::PERSONALITIES;
use crate::puzzle::{PUZZLE_PATH, THEMES};
use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::style::{Color as C, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, List, ListItem, ListState, Paragraph, Wrap};
use ratatui::Frame;

// Cheshire-ish purple palette.
const LIGHT: C = C::Rgb(176, 140, 212);
const DARK: C = C::Rgb(112, 76, 156);
const LAST_LIGHT: C = C::Rgb(208, 176, 228);
const LAST_DARK: C = C::Rgb(142, 102, 184);
const CURSOR: C = C::Rgb(255, 121, 198);
const SELECTED: C = C::Rgb(255, 204, 102);
const CHECK: C = C::Rgb(230, 70, 90);
const HINT: C = C::Rgb(90, 200, 150);
const CAPTURE: C = C::Rgb(214, 96, 140);
const DOT: C = C::Rgb(250, 235, 255);
const WHITE_PC: C = C::Rgb(255, 255, 255);
const BLACK_PC: C = C::Rgb(18, 8, 28);
const ACCENT: C = C::Rgb(200, 140, 255);
const DIM: C = C::Rgb(150, 140, 165);
const BAR_FG: C = C::Rgb(30, 20, 40);

fn panel(title: &str) -> Block<'_> {
    Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(ACCENT))
        .title(Span::styled(format!(" {title} "), Style::default().fg(ACCENT).add_modifier(Modifier::BOLD)))
}

fn centered(area: Rect, w: u16, h: u16) -> Rect {
    let w = w.min(area.width);
    let h = h.min(area.height);
    Rect { x: area.x + (area.width - w) / 2, y: area.y + (area.height - h) / 2, width: w, height: h }
}

fn center_char(c: char, w: u16) -> String {
    let w = w as usize;
    let left = (w - 1) / 2;
    format!("{}{}{}", " ".repeat(left), c, " ".repeat(w - 1 - left))
}

fn highlight() -> Style {
    Style::default().bg(ACCENT).fg(BAR_FG).add_modifier(Modifier::BOLD)
}

pub fn draw(f: &mut Frame, app: &mut App) {
    let [main, bar] = Layout::vertical([Constraint::Min(0), Constraint::Length(1)]).areas(f.area());
    match app.screen {
        Screen::Menu => draw_menu(f, app, main),
        Screen::AiPick => draw_ai_pick(f, app, main),
        Screen::ThemePick => draw_theme_pick(f, app, main),
        Screen::NetSetup => draw_net(f, app, main),
        Screen::Game => draw_game(f, app, main),
    }
    f.render_widget(Paragraph::new(status_hint(app)).style(Style::default().fg(BAR_FG).bg(ACCENT)), bar);
}

fn status_hint(app: &App) -> String {
    match app.screen {
        Screen::Menu => " ↑↓ choose · Enter select · q quit".into(),
        Screen::AiPick => " ↑↓ choose · Enter/w play White · b play Black · r random side · Esc back".into(),
        Screen::ThemePick => " ↑↓ choose · Enter start · Esc back".into(),
        Screen::NetSetup => " ↑↓/Tab field · type to edit · Enter on Port = host · Enter on Address = join · Esc back".into(),
        Screen::Game => {
            let Some(g) = &app.game else { return String::new() };
            if app.chat_input.is_some() {
                return " Enter send · Esc cancel".into();
            }
            if g.promo_pending.is_some() {
                return " q queen · r rook · b bishop · n knight · Esc cancel".into();
            }
            let extra = match g.mode {
                Mode::Local | Mode::Ai(_) => "u undo · n new game · x resign",
                Mode::Puzzle(_) => "H hint · x show solution · r retry · n next",
                Mode::Online(_) => "t chat · x resign · r rematch",
            };
            format!(" ←↑↓→/hjkl move · Enter/click select · {extra} · f flip · p pieces · Esc menu")
        }
    }
}

fn draw_menu(f: &mut Frame, app: &App, area: Rect) {
    let r = centered(area, 46, 14);
    let block = panel("♞ Knightshade");
    let inner = block.inner(r);
    f.render_widget(block, r);
    let [title, list_area] = Layout::vertical([Constraint::Length(4), Constraint::Min(0)]).areas(inner);
    let t = vec![
        Line::from(""),
        Line::from(Span::styled("K N I G H T S H A D E", Style::default().fg(ACCENT).add_modifier(Modifier::BOLD))),
        Line::from(Span::styled("chess in your terminal", Style::default().fg(DIM))),
    ];
    f.render_widget(Paragraph::new(t).alignment(Alignment::Center), title);
    let items: Vec<ListItem> = MENU.iter().map(|s| ListItem::new(format!("  {s}"))).collect();
    let mut st = ListState::default().with_selected(Some(app.menu_idx));
    f.render_stateful_widget(List::new(items).highlight_style(highlight()).highlight_symbol("▸"), list_area, &mut st);
}

fn draw_ai_pick(f: &mut Frame, app: &App, area: Rect) {
    let r = centered(area, 72, PERSONALITIES.len() as u16 + 6);
    let block = panel("Choose your opponent");
    let inner = block.inner(r);
    f.render_widget(block, r);
    let items: Vec<ListItem> = PERSONALITIES
        .iter()
        .enumerate()
        .map(|(i, p)| {
            ListItem::new(Line::from(vec![
                Span::styled(format!(" {:>2}. {:<14}", i + 1, p.name), Style::default().add_modifier(Modifier::BOLD)),
                Span::styled(p.blurb, Style::default().fg(DIM)),
            ]))
        })
        .collect();
    let [list_area, info] = Layout::vertical([Constraint::Min(0), Constraint::Length(2)]).areas(inner);
    let mut st = ListState::default().with_selected(Some(app.ai_idx));
    f.render_stateful_widget(List::new(items).highlight_style(highlight()), list_area, &mut st);
    let p = &PERSONALITIES[app.ai_idx];
    let detail = format!(" depth {} · {:.1}s think · style {:?}", p.depth, p.think_ms as f32 / 1000.0, p.style);
    f.render_widget(Paragraph::new(Span::styled(detail, Style::default().fg(DIM))), info);
}

fn draw_theme_pick(f: &mut Frame, app: &App, area: Rect) {
    let r = centered(area, 56, (THEMES.len() as u16 + 6).min(area.height));
    let block = panel("Tactics — pick a theme");
    let inner = block.inner(r);
    f.render_widget(block, r);
    let [info, list_area] = Layout::vertical([Constraint::Length(2), Constraint::Min(0)]).areas(inner);
    let db = if std::path::Path::new(PUZZLE_PATH).exists() {
        Span::styled(" ✓ Lichess puzzle database found", Style::default().fg(HINT))
    } else {
        Span::styled(" Database not found — using built-in samples (see README)", Style::default().fg(DIM))
    };
    f.render_widget(Paragraph::new(db), info);
    let items: Vec<ListItem> = THEMES.iter().map(|(_, label)| ListItem::new(format!("  {label}"))).collect();
    let mut st = ListState::default().with_selected(Some(app.theme_idx));
    f.render_stateful_widget(List::new(items).highlight_style(highlight()).highlight_symbol("▸"), list_area, &mut st);
}

fn draw_net(f: &mut Frame, app: &App, area: Rect) {
    let r = centered(area, 64, 13);
    let block = panel("Play online");
    let inner = block.inner(r);
    f.render_widget(block, r);
    let fields = [("Your name", &app.net.name, ""), ("Host on port", &app.net.port, "  ⏎ host"), ("Join address", &app.net.addr, "  ⏎ join")];
    let mut lines = vec![Line::from("")];
    for (i, (label, value, action)) in fields.iter().enumerate() {
        let active = app.net.field == i;
        let style = if active { highlight() } else { Style::default() };
        let cursor = if active { "█" } else { "" };
        lines.push(Line::from(vec![
            Span::styled(format!(" {label:<13}"), Style::default().fg(ACCENT)),
            Span::styled(format!(" {value}{cursor} "), style),
            Span::styled(if active { *action } else { "" }, Style::default().fg(DIM)),
        ]));
        lines.push(Line::from(""));
    }
    lines.push(Line::from(Span::styled(
        " One player hosts, the other joins with host-ip:port. Works on a LAN out of the box; over the internet the host needs a forwarded port or a VPN like Tailscale.",
        Style::default().fg(DIM),
    )));
    if !app.net.error.is_empty() {
        lines.push(Line::from(Span::styled(format!(" {}", app.net.error), Style::default().fg(CHECK))));
    }
    f.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), inner);
}

fn draw_game(f: &mut Frame, app: &mut App, area: Rect) {
    let big = area.height >= 27 && area.width >= 61 + 30;
    let (cw, ch): (u16, u16) = if big { (7, 3) } else { (3, 1) };
    let bw = 3 + 8 * cw + 2;
    let bh = 8 * ch + 1 + 2;
    let [board_area, panel_area] = Layout::horizontal([Constraint::Length(bw), Constraint::Min(20)]).areas(area);
    let board_rect = Rect { height: bh.min(board_area.height), ..board_area };
    app.cell = (cw, ch);
    app.board_inner = Rect { x: board_rect.x + 1, y: board_rect.y + 1, width: bw.saturating_sub(2), height: bh.saturating_sub(2) };

    let letters = app.letters;
    let chat_input = app.chat_input.clone();
    let Some(g) = &app.game else { return };

    let title = match &g.mode {
        Mode::Local => "Local game".to_string(),
        Mode::Ai(a) => format!("vs {}", PERSONALITIES[a.personality].name),
        Mode::Puzzle(p) => format!("Puzzle {}", p.current().id),
        Mode::Online(_) => "Online".to_string(),
    };
    f.render_widget(Paragraph::new(board_lines(g, cw, ch, letters)).block(panel(&title)), board_rect);
    draw_panel(f, g, chat_input, panel_area);
}

fn board_lines(g: &Game, cw: u16, ch: u16, letters: bool) -> Vec<Line<'static>> {
    let check_sq = if g.pos.in_check() { g.pos.king_sq(g.pos.side) } else { None };
    let hints = g.hint_squares();
    let label = Style::default().fg(ACCENT);
    let mut lines = vec![];
    for row in 0..8u8 {
        let rank = if g.flipped { row } else { 7 - row };
        for sub in 0..ch {
            let mid = sub == ch / 2;
            let mut spans = vec![Span::styled(if mid { format!(" {} ", rank + 1) } else { "   ".into() }, label)];
            for col in 0..8u8 {
                let file = if g.flipped { 7 - col } else { col };
                let s = sq(file, rank);
                let light = (file + rank) % 2 == 1;
                let target = g.targets.iter().any(|m| m.to == s);
                let piece = g.pos.piece(s);

                let mut bg = if light { LIGHT } else { DARK };
                if g.last_move.is_some_and(|m| m.from == s || m.to == s) {
                    bg = if light { LAST_LIGHT } else { LAST_DARK };
                }
                if Some(s) == check_sq {
                    bg = CHECK;
                }
                if hints.contains(&s) {
                    bg = HINT;
                }
                if target && piece.is_some() {
                    bg = CAPTURE;
                }
                if g.selected == Some(s) {
                    bg = SELECTED;
                }
                if g.cursor == s {
                    bg = CURSOR;
                }

                let (text, fg) = match (mid, piece) {
                    (true, Some(p)) => {
                        let c = if letters { p.to_char().to_ascii_uppercase() } else { p.glyph() };
                        (center_char(c, cw), if p.color == Side::White { WHITE_PC } else { BLACK_PC })
                    }
                    (true, None) if target => (center_char('•', cw), DOT),
                    _ => (" ".repeat(cw as usize), DOT),
                };
                spans.push(Span::styled(text, Style::default().fg(fg).bg(bg).add_modifier(Modifier::BOLD)));
            }
            lines.push(Line::from(spans));
        }
    }
    let mut files = String::from("   ");
    for col in 0..8u8 {
        let file = if g.flipped { 7 - col } else { col };
        files.push_str(&center_char((b'a' + file) as char, cw));
    }
    lines.push(Line::from(Span::styled(files, label)));
    lines
}

fn draw_panel(f: &mut Frame, g: &Game, chat_input: Option<String>, area: Rect) {
    let typing = chat_input.is_some();
    let constraints: Vec<Constraint> = match g.mode {
        Mode::Puzzle(_) => vec![Constraint::Length(7), Constraint::Length(8), Constraint::Min(3)],
        Mode::Online(_) => vec![Constraint::Length(7), Constraint::Length(9), Constraint::Min(4), Constraint::Length(if typing { 3 } else { 0 })],
        _ => vec![Constraint::Length(7), Constraint::Min(3)],
    };
    let areas = Layout::vertical(constraints).split(area);

    // Info
    let headline = match &g.mode {
        Mode::Local => "Local game — pass and play".to_string(),
        Mode::Ai(a) => {
            let p = &PERSONALITIES[a.personality];
            format!("You ({}) vs {} — {}", a.human.name(), p.name, p.blurb)
        }
        Mode::Puzzle(p) => format!("Play as {}", p.player.name()),
        Mode::Online(o) => {
            if o.started {
                format!("{} ({}) vs {} ({})", o.my_name, o.my_color.name(), o.opp_name, o.my_color.opp().name())
            } else {
                o.info.clone()
            }
        }
    };
    let mut info = vec![Line::from(Span::styled(headline.clone(), Style::default().fg(ACCENT).add_modifier(Modifier::BOLD)))];
    if g.message != headline {
        info.push(Line::from(""));
        info.push(Line::from(g.message.clone()));
    }
    if let Some(r) = g.result_text() {
        if r != g.message {
            info.push(Line::from(Span::styled(r, Style::default().fg(CURSOR).add_modifier(Modifier::BOLD))));
        }
    }
    f.render_widget(Paragraph::new(info).wrap(Wrap { trim: true }).block(panel("Game")), areas[0]);

    let mut next = 1;
    if let Mode::Puzzle(p) = &g.mode {
        let pz = p.current();
        let lines = vec![
            Line::from(vec![Span::styled("Rating  ", Style::default().fg(DIM)), Span::raw(pz.rating.to_string())]),
            Line::from(vec![Span::styled("Themes  ", Style::default().fg(DIM)), Span::raw(pz.themes.join(", "))]),
            Line::from(vec![
                Span::styled("Solved  ", Style::default().fg(DIM)),
                Span::raw(format!("{}   streak {}", p.solved_count, p.streak)),
            ]),
            Line::from(vec![Span::styled("Source  ", Style::default().fg(DIM)), Span::raw(p.source.clone())]),
        ];
        f.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }).block(panel("Puzzle")), areas[1]);
        next = 2;
    }

    // Move list
    let moves_area = areas[next];
    let mut sans: Vec<&str> = g.moves.iter().map(|m| m.1.as_str()).collect();
    if g.history.first().is_some_and(|p| p.side == Side::Black) {
        sans.insert(0, "…");
    }
    let rows: Vec<String> = sans
        .chunks(2)
        .enumerate()
        .map(|(i, c)| format!("{:>3}. {:<9}{}", i + 1, c[0], c.get(1).copied().unwrap_or("")))
        .collect();
    let visible = moves_area.height.saturating_sub(2) as usize;
    let shown: Vec<Line> = rows.iter().skip(rows.len().saturating_sub(visible)).map(|s| Line::from(s.clone())).collect();
    f.render_widget(Paragraph::new(shown).block(panel("Moves")), moves_area);

    // Chat
    if let Mode::Online(o) = &g.mode {
        let chat_area = areas[next + 1];
        let visible = chat_area.height.saturating_sub(2) as usize;
        let lines: Vec<Line> = o
            .chat
            .iter()
            .skip(o.chat.len().saturating_sub(visible))
            .map(|(who, text)| {
                Line::from(vec![Span::styled(format!("{who}: "), Style::default().fg(ACCENT)), Span::raw(text.clone())])
            })
            .collect();
        f.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }).block(panel("Chat (t to talk)")), chat_area);
        if let Some(buf) = chat_input {
            f.render_widget(Paragraph::new(format!("> {buf}█")).block(panel("Say")), areas[next + 2]);
        }
    }
}
