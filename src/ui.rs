//! Modern PokeTech Client UI, Themed HUD, 3D-Projected Floating Health Bars,
//! Dedicated Healing Machine 3D Screen, and Nightfall 3D Cinematic Camera!

use std::collections::HashSet;
use std::sync::{Mutex, OnceLock};

use mod_api::{
    CameraPoseEvent, ClientHost, Corner, DrawContext, GuiEntity, GuiEntityLook, GuiEntityView,
    PayloadBytes, PayloadId,
};

use crate::model::{BeastEntry, BeastOrder, TrainerBuffs, MAX_PARTY, MAX_PC};
use crate::net::{
    decode_nearby_bars, decode_nightfall, decode_sync_full, decode_toast, encode_mount_input,
    encode_rename, BarRelation, NearbyBarInfo, NightfallPacket, MFLAG_BACK, MFLAG_FWD, MFLAG_JUMP,
    MFLAG_LEFT, MFLAG_RIGHT, MFLAG_SNEAK, MFLAG_SPRINT, OP_ACCEPT_DUEL, OP_ACCEPT_TRADE,
    OP_ATTACK_LOOK, OP_CHALLENGE_DUEL, OP_DECLINE_DUEL, OP_DECLINE_TRADE, OP_HEAL_MACHINE_START,
    OP_MOVE_FROM_PC, OP_MOVE_TO_PC, OP_PROPOSE_TRADE, OP_RELEASE, OP_REQUEST_SYNC, OP_SET_ORDER,
    OP_SWAP_PARTY, OP_TOGGLE_DEPLOY, OP_TOGGLE_MOUNT, OP_USE_SPECIAL, PAYLOAD_C2S,
    S2C_HEAL_PROGRESS, S2C_NEARBY_BARS, S2C_NIGHTFALL_CINEMATIC, S2C_OPEN_HEAL_MACHINE,
    S2C_SYNC_FULL, S2C_TOAST,
};
use crate::server::build_variant_nbt;
use crate::species::{find_species, SPECIES};

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum ScreenMode {
    #[default]
    Main,
    HealingMachine,
}

pub fn set_screen_mode(mode: ScreenMode) {
    state().lock().unwrap().screen_mode = mode;
}

// PokeTech Palette (Obsidian Glass + Neon Cyan / Royal Gold / Crimson / Emerald)
const COL_BG_TOP: u32 = 0xF00B_101D;
const COL_BG_BOT: u32 = 0xF412_1A2E;
const COL_CARD_TOP: u32 = 0xE615_1F36;
const COL_CARD_BOT: u32 = 0xE610_1829;
const COL_CARD_SEL: u32 = 0xEE1C_2D4F;
const COL_BORDER: u32 = 0xAA2D_4066;
const COL_CYAN: u32 = 0xFF38_BDF8;
const COL_GOLD: u32 = 0xFFFA_CC15;
const COL_EMERALD: u32 = 0xFF4A_DE80;
const COL_CRIMSON: u32 = 0xFFFF_5C6C;
const COL_VIOLET: u32 = 0xFFC0_84FC;
const COL_TEXT: u32 = 0xFFF1_F5F9;
const COL_MUTED: u32 = 0xFF94_A3B8;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum MainTab {
    #[default]
    Team,
    PcBox,
    Bestiary,
    Guide,
}

#[derive(Clone)]
struct Toast {
    color: u32,
    title: String,
    subtitle: String,
    expires_tick: u64,
}

pub struct ClientState {
    pub party: Vec<BeastEntry>,
    pub pc: Vec<BeastEntry>,
    pub caught: HashSet<String>,
    pub buffs: TrainerBuffs,
    pub special_cd_pct: u8,
    pub riding_slot: Option<u8>,
    pub peers: Vec<String>,
    pub incoming_trade: String,
    pub incoming_duel: String,
    pub duel_status: String,
    pub nearby_bars: Vec<NearbyBarInfo>,

    pub selected_slot: usize,
    pub tab: MainTab,
    pub pc_page: usize,
    pub bestiary_page: usize,
    pub editing_name: bool,
    pub name_buf: String,

    pub screen_mode: ScreenMode,
    pub last_screen_size: [f32; 2],
    pub heal_progress: u8, // 0 = idle, 1..=99 = healing, 100 = done
    pub open_heal_queued: bool,
    pub open_main_queued: bool,
    pub close_screen_queued: bool,
    pub queued_c2s: Vec<Vec<u8>>,

    pub cinematic: Option<NightfallPacket>,
    pub cinematic_ticks_left: u16,
    pub cinematic_total: u16,

    pub tick: u64,
    toast: Option<Toast>,
}

impl Default for ClientState {
    fn default() -> Self {
        Self {
            party: Vec::new(),
            pc: Vec::new(),
            caught: HashSet::new(),
            buffs: TrainerBuffs::base(),
            special_cd_pct: 0,
            riding_slot: None,
            peers: Vec::new(),
            incoming_trade: String::new(),
            incoming_duel: String::new(),
            duel_status: String::new(),
            nearby_bars: Vec::new(),
            selected_slot: 0,
            tab: MainTab::Team,
            pc_page: 0,
            bestiary_page: 0,
            editing_name: false,
            name_buf: String::new(),
            screen_mode: ScreenMode::Main,
            last_screen_size: [480.0, 270.0],
            heal_progress: 0,
            open_heal_queued: false,
            open_main_queued: false,
            close_screen_queued: false,
            queued_c2s: Vec::new(),
            cinematic: None,
            cinematic_ticks_left: 0,
            cinematic_total: 90,
            tick: 0,
            toast: None,
        }
    }
}

static CLIENT_STATE: OnceLock<Mutex<ClientState>> = OnceLock::new();

pub fn state() -> &'static Mutex<ClientState> {
    CLIENT_STATE.get_or_init(|| Mutex::new(ClientState::default()))
}

// === S2C Handler ===
pub fn handle_s2c_payload(data: &[u8]) {
    let Some(&tag) = data.first() else { return };
    let mut cs = state().lock().unwrap();
    match tag {
        S2C_SYNC_FULL => {
            if let Some(pkt) = decode_sync_full(data) {
                cs.party = pkt.party;
                cs.pc = pkt.pc;
                cs.caught = pkt.caught_ids.into_iter().collect();
                cs.buffs = pkt.buffs;
                cs.special_cd_pct = pkt.special_cd_pct;
                cs.riding_slot = pkt.riding_slot;
                cs.peers = pkt.peers;
                cs.incoming_trade = pkt.incoming_trade;
                cs.incoming_duel = pkt.incoming_duel;
                cs.duel_status = pkt.duel_status;
                if cs.selected_slot >= cs.party.len() && !cs.party.is_empty() {
                    cs.selected_slot = cs.party.len() - 1;
                }
            }
        }
        S2C_NEARBY_BARS => {
            if let Some(bars) = decode_nearby_bars(data) {
                cs.nearby_bars = bars;
            }
        }
        S2C_OPEN_HEAL_MACHINE => {
            cs.heal_progress = 0;
            cs.open_heal_queued = true;
        }
        S2C_HEAL_PROGRESS => {
            if let Some(&pct) = data.get(1) {
                cs.heal_progress = pct;
            }
        }
        S2C_NIGHTFALL_CINEMATIC => {
            if let Some(pkt) = decode_nightfall(data) {
                cs.cinematic_total = pkt.duration_ticks.max(20);
                cs.cinematic_ticks_left = pkt.duration_ticks;
                cs.cinematic = Some(pkt);
            }
        }
        S2C_TOAST => {
            if let Some((color, title, subtitle)) = decode_toast(data) {
                let exp = cs.tick + 75;
                cs.toast = Some(Toast {
                    color,
                    title,
                    subtitle,
                    expires_tick: exp,
                });
            }
        }
        _ => {}
    }
}

