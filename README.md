# Maze Wars

**Maze Wars** is a real-time multiplayer first-person shooter game built entirely in **Rust** using the [macroquad](https://github.com/not-fl3/macroquad) game engine.  
It features smooth graphics, real-time networking via UDP sockets, customizable UI, and multiple gameplay states such as lobby voting, match play, and winner screens.

---

## 🎮 Features

- Fullscreen immersive FPS gameplay.
- Lobby system with map voting and countdown timer.
- Real-time multiplayer with low-latency UDP networking.
- Dynamic maze maps and player state synchronization.
- In-game chat system with live message rendering.
- Adjustable mouse sensitivity and crosshair styles.
- Pause and Settings overlays with full keyboard/mouse control.
- Winner leaderboard and match statistics display.

---

## 🧱 Project Structure

```
multiplayer-fps/
├── src/
│   ├── bin/
│   │   ├── client.rs        # Game client (UI, rendering, networking)
│   │   └── server.rs        # Game server (session and player logic)
│   ├── client/
│   │   ├── network.rs       # UDP communication and protocol serialization
│   │   ├── renderer.rs      # Scene rendering and UI drawing
│   │   └── mod.rs
│   ├── common/
│   │   ├── maze.rs          # Maze layout generation
│   │   ├── player.rs        # Player data and behavior
│   │   ├── protocol.rs      # Shared client/server message types
│   │   └── mod.rs
│   ├── server/
│   │   ├── game_server.rs   # Core multiplayer game logic
│   │   └── mod.rs
│   └── lib.rs
├── Cargo.toml               # Rust dependencies and package metadata
└── .gitignore
```

---

## ⚙️ Building & Running

### 1. Build the Project

Before running, build both the server and client binaries:

```bash
cargo build --bin server
cargo build --bin client
```

### 2. Run the Game

Start the server first:

```bash
cargo run --bin server
```

Then start the client in another terminal:

```bash
cargo run --bin client
```

Optionally, set a custom bind address for the server:

```bash
MAZE_WARS_BIND=0.0.0.0:45000 cargo run --bin server
```

---

## 🧠 Controls

| Action              | Key                  |
| :------------------ | :------------------- |
| Move Forward / Back | W / S                |
| Strafe Left / Right | A / D                |
| Look                | Mouse                |
| Fire                | Left Mouse / Space   |
| Chat                | T                    |
| Pause Menu          | Esc                  |
| Vote in Lobby       | Left / Right + Enter |
| Toggle Crosshair    | Settings Menu        |
| Adjust Sensitivity  | [ or ]               |
| Reset Sensitivity   | \                    |
| Scoreboard          | Tab                  |

---

## 🖥️ Technical Overview

- **Language:** Rust
- **Engine:** Macroquad
- **Networking:** UDP (bincode serialization)
- **Architecture:** Client-Server (stateless packets)
- **Rendering:** Software raycasting and HUD overlay
- **UI Design:** Custom vector-based UI panels, buttons, and effects
