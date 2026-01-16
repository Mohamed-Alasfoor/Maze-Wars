// src/bin/client.rs
use maze_wars::client::renderer::col;

use macroquad::prelude::*;
use std::net::SocketAddr;

use maze_wars::client::network::NetClient;
use maze_wars::client::renderer::{CrosshairStyle, Scene};
use maze_wars::common::protocol::*;

/// Custom window configuration: start in fullscreen.
fn window_conf() -> Conf {
    Conf {
        window_title: "Maze Wars".to_owned(),
        fullscreen: true,
        ..Default::default()
    }
}

// ====== THEME ======
const UI_BG: Color = Color::new(0.07, 0.07, 0.09, 0.94);
const UI_CARD: Color = Color::new(0.12, 0.12, 0.16, 0.96);
const UI_ACCENT: Color = Color::new(1.00, 0.86, 0.20, 1.00);
const UI_TEXT: Color = Color::new(0.92, 0.94, 0.98, 1.00);
const UI_TEXT_DIM: Color = Color::new(0.70, 0.74, 0.80, 1.00);
const UI_BORDER: Color = Color::new(0.28, 0.32, 0.40, 1.00);
const UI_SHADOW: Color = Color::new(0.00, 0.00, 0.00, 0.55);
const UI_DANGER: Color = Color::new(0.95, 0.35, 0.35, 1.00);
const UI_OK: Color = Color::new(0.45, 0.86, 0.55, 1.00);

#[inline]
fn draw_shadow(rect: Rect, spread: f32) {
    draw_rectangle(rect.x + spread, rect.y + spread, rect.w, rect.h, UI_SHADOW);
}

fn draw_card(rect: Rect, thick: f32) {
    draw_shadow(rect, 6.0);
    draw_rectangle(rect.x, rect.y, rect.w, rect.h, UI_CARD);
    draw_rectangle_lines(rect.x, rect.y, rect.w, rect.h, thick, UI_BORDER);
}

fn draw_panel(rect: Rect) {
    draw_shadow(rect, 10.0);
    draw_rectangle(rect.x, rect.y, rect.w, rect.h, UI_BG);
    draw_rectangle_lines(rect.x, rect.y, rect.w, rect.h, 2.0, UI_BORDER);
}

fn ui_title(center_x: f32, y: f32, title: &str, subtitle: Option<&str>) {
    let t = measure_text(title, None, 40, 1.0);
    draw_text(title, center_x - t.width * 0.5 + 2.0, y + 2.0, 40.0, BLACK);
    draw_text(title, center_x - t.width * 0.5, y, 40.0, UI_ACCENT);

    if let Some(sub) = subtitle {
        let s = measure_text(sub, None, 22, 1.0);
        draw_text(sub, center_x - s.width * 0.5, y + 32.0, 22.0, UI_TEXT_DIM);
    }
}

fn ui_label(x: f32, y: f32, txt: &str) {
    draw_text(txt, x, y, 20.0, UI_TEXT_DIM);
}

fn caret_visible() -> bool {
    ((get_time() * 1000.0) as i64 / 500) % 2 == 0
}

/// Defer state changes until after the frame to satisfy the borrow checker.
enum Transition {
    None,
    ToMenu,
    ToError(String),
    ToWaiting {
        net: NetClient,
        my: u32,
    },
    ToPlaying {
        net: NetClient,
        my: u32,
        accept: JoinAccept,
    },
    ToWinner {
        net: NetClient,
        standings: Vec<ScoreEntry>,
    },
}

/// Client high-level states.
enum ClientState {
    Menu,
    WaitingRoom(LobbyUi),
    Playing(PlayingUi),
    Winner(WinnerUi),
    Error(String),
}

struct MenuFields {
    server_addr: String,
    username: String,
    active: usize,
    status: String,
    suppress_input_frames: u8,
}

impl Default for MenuFields {
    fn default() -> Self {
        Self {
            server_addr: "127.0.0.1:45000".to_string(),
            username: "Player".to_string(),
            active: 0,
            status: "Enter server & name, then press Enter".into(),
            suppress_input_frames: 0,
        }
    }
}

struct LobbyUi {
    net: Option<NetClient>,
    my_id: u32,
    time_ms_left: u64,
    votes: [u32; 4],
    players: Vec<String>,
    selected: usize, // 0..=3
    last_update: std::time::Instant,
}

struct PlayingUi {
    net: Option<NetClient>,
    scene: Scene,
    my_id: u32,
    paused: bool,
    show_settings: bool,
    chat_open: bool,
    chat_input: String,
    chat_history: Vec<(String, String)>, // (player_name, message)
}

struct WinnerUi {
    net: Option<NetClient>,
    standings: Vec<ScoreEntry>,
    username: String,
}

#[inline]
fn mouse_over(r: Rect) -> bool {
    let (mx, my) = mouse_position();
    r.contains(vec2(mx, my))
}

#[derive(Clone, Copy)]
enum ButtonKind {
    Primary,
    Ghost,
    Danger,
}