// === Client Tick: drain queues, keybinds, mount steering, cinematic timer ===
pub fn on_client_tick(host: &mut dyn ClientHost) {
    let mut send_list = Vec::new();
    let mut open_main = false;
    let mut open_heal = false;
    let mut close_now = false;
    let mut riding = false;

    {
        let mut cs = state().lock().unwrap();
        cs.tick = cs.tick.wrapping_add(1);
        if cs.cinematic_ticks_left > 0 {
            cs.cinematic_ticks_left -= 1;
            if cs.cinematic_ticks_left == 0 {
                cs.cinematic = None;
            }
        }
        if let Some(ref t) = cs.toast
            && cs.tick >= t.expires_tick
        {
            cs.toast = None;
        }
        if cs.open_main_queued {
            cs.open_main_queued = false;
            cs.screen_mode = ScreenMode::Main;
            open_main = true;
        }
        if cs.open_heal_queued {
            cs.open_heal_queued = false;
            cs.screen_mode = ScreenMode::HealingMachine;
            open_heal = true;
        }
        if cs.close_screen_queued {
            cs.close_screen_queued = false;
            close_now = true;
        }
        send_list.append(&mut cs.queued_c2s);
        riding = cs.riding_slot.is_some();
    }

    if close_now {
        host.mod_screen_close(crate::ID);
    }
    if open_main || open_heal {
        let _ = host.mod_screen_open(crate::ID);
        send_list.push(vec![OP_REQUEST_SYNC]);
    }

    // Registered Mod Keybinds (only when playing with no screen open!)
    if host.playing() && host.mod_screen().is_none() {
        if host.consume_click(crate::ID, crate::KEY_OPEN_UI) {
            state().lock().unwrap().screen_mode = ScreenMode::Main;
            let _ = host.mod_screen_open(crate::ID);
            send_list.push(vec![OP_REQUEST_SYNC]);
        }
        let sel = state().lock().unwrap().selected_slot as u8;
        if host.consume_click(crate::ID, crate::KEY_TOGGLE) {
            send_list.push(vec![OP_TOGGLE_DEPLOY, sel]);
        }
        if host.consume_click(crate::ID, crate::KEY_ATTACK) {
            send_list.push(vec![OP_ATTACK_LOOK, sel]);
        }
        if host.consume_click(crate::ID, crate::KEY_SPECIAL) {
            send_list.push(vec![OP_USE_SPECIAL, sel]);
        }
        if host.consume_click(crate::ID, crate::KEY_MOUNT) {
            send_list.push(vec![OP_TOGGLE_MOUNT, sel]);
        }
        if host.consume_click(crate::ID, crate::KEY_SWAP) {
            let mut cs = state().lock().unwrap();
            if !cs.party.is_empty() {
                cs.selected_slot = (cs.selected_slot + 1) % cs.party.len();
            }
        }

        // Send smooth 20Hz mount steering while riding a captured beast!
        if riding {
            let mut flags = 0u8;
            if is_vanilla_down(host, "key.forward") {
                flags |= MFLAG_FWD;
            }
            if is_vanilla_down(host, "key.back") {
                flags |= MFLAG_BACK;
            }
            if is_vanilla_down(host, "key.left") {
                flags |= MFLAG_LEFT;
            }
            if is_vanilla_down(host, "key.right") {
                flags |= MFLAG_RIGHT;
            }
            if is_vanilla_down(host, "key.jump") {
                flags |= MFLAG_JUMP;
            }
            if is_vanilla_down(host, "key.sneak") {
                flags |= MFLAG_SNEAK;
            }
            if is_vanilla_down(host, "key.sprint") {
                flags |= MFLAG_SPRINT;
            }
            if let Some(cam) = host.camera() {
                send_list.push(encode_mount_input(flags, cam.yaw, cam.pitch));
            }
        }
    }

    for bytes in send_list {
        let _ = host.send_payload_to_server(&PayloadId(PAYLOAD_C2S.into()), PayloadBytes(bytes));
    }
}

fn is_vanilla_down(host: &dyn ClientHost, name: &str) -> bool {
    host.mapping(name)
        .ok()
        .flatten()
        .is_some_and(|m| m.down)
}

// === Nightfall 3D Cinematic Camera (`Hooks::camera_pose`) ===
pub fn on_camera_pose(host: &dyn ClientHost, event: &mut CameraPoseEvent<'_>) {
    let (left, total) = {
        let cs = state().lock().unwrap();
        (cs.cinematic_ticks_left, cs.cinematic_total)
    };
    if left == 0 || total == 0 {
        return;
    }
    let progress = 1.0 - (f32::from(left) - event.partial).max(0.0) / f32::from(total);
    // Smooth cinematic orbit around the player & their freshly summoned companion!
    let Some(anchor_ent) = host.camera_entity() else { return };
    let Some(center) = anchor_ent.position(host) else { return };
    let angle = (progress * std::f32::consts::PI * 1.15 - 0.6) as f64;
    let radius = 5.4 - f64::from(progress) * 1.1;
    let cam_x = center[0] + angle.cos() * radius;
    let cam_y = center[1] + 2.15 + (progress * std::f32::consts::PI).sin() as f64 * 0.45;
    let cam_z = center[2] + angle.sin() * radius;

    let dx = center[0] - cam_x;
    let dy = (center[1] + 1.1) - cam_y;
    let dz = center[2] - cam_z;
    let horiz = (dx * dx + dz * dz).sqrt().max(0.01);
    let yaw = ((-dx).atan2(dz).to_degrees()) as f32;
    let pitch = (-(dy.atan2(horiz)).to_degrees()) as f32;

    *event.position = [cam_x, cam_y, cam_z];
    event.yaw = yaw;
    event.pitch = pitch;
}

// === Drawing Primitives (PokeTech Modern Theme) ===
fn draw_border(batch: &mut dyn DrawContext, r: [f32; 4], col: u32) {
    let [x, y, w, h] = r;
    batch.fill([x, y, w, 1.0], col);
    batch.fill([x, y + h - 1.0, w, 1.0], col);
    batch.fill([x, y, 1.0, h], col);
    batch.fill([x + w - 1.0, y, 1.0, h], col);
}

fn draw_glass_panel(batch: &mut dyn DrawContext, r: [f32; 4], border: u32, accent_top: Option<u32>) {
    batch.fill_gradient(r, COL_BG_TOP, COL_BG_BOT);
    draw_border(batch, r, border);
    if let Some(ac) = accent_top {
        batch.fill([r[0] + 1.0, r[1] + 1.0, r[2] - 2.0, 2.0], ac);
    }
}

fn draw_card(batch: &mut dyn DrawContext, r: [f32; 4], selected: bool, accent: u32) {
    if selected {
        batch.fill_gradient(r, COL_CARD_SEL, COL_CARD_BOT);
        draw_border(batch, r, accent);
        batch.fill([r[0] + 1.0, r[1] + 1.0, 3.0, r[3] - 2.0], accent);
    } else {
        batch.fill_gradient(r, COL_CARD_TOP, COL_CARD_BOT);
        draw_border(batch, r, COL_BORDER);
    }
}

fn draw_bar(batch: &mut dyn DrawContext, r: [f32; 4], ratio: f32, top: u32, bot: u32) {
    batch.fill(r, 0xCC06_0911);
    let fill_w = (r[2] - 2.0) * ratio.clamp(0.0, 1.0);
    if fill_w > 0.5 {
        batch.fill_gradient([r[0] + 1.0, r[1] + 1.0, fill_w, r[3] - 2.0], top, bot);
    }
}

fn draw_sleek_btn(
    batch: &mut dyn DrawContext,
    r: [f32; 4],
    label: &str,
    accent: u32,
    hover: bool,
    active: bool,
) {
    let (top, bot, border, txt) = if !active {
        (0x9912_1622, 0x990D_1019, 0x6622_2C42, 0xFF64_748B)
    } else if hover {
        (0xEE22_3459, 0xEE18_2642, accent, 0xFFFF_FFFF)
    } else {
        (0xDD16_2138, 0xDD10_1829, 0xAA33_4A74, COL_TEXT)
    };
    batch.fill_gradient(r, top, bot);
    draw_border(batch, r, border);
    if active {
        batch.fill([r[0] + 1.0, r[1] + 1.0, 2.5, r[3] - 2.0], accent);
    }
    let tw = batch.text_width(label);
    let tx = r[0] + ((r[2] - tw) * 0.5).max(5.0);
    let ty = r[1] + (r[3] - 8.0) * 0.5;
    batch.text(label, [tx, ty], txt, true);
}

fn in_rect(m: [f32; 2], r: [f32; 4]) -> bool {
    m[0] >= r[0] && m[0] <= r[0] + r[2] && m[1] >= r[1] && m[1] <= r[1] + r[3]
}

fn make_gui_entity(kind: &str, variant: &str) -> GuiEntity {
    if variant.is_empty() {
        GuiEntity::kind(kind)
    } else {
        GuiEntity::with_data(kind, build_variant_nbt(variant))
    }
}

