<div align="center">

# ♞ Knightshade

**Chess in your terminal.** Play a friend, take on ten computer personalities, train tactics on real Lichess puzzles, or challenge someone across the network, all without leaving the command line.

[![CI](https://github.com/RandomMoaz/Knightshade/actions/workflows/ci.yml/badge.svg)](https://github.com/RandomMoaz/Knightshade/actions/workflows/ci.yml)
[![Rust](https://img.shields.io/badge/rust-1.85%2B-orange?logo=rust)](https://www.rust-lang.org)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
![Platforms](https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux-lightgrey)

<img src="docs/screenshots/vs-computer.png" alt="Knightshade: a game against the Tactician computer opponent, with the white king selected and its legal moves, including castling, marked" width="900">

[Features](#features) ·
[Screenshots](#screenshots) ·
[Installation](#installation) ·
[Game modes](#game-modes) ·
[Controls](#controls) ·
[Architecture](#architecture) ·
[Roadmap](#roadmap)

</div>

---

## Features

- **Complete chess rules**: castling, en passant, promotion, checkmate, stalemate, the fifty-move rule and insufficient material. Move generation is verified against standard perft counts.
- **Ten computer opponents**: from *Kitten*, who hangs pieces, to *Cheshire Cat*, who searches seven moves deep. Each one has its own depth, thinking time, error rate and playing style.
- **Tactics trainer**: 26 themes such as forks, pins and mate-in-N, using the [Lichess puzzle database](https://database.lichess.org/#puzzles), with hints, full solutions and a streak counter.
- **Online play**: peer-to-peer over TCP with in-game chat, resign and rematch. No server or account needed.
- **Keyboard and mouse**: arrow keys or Vim keys (`hjkl`), or just click the squares.
- **Responsive and fast**: the engine and the network run on background threads, so the board never freezes. A single native binary works over SSH.

## Screenshots

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/puzzle.png" alt="Tactics puzzle with a two-step hint showing the piece to move and its target square"></td>
    <td width="50%"><img src="docs/screenshots/online.png" alt="Online game between two players with the move list and chat panel"></td>
  </tr>
  <tr>
    <td align="center"><b>Tactics trainer</b>: hints highlight the piece, then the target</td>
    <td align="center"><b>Online play</b>: moves sync instantly, with built-in chat</td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/screenshots/opponents.png" alt="Opponent picker listing the ten computer personalities"></td>
    <td width="50%"><img src="docs/screenshots/menu.png" alt="Main menu"></td>
  </tr>
  <tr>
    <td align="center"><b>Ten personalities</b> to choose from</td>
    <td align="center"><b>Main menu</b></td>
  </tr>
</table>

## Installation

### Prerequisites

- [Rust](https://rustup.rs) **1.85 or newer** (the project uses the 2024 edition). Check with `rustc --version`.
- A terminal with Unicode and true-color support. On Windows, use **[Windows Terminal](https://aka.ms/terminal)**; the legacy console may show boxes instead of chess pieces.

### Build and run

```bash
git clone https://github.com/RandomMoaz/Knightshade.git
cd Knightshade
cargo run --release
```

To install it as a command you can run from anywhere:

```bash
cargo install --git https://github.com/RandomMoaz/Knightshade
knightshade
```

> [!TIP]
> Make the window at least **91 × 28** characters for the large board. Smaller windows switch to a compact board automatically.

### Puzzle database (optional)

Knightshade ships with a few built-in puzzles. For the full Lichess collection, download it into a `data/` folder next to where you run the game:

```bash
mkdir -p data
curl -L -o data/puzzles.csv.zst https://database.lichess.org/lichess_db_puzzle.csv.zst
zstd -d data/puzzles.csv.zst -o data/lichess_puzzles.csv
rm data/puzzles.csv.zst
```

On Windows, install `zstd` first (for example `scoop install zstd` or `choco install zstandard`). The download is a few hundred megabytes and is already excluded by `.gitignore`.

## Game modes

### Local

Two players share one keyboard. Undo, flip the board, or start over at any time.

### Versus the computer

Pick an opponent and a side (White, Black or random). Stronger opponents search deeper and think longer; weaker ones add random noise to their evaluation and sometimes make outright blunders.

| # | Opponent | Search depth | Think time | Blunder chance | Style |
|---:|---|:---:|:---:|:---:|---|
| 1 | Kitten | 1 | 0.3 s | 30% | Balanced |
| 2 | Casual | 2 | 0.5 s | 12% | Balanced |
| 3 | Coffeehouse | 2 | 0.6 s | 6% | Aggressive |
| 4 | Club Player | 3 | 1.0 s | 3% | Balanced |
| 5 | The Wall | 3 | 1.0 s | 2% | Defensive |
| 6 | Bean Counter | 3 | 1.0 s | 2% | Materialist |
| 7 | Attacker | 4 | 1.5 s | 1% | Aggressive |
| 8 | Tactician | 4 | 2.0 s | 0% | Balanced |
| 9 | Expert | 5 | 3.0 s | 0% | Balanced |
| 10 | Cheshire Cat | 7 | 5.0 s | 0% | Balanced |

*Aggressive* opponents bring their pieces toward your king, *Defensive* ones keep pieces close to their own king, and *Materialists* value material above everything else.

### Tactics puzzles

Choose a theme, or *Any theme*, and find the best move. The opponent's replies are played for you. Any move that delivers checkmate counts as a solution, even if it isn't the one in the database.

- `H` once highlights the piece to move; `H` again also shows the target square.
- `x` reveals the full solution, `r` retries the puzzle, `n` loads the next one.

### Online

1. **Host**: choose *Play online*, enter your name, and press `Enter` on **Host on port** (default `7777`). Your LAN address is shown on screen.
2. **Join**: on the other computer, type the host's address (for example `192.168.1.20:7777`) and press `Enter` on **Join address**.

The host plays White first, and colors swap on every rematch. On a home network this works out of the box. Over the internet, the host needs a forwarded port or a VPN such as [Tailscale](https://tailscale.com).

> [!NOTE]
> Traffic is plain, unencrypted TCP. Only play with people you trust, or use a VPN.

## Controls

| Key | Action | Modes |
|---|---|---|
| `←` `↑` `↓` `→` or `h` `j` `k` `l` | Move the cursor | All |
| `Enter`, `Space` or mouse click | Select a piece, then its destination | All |
| `q` `r` `b` `n` | Choose a promotion piece | All |
| `f` | Flip the board | All |
| `p` | Switch between piece symbols and letters | All |
| `Esc` / `q` | Deselect, then return to the menu | All |
| `u` | Undo | Local, vs computer |
| `n` | New game / next puzzle | Local, vs computer, puzzles |
| `x` | Resign / show solution | All |
| `H` | Hint | Puzzles |
| `r` | Retry puzzle / request rematch | Puzzles, online |
| `t` | Chat | Online |
| `Ctrl` + `C` | Quit immediately | All |

## Architecture

Knightshade is about 2,700 lines of dependency-light Rust, built on [ratatui](https://ratatui.rs) and [crossterm](https://github.com/crossterm-rs/crossterm).

```
src/
├── main.rs     Terminal setup and the 40 ms event loop
├── app.rs      State machine: screens, game modes, input handling
├── board.rs    Board representation, FEN, legal move generation, SAN
├── engine.rs   Alpha-beta search, evaluation, personalities
├── puzzle.rs   Lichess CSV loading and built-in puzzles
├── net.rs      TCP networking with a JSON line protocol
└── ui.rs       Rendering: board, panels, menus
```

```mermaid
flowchart LR
    T[Terminal input] --> L[Event loop<br/>main.rs]
    L --> A[App state<br/>app.rs]
    A --> U[Renderer<br/>ui.rs]
    A -- position --> E[Engine thread<br/>engine.rs]
    E -- best move --> A
    A -- moves, chat --> N[Network threads<br/>net.rs]
    N -- events --> A
    A --> B[Rules<br/>board.rs]
```

**Rules.** The board is a 64-square array. Moves are generated pseudo-legally, then any move that leaves the king in check is discarded.

**Engine.** Negamax with alpha-beta pruning, iterative deepening under a time limit, quiescence search on captures, MVV-LVA move ordering, a check extension, and piece-square-table evaluation with a separate endgame king table.

**Concurrency.** The engine and network readers run on their own threads and report back through `mpsc` channels, which the UI drains on every tick. Nothing in the interface ever blocks.

**Protocol.** One JSON object per line: `hello`, `start`, `move` (in UCI notation), `chat`, `resign` and `rematch`. Every incoming move is checked for legality before it is applied.

## Testing

```bash
cargo test --release
```

The suite checks move generation with perft (counting every legal position a few moves deep) on four standard positions, including the well-known *Kiwipete* position, which stresses castling, en passant, promotion and pins. It also covers FEN round-trips, SAN notation, the engine finding mate-in-one and winning free material, puzzle parsing and solvability, and the network message format.

## Roadmap

- [ ] Transposition table with Zobrist hashing for a stronger engine
- [ ] Threefold repetition detection
- [ ] Chess clocks and time controls
- [ ] PGN export and import
- [ ] Game rooms with spectators
- [ ] Move sounds

Ideas and pull requests are welcome; please open an issue first to discuss larger changes.



## License

Released under the [MIT License](LICENSE).