fn ui_button(r: Rect, label: &str, kind: ButtonKind) -> bool {
    let hovered = mouse_over(r);
    let (bg, border, txt) = match kind {
        ButtonKind::Primary => {
            let base = UI_ACCENT;
            let bg = if hovered {
                Color::new(base.r, base.g, base.b, 0.95)
            } else {
                Color::new(base.r, base.g, base.b, 0.85)
            };
            (bg, WHITE, BLACK)
        }
        ButtonKind::Ghost => {
            let bg = if hovered {
                col(40, 44, 52, 180)
            } else {
                col(35, 38, 46, 150)
            };
            (bg, UI_BORDER, UI_TEXT)
        }
        ButtonKind::Danger => {
            let base = UI_DANGER;
            let bg = if hovered {
                Color::new(base.r, base.g, base.b, 0.95)
            } else {
                Color::new(base.r, base.g, base.b, 0.85)
            };
            (bg, WHITE, WHITE)
        }
    };

    draw_shadow(r, 4.0);
    draw_rectangle(r.x, r.y, r.w, r.h, bg);
    draw_rectangle_lines(r.x, r.y, r.w, r.h, 2.0, border);

    let t = measure_text(label, None, 22, 1.0);
    draw_text(
        label,
        r.x + (r.w - t.width) * 0.5,
        r.y + (r.h + 22.0) * 0.5 - 6.0,
        22.0,
        txt,
    );

    hovered && is_mouse_button_pressed(MouseButton::Left)
}

#[derive(Clone, Copy)]
enum FieldKind {
    Server,
    Username,
}

fn text_input_filtered(field: &mut String, active: bool, kind: FieldKind) {
    if !active {
        return;
    }
    while let Some(c) = get_char_pressed() {
        match c {
            '\u{8}' => {
                field.pop(); // backspace
            }
            '\n' | '\r' | '\t' => {}
            _ => {
                let allow = match kind {
                    FieldKind::Server => {
                        c.is_ascii_alphanumeric() || c == '.' || c == ':' || c == '-'
                    }
                    FieldKind::Username => c.is_ascii_alphanumeric() || c == '_',
                };
                if allow {
                    field.push(c);
                }
            }
        }
    }
}

fn sanitize_server(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == ':' || *c == '-')
        .collect()
}

fn sanitize_username(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if c.is_ascii_alphanumeric() || c == '_' {
            out.push(c);
        }
    }
    out
}