// === In-Game HUD + Floating 3D Health Bars + Nightfall Cinematic Overlay ===
pub fn render_hud_post(host: &dyn ClientHost, batch: &mut dyn DrawContext) {
    let [sw, sh] = batch.size();
    let cs = state().lock().unwrap().clone_for_render();

    // 1) Nightfall Cinematic Overlay (takes precedence with sleek widescreen letterbox!)
    if let Some(ref cin) = cs.cinematic
        && cs.cinematic_ticks_left > 0
    {
        render_nightfall_overlay(batch, sw, sh, cin, cs.cinematic_ticks_left, cs.cinematic_total);
        return;
    }

    // 2) Floating 3D-Projected Health Bars above hostile monsters, wild animals & captured beasts!
    if host.mod_screen().is_none() {
        render_floating_health_bars(host, batch, sw, sh, &cs.nearby_bars);
    }

    // 3) Top-Left PokeTech Active Companion Glass Card
    if host.native_corner_shown(Corner::TopLeft) && !cs.party.is_empty() {
        let idx = cs.selected_slot.min(cs.party.len() - 1);
        let b = &cs.party[idx];
        let el = b.element();
        let accent = if b.shiny { COL_GOLD } else { el.color() };
        let card = [10.0, 10.0, 212.0, 74.0];
        draw_glass_panel(batch, card, accent, Some(accent));

        // 3D Live Companion Preview Box
        let pbox = [15.0, 17.0, 48.0, 52.0];
        batch.fill_gradient(pbox, 0xCC0A_101E, 0xCC13_1E35);
        draw_border(batch, pbox, 0x8838_BDF8);
        let sp_scale = find_species(&b.kind).map_or(20.0, |s| s.gui_scale) * 0.65;
        let yaw = ((cs.tick as f32) * 1.4) % 360.0;
        let _ = batch.entity(
            &make_gui_entity(&b.kind, &b.variant),
            GuiEntityView::new(
                [pbox[0], pbox[1], pbox[0] + pbox[2], pbox[1] + pbox[3]],
                sp_scale,
                0.08,
                GuiEntityLook::Turned { yaw, pitch: 8.0 },
            ),
        );

        let tx = 69.0;
        let star = if b.shiny { "★ " } else { "" };
        let title = format!("{star}{}  Nv.{}", b.name, b.level);
        batch.text(&title, [tx, 16.0], if b.shiny { COL_GOLD } else { COL_TEXT }, true);

        // Element + Order + Active dot
        let status_txt = if b.is_fainted() {
            "DEBILITADO"
        } else if b.active {
            b.order.label()
        } else {
            "EN ESFERA"
        };
        let status_col = if b.is_fainted() {
            COL_CRIMSON
        } else if b.active {
            b.order.color()
        } else {
            COL_MUTED
        };
        batch.text(el.label(), [tx, 27.0], el.color(), true);
        batch.text(&format!("· {status_txt}"), [tx + 46.0, 27.0], status_col, true);

        // HP bar
        let hp_ratio = (b.hp / b.max_hp.max(1.0)).clamp(0.0, 1.0);
        let (hp_t, hp_b) = if hp_ratio > 0.5 {
            (0xFF4A_DE80, 0xFF16_A34A)
        } else if hp_ratio > 0.25 {
            (0xFFFA_CC15, 0xFFCA_8A04)
        } else {
            (0xFFFF_5C6C, 0xFFDC_2626)
        };
        draw_bar(batch, [tx, 38.0, 144.0, 8.0], hp_ratio, hp_t, hp_b);
        batch.text(
            &format!("HP {:.0}/{:.0}", b.hp, b.max_hp),
            [tx + 4.0, 38.0],
            0xFFFF_FFFF,
            true,
        );

        // XP bar
        let xp_ratio = (b.xp as f32 / b.xp_to_next().max(1) as f32).clamp(0.0, 1.0);
        draw_bar(batch, [tx, 49.0, 144.0, 5.0], xp_ratio, COL_CYAN, 0xFF02_84C7);

        // Special Ability CD bar [B]
        let ab_ready = cs.special_cd_pct == 0;
        let ab_ratio = 1.0 - f32::from(cs.special_cd_pct) / 100.0;
        draw_bar(
            batch,
            [tx, 57.0, 144.0, 9.0],
            ab_ratio,
            if ab_ready { COL_GOLD } else { COL_VIOLET },
            if ab_ready { 0xFFD9_7706 } else { 0xFF6D_28D9 },
        );
        let ab_label = if ab_ready {
            format!("✦ [B] {}", b.ability().name())
        } else {
            format!("⏳ [B] {}%", 100 - cs.special_cd_pct)
        };
        batch.text(&ab_label, [tx + 3.0, 57.5], 0xFFFF_FFFF, true);

        // Sleek Keybind Strip below card
        batch.fill([10.0, 86.0, 212.0, 13.0], 0xCC0A_0F1C);
        draw_border(batch, [10.0, 86.0, 212.0, 13.0], 0x6638_BDF8);
        batch.text("[R]Menú [G]Sacar [V]Atq [M]Montar [X]Sig", [14.0, 88.5], COL_MUTED, false);

        // Party mini-dots (slots 1..6)
        for i in 0..cs.party.len() {
            let dot_x = 12.0 + (i as f32) * 14.0;
            let col = if cs.party[i].is_fainted() {
                COL_CRIMSON
            } else if i == idx {
                COL_GOLD
            } else if cs.party[i].active {
                COL_EMERALD
            } else {
                0xFF47_5569
            };
            batch.fill([dot_x, 102.0, 10.0, 4.0], col);
        }
    }

    // 4) Top-Right Trainer Buffs, Bestiary & Multiplayer Status Pill (matches PokeTech theme!)
    if host.native_corner_shown(Corner::TopRight) {
        let badges = cs.buffs.summary_badges();
        let bw = 164.0;
        let bx = sw - bw - 10.0;
        let bh = if badges.is_empty() { 26.0 } else { 42.0 };
        draw_glass_panel(batch, [bx, 10.0, bw, bh], COL_BORDER, Some(COL_CYAN));
        batch.text(
            &format!("◆ POKETECH  📖 {}/{}", cs.caught.len(), SPECIES.len()),
            [bx + 7.0, 16.0],
            COL_CYAN,
            true,
        );
        if !badges.is_empty() {
            let line = badges.into_iter().take(3).collect::<Vec<_>>().join(" ");
            batch.text(&line, [bx + 7.0, 29.0], COL_GOLD, true);
        }

        let mut ny = 10.0 + bh + 5.0;
        if !cs.duel_status.is_empty() {
            draw_glass_panel(batch, [bx, ny, bw, 18.0], COL_CRIMSON, None);
            batch.text(&cs.duel_status, [bx + 6.0, ny + 5.0], COL_CRIMSON, true);
            ny += 22.0;
        }
        if !cs.incoming_trade.is_empty() || !cs.incoming_duel.is_empty() {
            draw_glass_panel(batch, [bx, ny, bw, 18.0], COL_GOLD, None);
            let msg = if !cs.incoming_duel.is_empty() {
                format!("⚔ Reto de {} · [R]", cs.incoming_duel)
            } else {
                "⇄ Oferta de Trade · [R]".to_owned()
            };
            batch.text(&msg, [bx + 6.0, ny + 5.0], COL_GOLD, true);
        }
    }

    // 5) Mount Telemetry Bar above Vanilla Hotbar when riding!
    if let Some(rslot) = cs.riding_slot
        && let Some(b) = cs.party.get(usize::from(rslot))
    {
        let mw = 250.0;
        let mx = (sw - mw) * 0.5;
        let my = sh - 66.0;
        let col = if b.mount_kind() == crate::species::MountKind::Flying {
            COL_CYAN
        } else {
            COL_EMERALD
        };
        draw_glass_panel(batch, [mx, my, mw, 22.0], col, Some(col));
        let txt = match b.mount_kind() {
            crate::species::MountKind::Flying => {
                format!("✈ VOLANDO EN {} · [ESPACIO]↑ [SHIFT]↓ [M] Bajar", b.name)
            }
            crate::species::MountKind::Aquatic => {
                format!("🌊 NADANDO EN {} · [CTRL] Turbo · [M] Bajar", b.name)
            }
            _ => format!("⚡ MONTANDO A {} · [CTRL] Turbo · [M] Bajar", b.name),
        };
        let tw = batch.text_width(&txt);
        batch.text(&txt, [mx + (mw - tw) * 0.5, my + 8.0], COL_TEXT, true);
    }

    // 6) Top-Center Animated Toast Notification Banner
    if let Some(ref t) = cs.toast {
        let tw_max = batch.text_width(&t.title).max(batch.text_width(&t.subtitle)) + 28.0;
        let w = tw_max.clamp(190.0, 340.0);
        let x = (sw - w) * 0.5;
        draw_glass_panel(batch, [x, 12.0, w, 34.0], t.color, Some(t.color));
        let tx1 = x + (w - batch.text_width(&t.title)) * 0.5;
        let tx2 = x + (w - batch.text_width(&t.subtitle)) * 0.5;
        batch.text(&t.title, [tx1, 18.0], t.color, true);
        batch.text(&t.subtitle, [tx2, 30.0], COL_TEXT, true);
    }
}