/// NEW: shared connect logic used by Enter key and Connect button
fn try_connect(menu: &mut MenuFields) -> Option<Transition> {
    menu.server_addr = sanitize_server(&menu.server_addr);
    menu.username = sanitize_username(&menu.username);

    if menu.server_addr.is_empty() {
        menu.status = "Server address is empty".into();
        return None;
    }
    if menu.username.len() < 3 || menu.username.len() > 16 {
        menu.status = "Username must be 3–16 chars [A-Z a-z 0-9 _]".into();
        return None;
    }
    let srv: SocketAddr = match menu.server_addr.parse() {
        Ok(a) => a,
        Err(_) => {
            menu.status = "Invalid server (use ip:port)".into();
            return None;
        }
    };
    let local = "0.0.0.0:0";
    match NetClient::connect(local, srv) {
        Ok(net) => {
            let name = menu.username.clone();
            if let Err(e) = net.join(name) {
                menu.status = format!("Join send failed: {e}");
                None
            } else {
                Some(Transition::ToWaiting { net, my: 0 })
            }
        }
        Err(e) => {
            menu.status = format!("Socket error: {e}");
            None
        }
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    let mut state = ClientState::Menu;
    let mut menu = MenuFields::default();

    loop {
        // Background vignette
        let w = screen_width();
        let h = screen_height();
        draw_rectangle(0.0, 0.0, w, h, col(10, 12, 14, 255));
        for i in 0..8 {
            let a = (i as f32) / 8.0;
            let c = lerp(UI_BG, UI_CARD, a * 0.5 + 0.2);
            let pad = (i as f32) * 22.0;
            draw_rectangle(
                pad,
                pad,
                w - pad * 2.0,
                h - pad * 2.0,
                Color::new(c.r, c.g, c.b, 0.04),
            );
        }

        let mut transition = Transition::None;

        let input_locked = match &state {
            ClientState::Menu => menu.suppress_input_frames > 0,
            _ => false,
        };

        match &mut state {
            // ---------------- MENU ----------------
            ClientState::Menu => {
                // Main panel centered
                let panel_w = (w * 0.60).clamp(680.0, 900.0);
                let panel_h = 360.0;
                let panel = Rect::new((w - panel_w) * 0.5, (h - panel_h) * 0.42, panel_w, panel_h);
                draw_panel(panel);

                ui_title(
                    w * 0.5,
                    panel.y - 64.0,
                    "MAZE WARS",
                    Some("Fast Arena FPS "),
                );

                // Drain stray input when returning
                if menu.suppress_input_frames > 0 {
                    let mut drained = 0;
                    while get_char_pressed().is_some() {
                        drained += 1;
                        if drained > 128 {
                            break;
                        }
                    }
                    menu.suppress_input_frames -= 1;
                }

                let left_x = panel.x + 34.0;
                let top_y = panel.y + 32.0;

                // Server field
                ui_label(left_x, top_y + 20.0, "Server (ip:port)");
                let server_rect = Rect::new(panel.x + 32.0, top_y + 32.0, panel.w - 64.0, 44.0);
                draw_card(server_rect, 2.0);
                let active0 = menu.active == 0;
                if active0 {
                    draw_rectangle_lines(
                        server_rect.x,
                        server_rect.y,
                        server_rect.w,
                        server_rect.h,
                        2.0,
                        UI_ACCENT,
                    );
                }
                let sv = format!(
                    "{}{}",
                    menu.server_addr,
                    if active0 && caret_visible() { "|" } else { "" }
                );
                draw_text(
                    &sv,
                    server_rect.x + 12.0,
                    server_rect.y + 30.0,
                    22.0,
                    UI_TEXT,
                );

                // Username field
                ui_label(left_x, top_y + 92.0, "Username");
                let user_rect = Rect::new(panel.x + 32.0, top_y + 104.0, panel.w - 64.0, 44.0);
                draw_card(user_rect, 2.0);
                let active1 = menu.active == 1;
                if active1 {
                    draw_rectangle_lines(
                        user_rect.x,
                        user_rect.y,
                        user_rect.w,
                        user_rect.h,
                        2.0,
                        UI_ACCENT,
                    );
                }
                let uv = format!(
                    "{}{}",
                    menu.username,
                    if active1 && caret_visible() { "|" } else { "" }
                );
                draw_text(&uv, user_rect.x + 12.0, user_rect.y + 30.0, 22.0, UI_TEXT);

                // Status line
                let st = format!("Status: {}", menu.status);
                draw_text(&st, left_x, panel.y + panel_h - 82.0, 18.0, UI_TEXT_DIM);

                // Buttons row
                let bw = 160.0;
                let bh = 44.0;
                let gap = 16.0;
                let total = bw * 2.0 + gap;
                let bx = (w - total) * 0.5;
                let by = panel.y + panel_h - 56.0;

                if ui_button(Rect::new(bx, by, bw, bh), "Connect", ButtonKind::Primary) {
                    if let Some(t) = try_connect(&mut menu) {
                        transition = t;
                    }
                }
                if ui_button(
                    Rect::new(bx + bw + gap, by, bw, bh),
                    "Quit",
                    ButtonKind::Ghost,
                ) {
                    break;
                }

                // Keyboard focus switch (blocked while input_locked)
                if !input_locked && is_key_pressed(KeyCode::Tab) {
                    menu.active = (menu.active + 1) % 2;
                }

                // Text input (blocked while input_locked)
                if !input_locked {
                    if menu.active == 0 {
                        text_input_filtered(&mut menu.server_addr, true, FieldKind::Server);
                    } else {
                        text_input_filtered(&mut menu.username, true, FieldKind::Username);
                    }
                }

                // Connect via keyboard Enter (blocked while input_locked)
                if !input_locked && is_key_pressed(KeyCode::Enter) {
                    if let Some(t) = try_connect(&mut menu) {
                        transition = t;
                    }
                }
            }

            // ---------------- LOBBY ----------------
            ClientState::WaitingRoom(lobby) => {
                if let Some(net) = lobby.net.as_mut() {
                    net.keepalive_tick();
                }

                // Read server messages
                let mut leave_loop = false;
                loop {
                    let msg_opt = {
                        if let Some(net) = lobby.net.as_mut() {
                            net.poll()
                        } else {
                            None
                        }
                    };
                    let Some(msg) = msg_opt else { break };
                    match msg {
                        ServerToClient::JoinOk(accept) => {
                            lobby.my_id = accept.player_id;
                            lobby.time_ms_left = accept.lobby_ms_left;
                            lobby.last_update = std::time::Instant::now();
                        }
                        ServerToClient::LobbyState(st) => {
                            lobby.time_ms_left = st.time_ms_left;
                            lobby.votes = st.votes;
                            lobby.players = st.players;
                            lobby.last_update = std::time::Instant::now();
                        }
                        ServerToClient::LevelChanged(accept) => {
                            if let Some(net) = lobby.net.take() {
                                transition = Transition::ToPlaying {
                                    net,
                                    my: lobby.my_id,
                                    accept,
                                };
                                leave_loop = true;
                            }
                        }
                        ServerToClient::MatchOver { standings } => {
                            if let Some(net) = lobby.net.take() {
                                transition = Transition::ToWinner { net, standings };
                                leave_loop = true;
                            }
                        }
                        ServerToClient::JoinRejected(r) => {
                            transition =
                                Transition::ToError(format!("Join rejected: {}", r.reason));
                            leave_loop = true;
                        }
                        ServerToClient::ServerFull => {
                            transition = Transition::ToError("Server full".into());
                            leave_loop = true;
                        }
                        ServerToClient::Snapshot(_)
                        | ServerToClient::HitConfirm { .. }
                        | ServerToClient::Pong(_)
                        | ServerToClient::ChatMessage(_) => {}
                    }
                    if leave_loop {
                        break;
                    }
                }

                // Layout
                let panel_w = (w * 0.86).clamp(840.0, 1400.0);
                let panel_h = (h * 0.64).clamp(420.0, 720.0);
                let panel = Rect::new((w - panel_w) * 0.5, (h - panel_h) * 0.48, panel_w, panel_h);
                draw_panel(panel);
                ui_title(
                    w * 0.5,
                    panel.y - 68.0,
                    "VOTE FOR MAP",
                    Some("First to start when players more than 2"),
                );

                // Vote cards
                let labels = ["Map 1 (Easy)", "Map 2 (Normal)", "Map 3 (Hard)", "Random"];
                let cards_w = panel.w - 48.0;
                let card_w = (cards_w - 3.0 * 16.0) / 4.0;
                let card_h = 150.0;
                let x0 = panel.x + 24.0;
                let y0 = panel.y + 26.0;

                for i in 0..4 {
                    let x = x0 + (card_w + 16.0) * i as f32;
                    let r = Rect::new(x, y0, card_w, card_h);
                    draw_card(r, 2.0);

                    // thumbnail band
                    let thumb = Rect::new(r.x, r.y, r.w, 68.0);
                    let grad_top = col(58, 66, 80, 255);
                    let grad_bot = col(42, 46, 56, 255);
                    for yy in 0..(thumb.h as i32) {
                        let t = yy as f32 / thumb.h.max(1.0);
                        let cc = Color::new(
                            grad_top.r + (grad_bot.r - grad_top.r) * t,
                            grad_top.g + (grad_bot.g - grad_top.g) * t,
                            grad_top.b + (grad_bot.b - grad_top.b) * t,
                            1.0,
                        );
                        draw_line(
                            thumb.x,
                            thumb.y + yy as f32,
                            thumb.x + thumb.w,
                            thumb.y + yy as f32,
                            1.0,
                            cc,
                        );
                    }

                    // title
                    let lbl = labels[i];
                    let tt = measure_text(lbl, None, 20, 1.0);
                    draw_text(lbl, r.x + (r.w - tt.width) * 0.5, r.y + 92.0, 20.0, UI_TEXT);

                    // vote bar
                    let v = lobby.votes[i] as f32;
                    let vmax = (lobby.votes.iter().copied().max().unwrap_or(1)) as f32;
                    let ratio = if vmax <= 0.0 {
                        0.0
                    } else {
                        (v / vmax).clamp(0.0, 1.0)
                    };
                    let bar = Rect::new(r.x + 14.0, r.y + r.h - 38.0, r.w - 28.0, 18.0);
                    draw_rectangle(bar.x, bar.y, bar.w, bar.h, col(28, 32, 40, 200));
                    draw_rectangle(
                        bar.x,
                        bar.y,
                        bar.w * ratio,
                        bar.h,
                        Color::new(UI_ACCENT.r, UI_ACCENT.g, UI_ACCENT.b, 0.85),
                    );
                    draw_rectangle_lines(bar.x, bar.y, bar.w, bar.h, 2.0, UI_BORDER);

                    // numeric vote badge
                    let count = lobby.votes[i];
                    let badge_cx = r.x + r.w - 16.0;
                    let badge_cy = r.y + 16.0;
                    draw_circle(badge_cx, badge_cy, 12.0, col(255, 255, 193, 7));
                    draw_circle_lines(badge_cx, badge_cy, 12.0, 1.6, UI_BORDER);
                    let s = count.to_string();
                    let m = measure_text(&s, None, 16, 1.0);
                    draw_text(
                        &s,
                        badge_cx - m.width / 2.0,
                        badge_cy + m.offset_y / 2.0 + 1.0,
                        16.0,
                        BLACK,
                    );

                    // selection ring
                    if i == lobby.selected {
                        draw_rectangle_lines(
                            r.x - 2.0,
                            r.y - 2.0,
                            r.w + 4.0,
                            r.h + 4.0,
                            3.0,
                            UI_ACCENT,
                        );
                    }
                }

                // Countdown / players
                let elapsed_ms = lobby.last_update.elapsed().as_millis() as u64;
                let ms_left = lobby.time_ms_left.saturating_sub(elapsed_ms);
                let waiting_for_players = lobby.players.len() < 2;

                let info_y = y0 + card_h + 26.0;
                if waiting_for_players {
                    draw_text(
                        "Waiting for players to join (need at least 2)",
                        panel.x + 24.0,
                        info_y,
                        22.0,
                        UI_TEXT_DIM,
                    );
                } else {
                    let secs = ((ms_left as f32) / 1000.0).ceil().max(0.0) as i32;
                    let cd = format!("Match starts in: {}s", secs);
                    draw_text(&cd, panel.x + 24.0, info_y, 22.0, UI_OK);
                }

                // Players list card
                let plist = Rect::new(
                    panel.x + 24.0,
                    info_y + 26.0,
                    panel.w - 48.0,
                    panel.h - (info_y - panel.y) - 56.0,
                );
                draw_card(plist, 2.0);
                let mut yy = plist.y + 26.0;
                draw_text("Players", plist.x + 16.0, yy, 22.0, UI_TEXT);
                yy += 10.0;
                draw_line(
                    plist.x + 12.0,
                    yy,
                    plist.x + plist.w - 12.0,
                    yy,
                    1.0,
                    UI_BORDER,
                );
                yy += 22.0;
                for name in &lobby.players {
                    draw_text(name, plist.x + 18.0, yy, 20.0, UI_TEXT_DIM);
                    yy += 22.0;
                }

                // Footer hint + controls
                draw_text(
                    "[Right Arrow/Left Arrow] select map   [Enter] vote   [Esc] Main Menu",
                    panel.x + 24.0,
                    panel.y + panel.h - 20.0,
                    18.0,
                    UI_TEXT_DIM,
                );

                // Inputs
                if is_key_pressed(KeyCode::Left) && lobby.selected > 0 {
                    lobby.selected -= 1;
                }
                if is_key_pressed(KeyCode::Right) && lobby.selected < 3 {
                    lobby.selected += 1;
                }
                if is_key_pressed(KeyCode::Enter) {
                    let choice = match lobby.selected {
                        0 => MapChoice::Map1,
                        1 => MapChoice::Map2,
                        2 => MapChoice::Map3,
                        _ => MapChoice::Random,
                    };
                    if let Some(net) = lobby.net.as_ref() {
                        net.vote(choice);
                    }
                }
                if is_key_pressed(KeyCode::Escape) {
                    transition = Transition::ToMenu;
                }
            }

            // ---------------- PLAYING ----------------
            ClientState::Playing(ui) => {
                // Chat toggle (T)
                if is_key_pressed(KeyCode::T) && !ui.chat_open && !ui.paused {
                    ui.chat_open = true;
                    ui.chat_input.clear();
                    set_cursor_grab(false);
                    show_mouse(true);
                }

                // Pause toggling
                if is_key_pressed(KeyCode::Escape) {
                    if ui.chat_open {
                        ui.chat_open = false;
                        set_cursor_grab(true);
                        show_mouse(false);
                    } else if !ui.paused {
                        ui.paused = true;
                        ui.show_settings = false;
                        set_cursor_grab(false);
                        show_mouse(true);
                    } else if ui.show_settings {
                        ui.show_settings = false;
                    } else {
                        ui.paused = false;
                        set_cursor_grab(true);
                        show_mouse(false);
                    }
                }

                if let Some(net) = ui.net.as_mut() {
                    net.keepalive_tick();
                }

                // Poll messages
                let mut leave_loop = false;
                loop {
                    let msg_opt = { ui.net.as_mut().and_then(|n| n.poll()) };
                    let Some(msg) = msg_opt else { break };
                    match msg {
                        ServerToClient::Snapshot(snap) => ui.scene.apply_snapshot(&snap),
                        ServerToClient::HitConfirm { .. } => ui.scene.on_hit_confirm(),
                        ServerToClient::MatchOver { standings } => {
                            if let Some(net) = ui.net.take() {
                                transition = Transition::ToWinner { net, standings };
                                leave_loop = true;
                            }
                        }
                        ServerToClient::LevelChanged(accept) => {
                            ui.scene.apply_join(&accept, ui.my_id)
                        }
                        ServerToClient::ChatMessage(chat) => {
                            ui.chat_history.push((chat.player_name, chat.message));
                            if ui.chat_history.len() > 50 {
                                ui.chat_history.remove(0);
                            }
                        }
                        ServerToClient::Pong(_) => {}
                        ServerToClient::JoinOk(_)
                        | ServerToClient::LobbyState(_)
                        | ServerToClient::JoinRejected(_)
                        | ServerToClient::ServerFull => {}
                    }
                    if leave_loop {
                        break;
                    }
                }

                // Chat input
                if ui.chat_open {
                    while let Some(c) = get_char_pressed() {
                        match c {
                            '\u{8}' => {
                                ui.chat_input.pop();
                            }
                            '\n' | '\r' => {
                                if !ui.chat_input.trim().is_empty() {
                                    if let Some(net) = ui.net.as_ref() {
                                        net.send_chat(ui.chat_input.clone());
                                    }
                                }
                                ui.chat_open = false;
                                ui.chat_input.clear();
                                set_cursor_grab(true);
                                show_mouse(false);
                            }
                            _ if ui.chat_input.len() < 100 => {
                                ui.chat_input.push(c);
                            }
                            _ => {}
                        }
                    }
                }

                // Send input if active
                if !ui.paused && !ui.chat_open {
                    if let Some(net) = ui.net.as_mut() {
                        let input = ui.scene.build_input();
                        net.send_input(&input);
                        if ui.scene.fire_just() {
                            if let Some((px, py, yaw)) = ui.scene.my_pose() {
                                let len = ui.scene.fire_raycast_length(px, py, yaw, 30.0);
                                ui.scene.spawn_shot_fx(yaw, len);
                            }
                        }
                        ui.scene.tick_fire_fx();
                    }
                }

                // Draw world/HUD
                ui.scene.draw();

                // Chat history (last 5)
                let mut cy = screen_height() - 140.0;
                for (name, msg) in ui.chat_history.iter().rev().take(5).rev() {
                    let text = format!("{}: {}", name, msg);
                    draw_text(&text, 12.0, cy, 18.0, col(255, 255, 255, 200));
                    cy += 20.0;
                }

                // Chat input box
                if ui.chat_open {
                    let box_h = 36.0;
                    let box_y = screen_height() - 46.0;
                    draw_shadow(Rect::new(10.0, box_y, screen_width() - 20.0, box_h), 3.0);
                    draw_rectangle(10.0, box_y, screen_width() - 20.0, box_h, UI_BG);
                    draw_rectangle_lines(10.0, box_y, screen_width() - 20.0, box_h, 2.0, UI_ACCENT);
                    let prompt = format!(
                        "Say: {}{}",
                        ui.chat_input,
                        if caret_visible() { "|" } else { "" }
                    );
                    draw_text(&prompt, 16.0, box_y + 24.0, 20.0, UI_TEXT);
                }

                if ui.paused {
                    draw_pause_overlay(ui, &mut transition);
                } else if !ui.chat_open {
                    draw_text(
                        "[W/S] move   [A/D] strafe   [Mouse] look   [LMB/Space] fire   [Tab] scoreboard   [T] chat",
                        12.0,
                        screen_height() - 12.0,
                        18.0,
                        UI_TEXT_DIM,
                    );
                }
            }

            // ---------------- WINNER ----------------
            ClientState::Winner(win) => {
                if let Some(net) = win.net.as_mut() {
                    net.keepalive_tick();
                }

                // Poll rejoin outcomes
                let mut leave_loop = false;
                loop {
                    let msg_opt = { win.net.as_mut().and_then(|n| n.poll()) };
                    let Some(msg) = msg_opt else { break };
                    match msg {
                        ServerToClient::JoinOk(accept) => {
                            if let Some(net) = win.net.take() {
                                transition = Transition::ToWaiting {
                                    net,
                                    my: accept.player_id,
                                };
                                leave_loop = true;
                            }
                        }
                        ServerToClient::JoinRejected(r) => {
                            transition =
                                Transition::ToError(format!("Rejoin failed: {}", r.reason));
                            leave_loop = true;
                        }
                        _ => {}
                    }
                    if leave_loop {
                        break;
                    }
                }

                // Layout
                let pw = (w * 0.80).clamp(820.0, 1400.0);
                let ph = (h * 0.62).clamp(420.0, 700.0);
                let rect = Rect::new((w - pw) * 0.5, (h - ph) * 0.48, pw, ph);
                draw_panel(rect);

                ui_title(w * 0.5, rect.y - 64.0, "MATCH OVER", Some("Great fight!"));

                // Winner banner (no emoji)
                if let Some(top) = win.standings.first() {
                    let banner = Rect::new(rect.x + 24.0, rect.y + 22.0, rect.w - 48.0, 76.0);
                    draw_card(banner, 2.0);
                    let title = format!(
                        "Winner: {}   •   Score {}   •   K/D {}/{}",
                        top.name, top.score, top.kills, top.deaths
                    );
                    let tt = measure_text(&title, None, 28, 1.0);
                    draw_text(
                        &title,
                        banner.x + (banner.w - tt.width) * 0.5,
                        banner.y + 50.0,
                        28.0,
                        UI_TEXT,
                    );
                }

                // Scoreboard table
                let table = Rect::new(rect.x + 24.0, rect.y + 106.0, rect.w - 48.0, rect.h - 180.0);
                draw_card(table, 2.0);
                let headers = ["#", "Player", "Kills", "Deaths", "Score"];
                let cols = [0.06, 0.22, 0.62, 0.76, 0.90];
                let mut y = table.y + 26.0;

                for (i, hname) in headers.iter().enumerate() {
                    draw_text(hname, table.x + table.w * cols[i], y, 20.0, UI_TEXT_DIM);
                }
                y += 8.0;
                draw_line(
                    table.x + 12.0,
                    y,
                    table.x + table.w - 12.0,
                    y,
                    1.0,
                    UI_BORDER,
                );
                y += 26.0;

                for (i, row) in win.standings.iter().enumerate() {
                    let name_col = if i == 0 { UI_ACCENT } else { UI_TEXT };
                    draw_text(
                        &format!("{}", i + 1),
                        table.x + table.w * cols[0],
                        y,
                        20.0,
                        UI_TEXT,
                    );
                    draw_text(&row.name, table.x + table.w * cols[1], y, 20.0, name_col);
                    draw_text(
                        &format!("{}", row.kills),
                        table.x + table.w * cols[2],
                        y,
                        20.0,
                        UI_TEXT,
                    );
                    draw_text(
                        &format!("{}", row.deaths),
                        table.x + table.w * cols[3],
                        y,
                        20.0,
                        UI_TEXT,
                    );
                    draw_text(
                        &format!("{}", row.score),
                        table.x + table.w * cols[4],
                        y,
                        20.0,
                        UI_TEXT,
                    );
                    y += 22.0;
                }

                // Buttons
                let bw = 220.0;
                let bh = 44.0;
                let gap = 24.0;
                let total = bw * 2.0 + gap;
                let bx = (w - total) * 0.5;
                let by = rect.y + rect.h - 60.0;

                if ui_button(
                    Rect::new(bx, by, bw, bh),
                    "Return to Lobby",
                    ButtonKind::Primary,
                ) {
                    if let Some(net) = win.net.as_ref() {
                        let _ = net.return_to_lobby(win.username.clone());
                    }
                }
                if ui_button(
                    Rect::new(bx + bw + gap, by, bw, bh),
                    "Main Menu",
                    ButtonKind::Ghost,
                ) {
                    transition = Transition::ToMenu;
                }

                draw_text(
                    "Press [Esc] for Main Menu",
                    12.0,
                    h - 12.0,
                    18.0,
                    UI_TEXT_DIM,
                );
                if is_key_pressed(KeyCode::Escape) {
                    transition = Transition::ToMenu;
                }
            }

            // ---------------- ERROR ----------------
            ClientState::Error(msg) => {
                let box_w = (w * 0.58).clamp(600.0, 960.0);
                let box_h = 220.0;
                let rect = Rect::new((w - box_w) * 0.5, (h - box_h) * 0.48, box_w, box_h);
                draw_panel(rect);
                ui_title(w * 0.5, rect.y - 58.0, "ERROR", None);
                draw_text(msg, rect.x + 24.0, rect.y + 84.0, 22.0, UI_TEXT);
                draw_text(
                    "[Esc] back to menu",
                    rect.x + 24.0,
                    rect.y + 120.0,
                    18.0,
                    UI_TEXT_DIM,
                );
                if is_key_pressed(KeyCode::Escape) {
                    transition = Transition::ToMenu;
                }
            }
        }

        // -------- apply staged transition --------
        match transition {
            Transition::None => {}
            Transition::ToMenu => {
                state = ClientState::Menu;
                set_cursor_grab(false);
                show_mouse(true);
                menu.suppress_input_frames = 12; // was 3
                let mut drained = 0;
                while let Some(_c) = get_char_pressed() {
                    drained += 1;
                    if drained > 512 {
                        break;
                    } // slightly higher just in case
                }
            }

            Transition::ToError(e) => {
                state = ClientState::Error(e);
            }
            Transition::ToWaiting { net, my } => {
                set_cursor_grab(false);
                show_mouse(true);
                state = ClientState::WaitingRoom(LobbyUi {
                    net: Some(net),
                    my_id: my,
                    time_ms_left: 0,
                    votes: [0; 4],
                    players: vec![],
                    selected: 0,
                    last_update: std::time::Instant::now(),
                });
            }
            Transition::ToPlaying { net, my, accept } => {
                set_cursor_grab(true);
                show_mouse(false);
                let mut scene = Scene::new(my, accept.width, accept.height, accept.tiles.clone());
                scene.apply_join(&accept, my);
                state = ClientState::Playing(PlayingUi {
                    net: Some(net),
                    scene,
                    my_id: my,
                    paused: false,
                    show_settings: false,
                    chat_open: false,
                    chat_input: String::new(),
                    chat_history: Vec::new(),
                });
            }
            Transition::ToWinner { net, standings } => {
                set_cursor_grab(false);
                show_mouse(true);
                state = ClientState::Winner(WinnerUi {
                    net: Some(net),
                    standings,
                    username: menu.username.clone(),
                });
            }
        }

        next_frame().await;
    }
}

// -------- Pause/Settings overlay drawing --------
fn draw_pause_overlay(ui: &mut PlayingUi, transition: &mut Transition) {
    let w = screen_width();
    let h = screen_height();

    // dim bg
    draw_rectangle(0.0, 0.0, w, h, Color::new(0.0, 0.0, 0.0, 0.62));

    let panel_w = (w * 0.44).clamp(520.0, 900.0);
    let panel_h = (h * 0.56).clamp(420.0, 640.0);
    let x = (w - panel_w) * 0.5;
    let y = (h - panel_h) * 0.5;
    let panel = Rect::new(x, y, panel_w, panel_h);
    draw_panel(panel);

    let title = if ui.show_settings {
        "Settings"
    } else {
        "Paused"
    };
    let tt = measure_text(title, None, 36, 1.0);
    draw_text(
        title,
        x + (panel_w - tt.width) * 0.5,
        y + 40.0,
        36.0,
        UI_ACCENT,
    );

    if !ui.show_settings {
        // Main pause buttons
        let bw = 260.0;
        let bh = 46.0;
        let gap = 18.0;
        let bx = x + (panel_w - bw) * 0.5;
        let mut by = y + 100.0;

        if ui_button(Rect::new(bx, by, bw, bh), "Continue", ButtonKind::Primary) {
            ui.paused = false;
            set_cursor_grab(true);
            show_mouse(false);
        }
        by += bh + gap;

        if ui_button(Rect::new(bx, by, bw, bh), "Settings", ButtonKind::Ghost) {
            ui.show_settings = true;
        }
        by += bh + gap;

        if ui_button(Rect::new(bx, by, bw, bh), "Leave Game", ButtonKind::Danger) {
            ui.net.take();
            *transition = Transition::ToMenu;
        }

        draw_text(
            "Tip: Press [Esc] to resume",
            x + (panel_w - 280.0) * 0.5,
            y + panel_h - 16.0,
            18.0,
            UI_TEXT_DIM,
        );
        return;
    }

    // SETTINGS VIEW — aligned using right-anchored controls so nothing spills out
    let margin = 32.0;
    let label_x = x + margin;
    let mut row_y = y + 102.0;

    // -------- Mouse Sensitivity row --------
    draw_text("Mouse Sensitivity", label_x, row_y, 22.0, UI_TEXT);

    // control sizes
    let btn_w = 44.0;
    let btn_h = 36.0;
    let value_w = 88.0;
    let gap = 8.0;
    let total_w = btn_w + gap + value_w + gap + btn_w;

    // anchor to right edge inside panel
    let controls_x = x + panel_w - margin - total_w;
    let controls_y = row_y - 26.0;

    // ASCII "-" to avoid missing glyph squares
    if ui_button(
        Rect::new(controls_x, controls_y, btn_w, btn_h),
        "-",
        ButtonKind::Ghost,
    ) {
        ui.scene.mouse_sens = (ui.scene.mouse_sens * 0.90).max(0.02);
    }

    let sens_val = format!("{:.2}", ui.scene.mouse_sens);
    let m = measure_text(&sens_val, None, 22, 1.0);
    let value_box = Rect::new(controls_x + btn_w + gap, controls_y, value_w, btn_h);
    draw_card(value_box, 2.0);
    draw_text(
        &sens_val,
        value_box.x + (value_w - m.width) * 0.5,
        value_box.y + 24.0,
        22.0,
        UI_TEXT,
    );

    if ui_button(
        Rect::new(
            controls_x + btn_w + gap + value_w + gap,
            controls_y,
            btn_w,
            btn_h,
        ),
        "+",
        ButtonKind::Ghost,
    ) {
        ui.scene.mouse_sens = (ui.scene.mouse_sens * 1.10).min(3.0);
    }

    row_y += 64.0;

    // -------- Crosshair row --------
    draw_text("Crosshair", label_x, row_y, 22.0, UI_TEXT);

    let cx_btn_w = 140.0;
    let cx_btn_h = 40.0;
    let cx_gap = 12.0;
    let cx_total = cx_btn_w * 2.0 + cx_gap;

    let cx_x = x + panel_w - margin - cx_total;
    let cx_y = row_y - 26.0;

    let current_is_plus = matches!(ui.scene.crosshair, CrosshairStyle::Plus);
    if ui_button(
        Rect::new(cx_x, cx_y, cx_btn_w, cx_btn_h),
        "Plus",
        if current_is_plus {
            ButtonKind::Primary
        } else {
            ButtonKind::Ghost
        },
    ) {
        ui.scene.crosshair = CrosshairStyle::Plus;
    }
    if ui_button(
        Rect::new(cx_x + cx_btn_w + cx_gap, cx_y, cx_btn_w, cx_btn_h),
        "Dot",
        if !current_is_plus {
            ButtonKind::Primary
        } else {
            ButtonKind::Ghost
        },
    ) {
        ui.scene.crosshair = CrosshairStyle::Dot;
    }

    row_y += 96.0;

    // -------- Back button (centered) --------
    let back_w = 200.0;
    let back_h = 44.0;
    if ui_button(
        Rect::new(x + (panel_w - back_w) * 0.5, row_y, back_w, back_h),
        "Back",
        ButtonKind::Ghost,
    ) {
        ui.show_settings = false;
    }

    draw_text(
        "Press [Esc] to go back",
        x + (panel_w - 220.0) * 0.5,
        y + panel_h - 16.0,
        18.0,
        UI_TEXT_DIM,
    );
}

// Small utility: color lerp (kept local to this file to avoid extra exports)
fn lerp(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    Color::new(
        a.r + (b.r - a.r) * t,
        a.g + (b.g - a.g) * t,
        a.b + (b.b - a.b) * t,
        a.a + (b.a - a.a) * t,
    )
}