fn render_floating_health_bars(
    host: &dyn ClientHost,
    batch: &mut dyn DrawContext,
    sw: f32,
    sh: f32,
    bars: &[NearbyBarInfo],
) {
    for bar in bars {
        let Some(ndc) = host.project(bar.pos) else {
            continue;
        };
        // Reject behind-camera or offscreen projections
        if ndc[2] <= 0.0 || ndc[0].abs() > 1.05 || ndc[1].abs() > 1.05 {
            continue;
        }
        let sx = (ndc[0] + 1.0) * 0.5 * sw;
        let sy = (1.0 - ndc[1]) * 0.5 * sh;

        let (accent, hp_top, hp_bot) = match bar.relation {
            BarRelation::OwnBeast => (COL_EMERALD, 0xFF4A_DE80, 0xFF15_803D),
            BarRelation::AllyBeast => (COL_CYAN, 0xFF38_BDF8, 0xFF03_69A1),
            BarRelation::WildHostile => (COL_CRIMSON, 0xFFFF_5C6C, 0xFFB9_1C1C),
            BarRelation::WildAnimal => (0xFF2D_D4BF, 0xFF2D_D4BF, 0xFF0F_766E),
        };

        let star = if bar.shiny { "★ " } else { "" };
        let header = if bar.catch_pct > 0 {
            format!("{star}{} Nv.{} · {}%", bar.name, bar.level, bar.catch_pct)
        } else {
            format!("{star}{} Nv.{}", bar.name, bar.level)
        };
        let w = (batch.text_width(&header) + 18.0).clamp(84.0, 158.0);
        let h = 22.0;
        let x = sx - w * 0.5;
        let y = sy - h;

        // Ability telegraph warning above wild monster!
        if !bar.alert.is_empty() {
            let aw = batch.text_width(&bar.alert) + 10.0;
            batch.fill([sx - aw * 0.5, y - 13.0, aw, 12.0], 0xDD7F_1D1D);
            draw_border(batch, [sx - aw * 0.5, y - 13.0, aw, 12.0], COL_GOLD);
            batch.text(&bar.alert, [sx - aw * 0.5 + 5.0, y - 11.0], COL_GOLD, true);
        }

        batch.fill_gradient([x, y, w, h], 0xD80A_101E, 0xD812_1A2E);
        draw_border(batch, [x, y, w, h], accent);
        // Elemental pip
        batch.fill([x + 3.0, y + 4.0, 3.0, 6.0], bar.element.color());
        batch.text(&header, [x + 8.0, y + 3.0], if bar.shiny { COL_GOLD } else { COL_TEXT }, true);

        let ratio = (bar.hp / bar.max_hp.max(1.0)).clamp(0.0, 1.0);
        draw_bar(batch, [x + 3.0, y + 13.0, w - 6.0, 6.0], ratio, hp_top, hp_bot);
        let hp_txt = format!("{:.0}/{:.0}", bar.hp, bar.max_hp);
        let htw = batch.text_width(&hp_txt);
        batch.text(&hp_txt, [x + (w - htw) * 0.5, y + 12.5], 0xFFFF_FFFF, false);
    }
}

fn render_nightfall_overlay(
    batch: &mut dyn DrawContext,
    sw: f32,
    sh: f32,
    cin: &NightfallPacket,
    left: u16,
    total: u16,
) {
    let prog = 1.0 - (f32::from(left) / f32::from(total.max(1)));
    let bar_h = (sh * 0.14).clamp(36.0, 62.0);
    // Sleek cinema letterbox bars!
    batch.fill([0.0, 0.0, sw, bar_h], 0xEE05_070F);
    batch.fill([0.0, bar_h - 2.0, sw, 2.0], COL_VIOLET);
    batch.fill([0.0, sh - bar_h - 24.0, sw, bar_h + 24.0], 0xEE05_070F);
    batch.fill([0.0, sh - bar_h - 24.0, sw, 2.0], COL_CRIMSON);

    let title = "☾  CAE LA NOCHE — COMPAÑEROS DESPLEGADOS EN DEFENSA  ☾";
    let tw = batch.text_width(title);
    batch.text(title, [(sw - tw) * 0.5, bar_h * 0.38], COL_GOLD, true);

    // Side-by-side 3D portraits of every connected player + the beast they summoned!
    let count = cin.players.len().min(4);
    if count > 0 {
        let card_w = 136.0;
        let gap = 12.0;
        let total_w = (count as f32) * card_w + ((count - 1) as f32) * gap;
        let start_x = (sw - total_w) * 0.5;
        let cy = sh - bar_h - 18.0;
        let ch = bar_h + 12.0;

        for (i, p) in cin.players.iter().take(count).enumerate() {
            let cx = start_x + (i as f32) * (card_w + gap);
            draw_glass_panel(batch, [cx, cy, card_w, ch], COL_CYAN, Some(COL_GOLD));
            let sp_sc = find_species(&p.lead_kind).map_or(18.0, |s| s.gui_scale) * 0.58;
            let _ = batch.entity(
                &GuiEntity::kind(&p.lead_kind),
                GuiEntityView::new(
                    [cx + 4.0, cy + 5.0, cx + 44.0, cy + ch - 4.0],
                    sp_sc,
                    0.08,
                    GuiEntityLook::Turned {
                        yaw: prog * 90.0 - 25.0,
                        pitch: 6.0,
                    },
                ),
            );
            batch.text(&p.name, [cx + 48.0, cy + 9.0], COL_CYAN, true);
            let star = if p.lead_shiny { "★ " } else { "" };
            batch.text(
                &format!("{star}{}", p.lead_name),
                [cx + 48.0, cy + 21.0],
                if p.lead_shiny { COL_GOLD } else { COL_TEXT },
                true,
            );
            batch.text(
                &format!("Nv.{} · 🛡 DEFENDER", p.lead_level),
                [cx + 48.0, cy + 33.0],
                COL_EMERALD,
                true,
            );
        }
    }
}

// === Main 4-Tab PokeTech Screen (`SCREEN_MAIN`) & Dedicated Healing Machine Screen (`SCREEN_HEAL`) ===
struct Layout {
    px: f32,
    py: f32,
    pw: f32,
    ph: f32,
}

fn main_layout(sw: f32, sh: f32) -> Layout {
    let pw = (sw - 28.0).min(488.0);
    let ph = (sh - 24.0).min(296.0);
    Layout {
        px: (sw - pw) * 0.5,
        py: (sh - ph) * 0.5,
        pw,
        ph,
    }
}

pub fn render_screen_post(host: &dyn ClientHost, batch: &mut dyn DrawContext, mouse: [f32; 2]) {
    let [sw, sh] = batch.size();
    let (mode, cs) = {
        let mut st = state().lock().unwrap();
        st.last_screen_size = [sw, sh];
        (st.screen_mode, st.clone_for_render())
    };

    if mode == ScreenMode::HealingMachine {
        render_heal_machine_screen(batch, sw, sh, mouse, &cs);
        return;
    }

    // Dimmed modern vignette backdrop
    batch.fill_gradient([0.0, 0.0, sw, sh], 0xB804_0710, 0xCC09_0E1D);

    let l = main_layout(sw, sh);
    draw_glass_panel(batch, [l.px, l.py, l.pw, l.ph], COL_CYAN, Some(COL_CYAN));

    // Top Header Bar
    batch.fill([l.px + 1.0, l.py + 3.0, l.pw - 2.0, 26.0], 0xDD0B_1224);
    batch.text("♦ POKETECH OS v2.0", [l.px + 10.0, l.py + 11.0], COL_CYAN, true);

    // 4 Sleek Navigation Tabs (exact widths shared with click handler!)
    let tabs = [
        (MainTab::Team, format!("EQUIPO ({}/6)", cs.party.len()), COL_EMERALD, 86.0_f32),
        (MainTab::PcBox, format!("CAJA PC ({}/{})", cs.pc.len(), MAX_PC), COL_CYAN, 90.0_f32),
        (MainTab::Bestiary, format!("BESTIARIO {}/{}", cs.caught.len(), SPECIES.len()), COL_GOLD, 98.0_f32),
        (MainTab::Guide, "? GUÍA".to_owned(), COL_VIOLET, 52.0_f32),
    ];
    let mut tx = l.px + 124.0;
    for (t, lbl, ac, tw) in &tabs {
        let tr = [tx, l.py + 5.0, *tw, 20.0];
        let active = cs.tab == *t;
        draw_sleek_btn(batch, tr, lbl, *ac, active || in_rect(mouse, tr), true);
        tx += *tw + 4.0;
    }

    // Close button [X]
    let close_r = [l.px + l.pw - 26.0, l.py + 5.0, 20.0, 20.0];
    draw_sleek_btn(batch, close_r, "×", COL_CRIMSON, in_rect(mouse, close_r), true);

    let body_y = l.py + 34.0;
    let body_h = l.ph - 42.0;

    match cs.tab {
        MainTab::Team => render_tab_team(batch, &l, body_y, body_h, mouse, &cs),
        MainTab::PcBox => render_tab_pc(batch, &l, body_y, body_h, mouse, &cs),
        MainTab::Bestiary => render_tab_bestiary(batch, &l, body_y, body_h, mouse, &cs),
        MainTab::Guide => render_tab_guide(batch, &l, body_y, body_h),
    }
    let _ = host;
}

fn render_tab_team(
    batch: &mut dyn DrawContext,
    l: &Layout,
    by: f32,
    bh: f32,
    mouse: [f32; 2],
    cs: &ClientStateRender,
) {
    // Left side: 2x3 party slots
    let left_w = 210.0;
    let card_w = 98.0;
    let card_h = 76.0;
    for slot in 0..MAX_PARTY {
        let col = (slot % 2) as f32;
        let row = (slot / 2) as f32;
        let r = [l.px + 10.0 + col * (card_w + 6.0), by + 4.0 + row * (card_h + 6.0), card_w, card_h];
        let sel = slot == cs.selected_slot;
        if let Some(b) = cs.party.get(slot) {
            let ac = if b.shiny { COL_GOLD } else { b.element().color() };
            draw_card(batch, r, sel, ac);
            let sp_sc = find_species(&b.kind).map_or(18.0, |s| s.gui_scale) * 0.56;
            let _ = batch.entity(
                &make_gui_entity(&b.kind, &b.variant),
                GuiEntityView::new(
                    [r[0] + 4.0, r[1] + 6.0, r[0] + 42.0, r[1] + 54.0],
                    sp_sc,
                    0.06,
                    GuiEntityLook::Turned {
                        yaw: ((cs.tick as f32) * 1.1 + (slot as f32) * 45.0) % 360.0,
                        pitch: 6.0,
                    },
                ),
            );
            let star = if b.shiny { "★" } else { "" };
            batch.text(&format!("{star}{}", trunc(&b.name, 9)), [r[0] + 44.0, r[1] + 8.0], if b.shiny { COL_GOLD } else { COL_TEXT }, true);
            batch.text(&format!("Nv.{}", b.level), [r[0] + 44.0, r[1] + 20.0], COL_CYAN, true);
            let st_txt = if b.is_fainted() {
                "KO"
            } else if b.active {
                "ACTIVO"
            } else {
                "LISTO"
            };
            let st_col = if b.is_fainted() {
                COL_CRIMSON
            } else if b.active {
                COL_EMERALD
            } else {
                COL_MUTED
            };
            batch.text(st_txt, [r[0] + 44.0, r[1] + 32.0], st_col, true);
            draw_bar(
                batch,
                [r[0] + 6.0, r[1] + 60.0, r[2] - 12.0, 8.0],
                b.hp / b.max_hp.max(1.0),
                if b.is_fainted() { COL_CRIMSON } else { COL_EMERALD },
                0xFF15_803D,
            );
        } else {
            draw_card(batch, r, false, COL_BORDER);
            batch.text("— Vacío —", [r[0] + 24.0, r[1] + 33.0], 0xFF47_5569, false);
        }
    }

    // Right side: Detailed 3D Inspector + Controls + Co-op Trade/Duel
    let rx = l.px + left_w + 14.0;
    let rw = l.pw - left_w - 24.0;
    let rbox = [rx, by + 4.0, rw, bh - 8.0];
    draw_glass_panel(batch, rbox, COL_BORDER, None);

    if let Some(b) = cs.party.get(cs.selected_slot) {
        let el = b.element();
        let ac = if b.shiny { COL_GOLD } else { el.color() };

        // 3D Interactive Entity Showcase (follows mouse cursor!)
        let view_r = [rx + 8.0, by + 12.0, 96.0, 108.0];
        batch.fill_gradient(view_r, 0xEE08_0D1A, 0xEE13_1E36);
        draw_border(batch, view_r, ac);
        let sp_sc = find_species(&b.kind).map_or(24.0, |s| s.gui_scale) * 1.05;
        let _ = batch.entity(
            &make_gui_entity(&b.kind, &b.variant),
            GuiEntityView::new(
                [view_r[0], view_r[1], view_r[0] + view_r[2], view_r[1] + view_r[3]],
                sp_sc,
                0.08,
                GuiEntityLook::At(mouse),
            ),
        );

        // Info Column
        let ix = rx + 112.0;
        let star = if b.shiny { "★ SHINY " } else { "" };
        batch.text(&format!("{star}{}", b.name), [ix, by + 14.0], ac, true);
        batch.text(
            &format!("Nv.{} {} · {}", b.level, b.rank_badge(), el.label()),
            [ix, by + 26.0],
            COL_TEXT,
            true,
        );
        batch.text(&format!("Nat: {}", b.nature.label()), [ix, by + 38.0], COL_MUTED, false);
        batch.text(
            &format!("HP {:.0}/{:.0}  ATQ {:.1}", b.hp, b.max_hp, b.atk),
            [ix, by + 50.0],
            COL_EMERALD,
            true,
        );
        batch.text(&format!("Hab [B]: {}", b.ability().name()), [ix, by + 62.0], COL_GOLD, true);
        batch.text(&format!("Montura: {}", b.mount_kind().label()), [ix, by + 74.0], COL_CYAN, false);

        // Nickname editor box OR Rename button
        let nick_r = [ix, by + 88.0, rw - 120.0, 18.0];
        if cs.editing_name {
            batch.fill(nick_r, 0xFF0A_1224);
            draw_border(batch, nick_r, COL_GOLD);
            batch.text(&format!("{}_", cs.name_buf), [nick_r[0] + 5.0, nick_r[1] + 5.0], COL_GOLD, true);
        } else {
            draw_sleek_btn(batch, nick_r, "✎ Cambiar Apodo", COL_CYAN, in_rect(mouse, nick_r), true);
        }

        // Reorder ▲ ▼ buttons
        let up_r = [ix, by + 109.0, 62.0, 16.0];
        let dn_r = [ix + 66.0, by + 109.0, 62.0, 16.0];
        draw_sleek_btn(batch, up_r, "▲ Subir", COL_BORDER, in_rect(mouse, up_r), cs.selected_slot > 0);
        draw_sleek_btn(batch, dn_r, "▼ Bajar", COL_BORDER, in_rect(mouse, dn_r), cs.selected_slot + 1 < cs.party.len());

        // Main Action Buttons Row 1: Deploy + Mount
        let btn_w = (rw - 22.0) * 0.5;
        let b_dep = [rx + 8.0, by + 132.0, btn_w, 22.0];
        let b_mnt = [rx + 14.0 + btn_w, by + 132.0, btn_w, 22.0];
        draw_sleek_btn(
            batch,
            b_dep,
            if b.active { "Guardar [G]" } else { "Sacar [G]" },
            if b.active { COL_GOLD } else { COL_EMERALD },
            in_rect(mouse, b_dep),
            !b.is_fainted(),
        );
        draw_sleek_btn(batch, b_mnt, "Montar / Volar [M]", COL_CYAN, in_rect(mouse, b_mnt), !b.is_fainted());

        // Row 2: Orders (Atacar, Defender, Quieto)
        let ow = (rw - 26.0) / 3.0;
        let b_atk = [rx + 8.0, by + 158.0, ow, 20.0];
        let b_def = [rx + 13.0 + ow, by + 158.0, ow, 20.0];
        let b_sty = [rx + 18.0 + ow * 2.0, by + 158.0, ow, 20.0];
        draw_sleek_btn(batch, b_atk, "⚔ Atacar", COL_CRIMSON, b.order == BeastOrder::Attack || in_rect(mouse, b_atk), true);
        draw_sleek_btn(batch, b_def, "🛡 Defender", COL_CYAN, b.order == BeastOrder::Defend || in_rect(mouse, b_def), true);
        draw_sleek_btn(batch, b_sty, "✋ Quieto", COL_GOLD, b.order == BeastOrder::Stay || in_rect(mouse, b_sty), true);

        // Row 3: Move to PC + Release
        let b_pc = [rx + 8.0, by + 182.0, btn_w, 20.0];
        let b_rel = [rx + 14.0 + btn_w, by + 182.0, btn_w, 20.0];
        draw_sleek_btn(batch, b_pc, "💻 Enviar a PC", COL_CYAN, in_rect(mouse, b_pc), cs.pc.len() < MAX_PC);
        draw_sleek_btn(batch, b_rel, "✕ Liberar", COL_CRIMSON, in_rect(mouse, b_rel), true);

        // Row 4: Multiplayer Co-op Trade & 1v1 Duel bar!
        let my = by + 208.0;
        if !cs.incoming_trade.is_empty() {
            let b_acc = [rx + 8.0, my, btn_w, 20.0];
            let b_dec = [rx + 14.0 + btn_w, my, btn_w, 20.0];
            draw_sleek_btn(batch, b_acc, "✓ Aceptar Trade", COL_EMERALD, in_rect(mouse, b_acc), true);
            draw_sleek_btn(batch, b_dec, "✕ Rechazar", COL_CRIMSON, in_rect(mouse, b_dec), true);
        } else if !cs.incoming_duel.is_empty() {
            let b_acc = [rx + 8.0, my, btn_w, 20.0];
            let b_dec = [rx + 14.0 + btn_w, my, btn_w, 20.0];
            draw_sleek_btn(batch, b_acc, "⚔ Aceptar Duelo", COL_GOLD, in_rect(mouse, b_acc), true);
            draw_sleek_btn(batch, b_dec, "✕ Rechazar", COL_CRIMSON, in_rect(mouse, b_dec), true);
        } else if let Some(peer) = cs.peers.first() {
            let b_tr = [rx + 8.0, my, btn_w, 20.0];
            let b_du = [rx + 14.0 + btn_w, my, btn_w, 20.0];
            draw_sleek_btn(batch, b_tr, &format!("⇄ Trade: {}", trunc(peer, 8)), COL_CYAN, in_rect(mouse, b_tr), true);
            draw_sleek_btn(batch, b_du, &format!("⚔ Duelo: {}", trunc(peer, 8)), COL_VIOLET, in_rect(mouse, b_du), true);
        } else {
            batch.text("💚 Curación exclusiva en Máquina de Curación", [rx + 10.0, my + 6.0], COL_MUTED, false);
        }
    } else {
        batch.text("¡Lanza una Esfera a un animal o monstruo!", [rx + 26.0, by + 95.0], COL_CYAN, true);
        batch.text("Debilítalos con el Látigo de Domador para", [rx + 26.0, by + 112.0], COL_MUTED, false);
        batch.text("subir al máximo la probabilidad de captura.", [rx + 26.0, by + 124.0], COL_MUTED, false);
    }
}

fn render_tab_pc(
    batch: &mut dyn DrawContext,
    l: &Layout,
    by: f32,
    bh: f32,
    mouse: [f32; 2],
    cs: &ClientStateRender,
) {
    let per_page = 12usize;
    let start = cs.pc_page * per_page;
    batch.text(
        &format!("CAJA PC · Página {}/3 · Haz clic en un compañero para pasarlo al Equipo (no se cura en PC)", cs.pc_page + 1),
        [l.px + 14.0, by + 4.0],
        COL_CYAN,
        true,
    );

    let cw = 112.0;
    let ch = 66.0;
    for i in 0..per_page {
        let col = (i % 4) as f32;
        let row = (i / 4) as f32;
        let r = [l.px + 12.0 + col * (cw + 6.0), by + 20.0 + row * (ch + 6.0), cw, ch];
        let idx = start + i;
        if let Some(b) = cs.pc.get(idx) {
            let ac = if b.shiny { COL_GOLD } else { b.element().color() };
            draw_card(batch, r, in_rect(mouse, r), ac);
            let sp_sc = find_species(&b.kind).map_or(16.0, |s| s.gui_scale) * 0.5;
            let _ = batch.entity(
                &make_gui_entity(&b.kind, &b.variant),
                GuiEntityView::new(
                    [r[0] + 4.0, r[1] + 6.0, r[0] + 40.0, r[1] + 54.0],
                    sp_sc,
                    0.08,
                    GuiEntityLook::Turned { yaw: 25.0, pitch: 8.0 },
                ),
            );
            batch.text(trunc(&b.name, 10), [r[0] + 44.0, r[1] + 10.0], if b.shiny { COL_GOLD } else { COL_TEXT }, true);
            batch.text(&format!("Nv.{} {}", b.level, b.element().label()), [r[0] + 44.0, r[1] + 24.0], COL_CYAN, false);
            batch.text(&format!("HP {:.0}/{:.0}", b.hp, b.max_hp), [r[0] + 44.0, r[1] + 38.0], COL_MUTED, false);
            batch.text("→ Al Equipo", [r[0] + 44.0, r[1] + 51.0], COL_EMERALD, true);
        } else {
            draw_card(batch, r, false, 0x552D_4066);
            batch.text("Vacío", [r[0] + 42.0, r[1] + 28.0], 0xFF33_4155, false);
        }
    }

    let py = by + bh - 22.0;
    let prev_r = [l.px + 12.0, py, 86.0, 18.0];
    let next_r = [l.px + l.pw - 98.0, py, 86.0, 18.0];
    draw_sleek_btn(batch, prev_r, "◀ Anterior", COL_CYAN, in_rect(mouse, prev_r), cs.pc_page > 0);
    draw_sleek_btn(batch, next_r, "Siguiente ▶", COL_CYAN, in_rect(mouse, next_r), cs.pc_page < 2);
}

fn render_tab_bestiary(
    batch: &mut dyn DrawContext,
    l: &Layout,
    by: f32,
    bh: f32,
    mouse: [f32; 2],
    cs: &ClientStateRender,
) {
    let per_page = 12usize;
    let total_pages = SPECIES.len().div_ceil(per_page);
    let page = cs.bestiary_page.min(total_pages.saturating_sub(1));
    let start = page * per_page;

    batch.text(
        &format!(
            "BESTIARIO 3D · Descubiertos: {}/{} · Página {}/{}",
            cs.caught.len(),
            SPECIES.len(),
            page + 1,
            total_pages
        ),
        [l.px + 14.0, by + 4.0],
        COL_GOLD,
        true,
    );

    let cw = 112.0;
    let ch = 66.0;
    for i in 0..per_page {
        let Some(sp) = SPECIES.get(start + i) else { break };
        let col = (i % 4) as f32;
        let row = (i / 4) as f32;
        let r = [l.px + 12.0 + col * (cw + 6.0), by + 20.0 + row * (ch + 6.0), cw, ch];
        let caught = cs.caught.contains(sp.id);
        let ac = if caught { sp.element.color() } else { 0x6647_5569 };
        draw_card(batch, r, caught, ac);

        let _ = batch.entity(
            &GuiEntity::kind(sp.id),
            GuiEntityView::new(
                [r[0] + 4.0, r[1] + 6.0, r[0] + 40.0, r[1] + 56.0],
                sp.gui_scale * 0.52,
                0.08,
                GuiEntityLook::Turned {
                    yaw: ((cs.tick as f32) * 1.2 + (i as f32) * 30.0) % 360.0,
                    pitch: 6.0,
                },
            ),
        );
        let badge = if sp.is_custom { "★" } else { "" };
        batch.text(&format!("{badge}{}", trunc(sp.name, 10)), [r[0] + 43.0, r[1] + 8.0], if caught { COL_TEXT } else { COL_MUTED }, true);
        batch.text(sp.element.label(), [r[0] + 43.0, r[1] + 20.0], sp.element.color(), false);
        batch.text(sp.mount.label(), [r[0] + 43.0, r[1] + 31.0], COL_CYAN, false);
        batch.text(trunc(sp.ability.name(), 11), [r[0] + 43.0, r[1] + 42.0], COL_GOLD, false);
        batch.text(
            if caught { "✓ ATRAPADO" } else { "○ Salvaje" },
            [r[0] + 43.0, r[1] + 53.0],
            if caught { COL_EMERALD } else { 0xFF64_748B },
            true,
        );
    }

    let py = by + bh - 22.0;
    let prev_r = [l.px + 12.0, py, 86.0, 18.0];
    let next_r = [l.px + l.pw - 98.0, py, 86.0, 18.0];
    draw_sleek_btn(batch, prev_r, "◀ Anterior", COL_GOLD, in_rect(mouse, prev_r), page > 0);
    draw_sleek_btn(batch, next_r, "Siguiente ▶", COL_GOLD, in_rect(mouse, next_r), page + 1 < total_pages);
}

fn render_tab_guide(batch: &mut dyn DrawContext, l: &Layout, by: f32, bh: f32) {
    let cw = (l.pw - 36.0) / 3.0;
    let ch = bh - 12.0;
    let cols = [
        (
            "CONTROLES Y MONTURAS",
            COL_CYAN,
            &[
                "[R] Abrir menú PokeTech",
                "[G] Sacar / Guardar bestia",
                "[V] Ordenar atacar objetivo",
                "[B] Usar Habilidad Especial",
                "[M] Montar / Volar bestia",
                "[X] Cambiar compañero rápido",
                "Voladoras: ESPACIO sube,",
                "SHIFT baja, CTRL turbo!",
                "Al caer la noche: cinemática",
                "y despliegue automático.",
            ][..],
        ),
        (
            "CAPTURA Y CURACIÓN",
            COL_EMERALD,
            &[
                "Lanza Esferas (clic der.)",
                "Debilita mobs con el Látigo",
                "de Domador (deja en 1 HP).",
                "Esfera Oscura: x2.2 a mobs",
                "hostiles y de noche.",
                "Master Esfera: 100% siempre.",
                "CURACIÓN ÚNICA: haz clic",
                "derecho en una Máquina de",
                "Curación (solo equipo 1-6,",
                "nunca la Caja PC).",
            ][..],
        ),
        (
            "ARMAS Y ROPA ENTRENADOR",
            COL_GOLD,
            &[
                "Espada Alfa: marca enemigo",
                "(+25% daño de tus bestias).",
                "Báculo Astral: rayo + baja",
                "35% cooldown de habilidad.",
                "Set Entrenador Élite:",
                "+15% Cap, +20% HP/Vel/XP.",
                "Set Campeón Alfa:",
                "+35% ATQ/HP/Vel/XP + Aura.",
                "76 especies (14 nuevas 3D):",
                "Jirafa, León, Tiburón, Draco...",
            ][..],
        ),
    ];

    for (i, (title, ac, lines)) in cols.iter().enumerate() {
        let rx = l.px + 12.0 + (i as f32) * (cw + 6.0);
        draw_glass_panel(batch, [rx, by + 6.0, cw, ch], *ac, Some(*ac));
        batch.text(title, [rx + 8.0, by + 14.0], *ac, true);
        for (li, line) in lines.iter().enumerate() {
            batch.text(line, [rx + 8.0, by + 32.0 + (li as f32) * 18.0], COL_TEXT, false);
        }
    }
}

// === Dedicated Pokémon-Style Healing Machine Screen (`SCREEN_HEAL`) ===
fn render_heal_machine_screen(
    batch: &mut dyn DrawContext,
    sw: f32,
    sh: f32,
    mouse: [f32; 2],
    cs: &ClientStateRender,
) {
    batch.fill_gradient([0.0, 0.0, sw, sh], 0xBE04_0914, 0xD208_1222);
    let pw = (sw - 40.0).min(420.0);
    let ph = (sh - 32.0).min(246.0);
    let px = (sw - pw) * 0.5;
    let py = (sh - ph) * 0.5;

    let healing = cs.heal_progress > 0 && cs.heal_progress < 100;
    let accent = if cs.heal_progress >= 100 {
        COL_EMERALD
    } else if healing {
        COL_GOLD
    } else {
        COL_CYAN
    };
    draw_glass_panel(batch, [px, py, pw, ph], accent, Some(COL_CRIMSON));

    batch.text("✚  MÁQUINA DE CURACIÓN POKETECH", [px + 14.0, py + 11.0], COL_CRIMSON, true);
    batch.text("Solo equipo principal (1-6) · Caja PC no incluida", [px + 14.0, py + 23.0], COL_MUTED, false);

    let close_r = [px + pw - 26.0, py + 6.0, 20.0, 18.0];
    draw_sleek_btn(batch, close_r, "✕", COL_CRIMSON, in_rect(mouse, close_r), true);

    // 6 Glowing 3D Healing Pods (3x2 grid)
    let cw = 124.0;
    let ch = 72.0;
    for slot in 0..MAX_PARTY {
        let col = (slot % 3) as f32;
        let row = (slot / 3) as f32;
        let r = [px + 14.0 + col * (cw + 10.0), py + 38.0 + row * (ch + 8.0), cw, ch];
        if let Some(b) = cs.party.get(slot) {
            let pod_col = if cs.heal_progress >= 100 {
                COL_EMERALD
            } else if healing {
                COL_GOLD
            } else if b.hp < b.max_hp - 0.5 {
                COL_CRIMSON
            } else {
                COL_CYAN
            };
            draw_card(batch, r, healing || cs.heal_progress >= 100, pod_col);
            let sp_sc = find_species(&b.kind).map_or(18.0, |s| s.gui_scale) * 0.56;
            let _ = batch.entity(
                &make_gui_entity(&b.kind, &b.variant),
                GuiEntityView::new(
                    [r[0] + 4.0, r[1] + 6.0, r[0] + 46.0, r[1] + 54.0],
                    sp_sc,
                    0.08,
                    GuiEntityLook::Turned {
                        yaw: ((cs.tick as f32) * if healing { 5.0 } else { 1.2 }) % 360.0,
                        pitch: 6.0,
                    },
                ),
            );
            batch.text(trunc(&b.name, 10), [r[0] + 48.0, r[1] + 10.0], COL_TEXT, true);
            batch.text(&format!("Nv.{}", b.level), [r[0] + 48.0, r[1] + 22.0], COL_CYAN, false);

            // Visual smoothly filling HP bar during healing!
            let base_r = (b.hp / b.max_hp.max(1.0)).clamp(0.0, 1.0);
            let prog = f32::from(cs.heal_progress) / 100.0;
            let shown_r = base_r + (1.0 - base_r) * prog;
            draw_bar(batch, [r[0] + 8.0, r[1] + 58.0, r[2] - 16.0, 8.0], shown_r, COL_EMERALD, 0xFF15_803D);
            batch.text(
                if cs.heal_progress >= 100 {
                    "✓ 100%"
                } else if healing {
                    "Curando..."
                } else if b.is_fainted() {
                    "DEBILITADO"
                } else {
                    "Listo"
                },
                [r[0] + 48.0, r[1] + 36.0],
                pod_col,
                true,
            );
        } else {
            draw_card(batch, r, false, 0x442D_4066);
            batch.text("Cápsula vacía", [r[0] + 26.0, r[1] + 32.0], 0xFF33_4155, false);
        }
    }

    // Bottom Progress + Start Button
    let by = py + ph - 36.0;
    if healing {
        draw_bar(batch, [px + 14.0, by, pw - 28.0, 22.0], f32::from(cs.heal_progress) / 100.0, COL_GOLD, COL_EMERALD);
        let msg = format!("✚ CURANDO EQUIPO PRINCIPAL... {}%", cs.heal_progress);
        let tw = batch.text_width(&msg);
        batch.text(&msg, [px + (pw - tw) * 0.5, by + 7.0], 0xFFFF_FFFF, true);
    } else {
        let start_r = [px + 80.0, by, pw - 160.0, 24.0];
        let lbl = if cs.heal_progress >= 100 {
            "✓ ¡EQUIPO CURADO AL 100%!"
        } else {
            "▶ INICIAR CURACIÓN DEL EQUIPO"
        };
        draw_sleek_btn(
            batch,
            start_r,
            lbl,
            COL_EMERALD,
            in_rect(mouse, start_r),
            !cs.party.is_empty() && cs.heal_progress < 100,
        );
    }
}

// === Mouse & Keyboard Input on Custom Screens ===
pub fn on_screen_mouse_pressed(mouse: [f32; 2], button: i32) -> bool {
    if button != 0 {
        return false;
    }
    let mut cs = state().lock().unwrap();
    let [sw, sh] = cs.last_screen_size;

    if cs.screen_mode == ScreenMode::HealingMachine {
        let pw = (sw - 40.0).min(420.0);
        let ph = (sh - 32.0).min(246.0);
        let px = (sw - pw) * 0.5;
        let py = (sh - ph) * 0.5;
        let close_r = [px + pw - 26.0, py + 6.0, 20.0, 18.0];
        let start_r = [px + 80.0, py + ph - 36.0, pw - 160.0, 24.0];
        if in_rect(mouse, close_r) {
            cs.close_screen_queued = true;
            return true;
        }
        if in_rect(mouse, start_r) && !cs.party.is_empty() && cs.heal_progress == 0 {
            cs.queued_c2s.push(vec![OP_HEAL_MACHINE_START]);
            return true;
        }
        return true;
    }

    let l = main_layout(sw, sh);

    // Close button
    let close_r = [l.px + l.pw - 26.0, l.py + 5.0, 20.0, 20.0];
    if in_rect(mouse, close_r) {
        cs.editing_name = false;
        cs.close_screen_queued = true;
        return true;
    }

    // Tabs hit-testing (exact widths matching render_screen_post!)
    let tab_specs = [
        (MainTab::Team, 86.0),
        (MainTab::PcBox, 90.0),
        (MainTab::Bestiary, 98.0),
        (MainTab::Guide, 52.0),
    ];
    let mut tx = l.px + 124.0;
    for (t, tw) in tab_specs {
        let tr = [tx, l.py + 5.0, tw, 20.0];
        if in_rect(mouse, tr) {
            cs.tab = t;
            cs.editing_name = false;
            return true;
        }
        tx += tw + 4.0;
    }

    let by = l.py + 34.0;
    let bh = l.ph - 42.0;

    match cs.tab {
        MainTab::Team => {
            // Left party slots
            let card_w = 98.0;
            let card_h = 76.0;
            for slot in 0..MAX_PARTY {
                let col = (slot % 2) as f32;
                let row = (slot / 2) as f32;
                let r = [l.px + 10.0 + col * (card_w + 6.0), by + 4.0 + row * (card_h + 6.0), card_w, card_h];
                if in_rect(mouse, r) && slot < cs.party.len() {
                    cs.selected_slot = slot;
                    cs.editing_name = false;
                    return true;
                }
            }
            if cs.selected_slot >= cs.party.len() {
                return true;
            }
            let sel = cs.selected_slot;
            let sel_u8 = sel as u8;
            let left_w = 210.0;
            let rx = l.px + left_w + 14.0;
            let rw = l.pw - left_w - 24.0;
            let ix = rx + 112.0;
            let btn_w = (rw - 22.0) * 0.5;
            let ow = (rw - 26.0) / 3.0;

            let nick_r = [ix, by + 88.0, rw - 120.0, 18.0];
            if in_rect(mouse, nick_r) {
                cs.editing_name = !cs.editing_name;
                if cs.editing_name {
                    cs.name_buf = cs.party[sel].name.clone();
                }
                return true;
            }
            let up_r = [ix, by + 109.0, 62.0, 16.0];
            let dn_r = [ix + 66.0, by + 109.0, 62.0, 16.0];
            if in_rect(mouse, up_r) && sel > 0 {
                cs.queued_c2s.push(vec![OP_SWAP_PARTY, sel_u8, sel_u8 - 1]);
                cs.selected_slot -= 1;
                return true;
            }
            if in_rect(mouse, dn_r) && sel + 1 < cs.party.len() {
                cs.queued_c2s.push(vec![OP_SWAP_PARTY, sel_u8, sel_u8 + 1]);
                cs.selected_slot += 1;
                return true;
            }
            let b_dep = [rx + 8.0, by + 132.0, btn_w, 22.0];
            let b_mnt = [rx + 14.0 + btn_w, by + 132.0, btn_w, 22.0];
            if in_rect(mouse, b_dep) {
                cs.queued_c2s.push(vec![OP_TOGGLE_DEPLOY, sel_u8]);
                return true;
            }
            if in_rect(mouse, b_mnt) {
                cs.queued_c2s.push(vec![OP_TOGGLE_MOUNT, sel_u8]);
                cs.close_screen_queued = Some(SCREEN_MAIN);
                return true;
            }
            let b_atk = [rx + 8.0, by + 158.0, ow, 20.0];
            let b_def = [rx + 13.0 + ow, by + 158.0, ow, 20.0];
            let b_sty = [rx + 18.0 + ow * 2.0, by + 158.0, ow, 20.0];
            if in_rect(mouse, b_atk) {
                cs.queued_c2s.push(vec![OP_SET_ORDER, sel_u8, BeastOrder::Attack as u8]);
                return true;
            }
            if in_rect(mouse, b_def) {
                cs.queued_c2s.push(vec![OP_SET_ORDER, sel_u8, BeastOrder::Defend as u8]);
                return true;
            }
            if in_rect(mouse, b_sty) {
                cs.queued_c2s.push(vec![OP_SET_ORDER, sel_u8, BeastOrder::Stay as u8]);
                return true;
            }
            let b_pc = [rx + 8.0, by + 182.0, btn_w, 20.0];
            let b_rel = [rx + 14.0 + btn_w, by + 182.0, btn_w, 20.0];
            if in_rect(mouse, b_pc) && cs.pc.len() < MAX_PC {
                cs.queued_c2s.push(vec![OP_MOVE_TO_PC, sel_u8]);
                return true;
            }
            if in_rect(mouse, b_rel) {
                cs.queued_c2s.push(vec![OP_RELEASE, sel_u8]);
                return true;
            }
            let my = by + 208.0;
            let b_l = [rx + 8.0, my, btn_w, 20.0];
            let b_r = [rx + 14.0 + btn_w, my, btn_w, 20.0];
            if !cs.incoming_trade.is_empty() {
                if in_rect(mouse, b_l) {
                    cs.queued_c2s.push(vec![OP_ACCEPT_TRADE, sel_u8]);
                    return true;
                }
                if in_rect(mouse, b_r) {
                    cs.queued_c2s.push(vec![OP_DECLINE_TRADE]);
                    return true;
                }
            } else if !cs.incoming_duel.is_empty() {
                if in_rect(mouse, b_l) {
                    cs.queued_c2s.push(vec![OP_ACCEPT_DUEL]);
                    cs.close_screen_queued = Some(SCREEN_MAIN);
                    return true;
                }
                if in_rect(mouse, b_r) {
                    cs.queued_c2s.push(vec![OP_DECLINE_DUEL]);
                    return true;
                }
            } else if !cs.peers.is_empty() {
                if in_rect(mouse, b_l) {
                    cs.queued_c2s.push(vec![OP_PROPOSE_TRADE, sel_u8, 0]);
                    return true;
                }
                if in_rect(mouse, b_r) {
                    cs.queued_c2s.push(vec![OP_CHALLENGE_DUEL, 0]);
                    return true;
                }
            }
        }
        MainTab::PcBox => {
            let cw = 112.0;
            let ch = 66.0;
            let start = cs.pc_page * 12;
            for i in 0..12 {
                let col = (i % 4) as f32;
                let row = (i / 4) as f32;
                let r = [l.px + 12.0 + col * (cw + 6.0), by + 20.0 + row * (ch + 6.0), cw, ch];
                if in_rect(mouse, r) && start + i < cs.pc.len() {
                    cs.queued_c2s.push(vec![OP_MOVE_FROM_PC, (start + i) as u8]);
                    return true;
                }
            }
            let py = by + bh - 22.0;
            let prev_r = [l.px + 12.0, py, 86.0, 18.0];
            let next_r = [l.px + l.pw - 98.0, py, 86.0, 18.0];
            if in_rect(mouse, prev_r) && cs.pc_page > 0 {
                cs.pc_page -= 1;
                return true;
            }
            if in_rect(mouse, next_r) && cs.pc_page < 2 {
                cs.pc_page += 1;
                return true;
            }
        }
        MainTab::Bestiary => {
            let total_pages = SPECIES.len().div_ceil(12);
            let py = by + bh - 22.0;
            let prev_r = [l.px + 12.0, py, 86.0, 18.0];
            let next_r = [l.px + l.pw - 98.0, py, 86.0, 18.0];
            if in_rect(mouse, prev_r) && cs.bestiary_page > 0 {
                cs.bestiary_page -= 1;
                return true;
            }
            if in_rect(mouse, next_r) && cs.bestiary_page + 1 < total_pages {
                cs.bestiary_page += 1;
                return true;
            }
        }
        MainTab::Guide => {}
    }
    true
}

pub fn on_screen_key_pressed(key: &str) -> bool {
    let mut cs = state().lock().unwrap();
    if key == "key.keyboard.escape" {
        if cs.editing_name {
            cs.editing_name = false;
        } else {
            cs.close_screen_queued = true;
        }
        return true;
    }
    if cs.screen_mode == ScreenMode::Main && cs.editing_name {
        if key == "key.keyboard.backspace" {
            cs.name_buf.pop();
            return true;
        }
        if key == "key.keyboard.enter" || key == "key.keyboard.kp.enter" {
            let name = cs.name_buf.clone();
            let slot = cs.selected_slot as u8;
            cs.editing_name = false;
            if !name.trim().is_empty() {
                cs.queued_c2s.push(encode_rename(slot, &name));
            }
            return true;
        }
        return true;
    }
    if cs.screen_mode == ScreenMode::Main && key == "key.keyboard.r" {
        cs.close_screen_queued = true;
        return true;
    }
    false
}

pub fn on_screen_char_typed(ch: char) -> bool {
    let mut cs = state().lock().unwrap();
    if cs.screen_mode != ScreenMode::Main || !cs.editing_name {
        return false;
    }
    if !ch.is_control() && ch != '|' && cs.name_buf.chars().count() < 18 {
        cs.name_buf.push(ch);
    }
    true
}

fn trunc(s: &str, max_chars: usize) -> &str {
    match s.char_indices().nth(max_chars) {
        Some((idx, _)) => &s[..idx],
        None => s,
    }
}

struct ClientStateRender {
    party: Vec<BeastEntry>,
    pc: Vec<BeastEntry>,
    caught: HashSet<String>,
    buffs: TrainerBuffs,
    special_cd_pct: u8,
    riding_slot: Option<u8>,
    peers: Vec<String>,
    incoming_trade: String,
    incoming_duel: String,
    duel_status: String,
    nearby_bars: Vec<NearbyBarInfo>,
    selected_slot: usize,
    tab: MainTab,
    pc_page: usize,
    bestiary_page: usize,
    editing_name: bool,
    name_buf: String,
    heal_progress: u8,
    cinematic: Option<NightfallPacket>,
    cinematic_ticks_left: u16,
    cinematic_total: u16,
    tick: u64,
    toast: Option<Toast>,
}

impl ClientState {
    fn clone_for_render(&self) -> ClientStateRender {
        ClientStateRender {
            party: self.party.clone(),
            pc: self.pc.clone(),
            caught: self.caught.clone(),
            buffs: self.buffs,
            special_cd_pct: self.special_cd_pct,
            riding_slot: self.riding_slot,
            peers: self.peers.clone(),
            incoming_trade: self.incoming_trade.clone(),
            incoming_duel: self.incoming_duel.clone(),
            duel_status: self.duel_status.clone(),
            nearby_bars: self.nearby_bars.clone(),
            selected_slot: self.selected_slot,
            tab: self.tab,
            pc_page: self.pc_page,
            bestiary_page: self.bestiary_page,
            editing_name: self.editing_name,
            name_buf: self.name_buf.clone(),
            heal_progress: self.heal_progress,
            cinematic: self.cinematic.clone(),
            cinematic_ticks_left: self.cinematic_ticks_left,
            cinematic_total: self.cinematic_total,
            tick: self.tick,
            toast: self.toast.clone(),
        }
    }
}
