//! Smash Bros Ultimate-inspired Texturized Client UI, Sleek HUD,
//! Silky-Smooth Compact Floating Health Bars (sub-tick interpolated),
//! Visual 3x3 Recipe Book, Dedicated 3D Healing Machine Screen,
//! Nearby Rare/Boss Radar, and 3D Cinematics (Capture, Nightfall Heroic/Scared, Duel VS)!

use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, OnceLock};

use mod_api::{
    CameraPoseEvent, ClientHost, Corner, CrosshairTarget, DrawContext, GuiEntity, GuiEntityLook,
    GuiEntityView, ItemKey, PayloadBytes, PayloadId, SoundPlay,
};

use crate::model::{BeastEntry, BeastOrder, TrainerBuffs, MAX_PARTY, MAX_PC};
use crate::net::{
    decode_capture_cinematic, decode_nearby_bars, decode_nightfall, decode_sound_hint,
    decode_sync_full, decode_toast, decode_vs_banner, encode_mount_input, encode_rename,
    BarRelation, CaptureCinematicPacket, NearbyBarInfo, NightfallPacket, VsBannerPacket,
    MFLAG_BACK, MFLAG_FWD, MFLAG_JUMP, MFLAG_LEFT, MFLAG_RIGHT, MFLAG_SNEAK, MFLAG_SPRINT,
    OP_ACCEPT_DUEL, OP_ACCEPT_TRADE, OP_ATTACK_LOOK, OP_CHALLENGE_DUEL, OP_DECLINE_DUEL,
    OP_DECLINE_TRADE, OP_HEAL_MACHINE_START, OP_MOVE_FROM_PC, OP_MOVE_TO_PC, OP_PROPOSE_TRADE,
    OP_RELEASE, OP_REQUEST_SYNC, OP_SET_ORDER, OP_SWAP_PARTY, OP_TAG_SWAP, OP_TOGGLE_DEPLOY,
    OP_TOGGLE_MOUNT, OP_USE_SPECIAL, PAYLOAD_C2S, S2C_CAPTURE_CINEMATIC, S2C_HEAL_PROGRESS,
    S2C_NEARBY_BARS, S2C_NIGHTFALL_CINEMATIC, S2C_OPEN_HEAL_MACHINE, S2C_SOUND_HINT,
    S2C_SYNC_FULL, S2C_TOAST, S2C_VS_BANNER,
};
use crate::server::{build_variant_nbt, ModKeys, KEYS};
use crate::species::{find_species, MountKind, SPECIES};

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum ScreenMode {
    #[default]
    Main,
    HealingMachine,
}

pub fn set_screen_mode(mode: ScreenMode) {
    let mut cs = state().lock().unwrap();
    cs.screen_mode = mode;
    cs.queue_sound("poke_beasts:ui.open", 0.55, 1.0);
}

pub fn open_recipes_tab() {
    let mut cs = state().lock().unwrap();
    cs.screen_mode = ScreenMode::Main;
    cs.tab = MainTab::Recipes;
    cs.queue_sound("poke_beasts:ui.open", 0.55, 1.08);
}

/// Lock-free tint lookup called by `render3d.rs` for Shiny golden shimmer & Wild Alpha Boss aura!
/// Returns 24-bit RGB (`0xRRGGBB`).
pub fn entity_tint_override(entity_id: u32) -> Option<u32> {
    let cs = state().try_lock().ok()?;
    let bar = cs.nearby_bars.iter().find(|b| b.entity_id == entity_id)?;
    if bar.shiny {
        Some(0xFFEE_88)
    } else if bar.relation == BarRelation::WildBoss {
        Some(0xCC77_FF)
    } else {
        None
    }
}

// Smash Bros Ultimate High-Contrast Palette
const COL_BG_TOP: u32 = 0xF20B_101D;
const COL_BG_BOT: u32 = 0xF513_1B30;
const COL_CARD_TOP: u32 = 0xE816_2038;
const COL_CARD_BOT: u32 = 0xE80F_1628;
const COL_CARD_SEL: u32 = 0xF224_345A;
const COL_BORDER: u32 = 0xCC36_4C78;
const COL_CYAN: u32 = 0xFF38_BDF8;
const COL_GOLD: u32 = 0xFFFA_CC15;
const COL_EMERALD: u32 = 0xFF4A_DE80;
const COL_CRIMSON: u32 = 0xFFFF_4655;
const COL_VIOLET: u32 = 0xFFC0_84FC;
const COL_ORANGE: u32 = 0xFFFB_923C;
const COL_TEXT: u32 = 0xFFF8_FAFC;
const COL_MUTED: u32 = 0xFF94_A3B8;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum MainTab {
    #[default]
    Team,
    PcBox,
    Bestiary,
    Recipes,
    Guide,
}

#[derive(Clone)]
struct Toast {
    color: u32,
    title: String,
    subtitle: String,
    expires_tick: u64,
}

#[derive(Clone, Copy)]
struct BarTrack {
    prev: [f64; 3],
    curr: [f64; 3],
    smooth: [f64; 3],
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

    bar_tracks: HashMap<u32, BarTrack>,
    last_render_ms: u64,

    pub selected_slot: usize,
    pub tab: MainTab,
    pub pc_page: usize,
    pub bestiary_page: usize,
    pub recipe_idx: usize,
    pub recipe_page: usize,
    pub editing_name: bool,
    pub name_buf: String,
    last_hover_id: u32,

    pub screen_mode: ScreenMode,
    pub last_screen_size: [f32; 2],
    pub heal_progress: u8,
    pub open_heal_queued: bool,
    pub open_main_queued: bool,
    pub close_screen_queued: bool,
    pub queued_c2s: Vec<Vec<u8>>,
    queued_sounds: Vec<(String, f32, f32)>,

    // Cinematics
    pub cinematic: Option<NightfallPacket>,
    pub cinematic_ticks_left: u16,
    pub cinematic_total: u16,

    pub capture_cin: Option<CaptureCinematicPacket>,
    pub capture_ticks_left: u16,
    pub capture_ticks_total: u16,

    pub vs_banner: Option<VsBannerPacket>,
    pub vs_ticks_left: u16,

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
            bar_tracks: HashMap::new(),
            last_render_ms: 0,
            selected_slot: 0,
            tab: MainTab::Team,
            pc_page: 0,
            bestiary_page: 0,
            recipe_idx: 0,
            recipe_page: 0,
            editing_name: false,
            name_buf: String::new(),
            last_hover_id: 0,
            screen_mode: ScreenMode::Main,
            last_screen_size: [426.0, 240.0],
            heal_progress: 0,
            open_heal_queued: false,
            open_main_queued: false,
            close_screen_queued: false,
            queued_c2s: Vec::new(),
            queued_sounds: Vec::new(),
            cinematic: None,
            cinematic_ticks_left: 0,
            cinematic_total: 96,
            capture_cin: None,
            capture_ticks_left: 0,
            capture_ticks_total: 40,
            vs_banner: None,
            vs_ticks_left: 0,
            tick: 0,
            toast: None,
        }
    }
}

impl ClientState {
    fn queue_sound(&mut self, id: &str, vol: f32, pitch: f32) {
        if self.queued_sounds.len() < 8 {
            self.queued_sounds.push((id.to_owned(), vol, pitch));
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
                // Seed tracker positions for brand-new entities
                for b in &bars {
                    cs.bar_tracks.entry(b.entity_id).or_insert(BarTrack {
                        prev: b.pos,
                        curr: b.pos,
                        smooth: b.pos,
                    });
                }
                cs.nearby_bars = bars;
            }
        }
        S2C_OPEN_HEAL_MACHINE => {
            cs.heal_progress = 0;
            cs.open_heal_queued = true;
            cs.queue_sound("poke_beasts:ui.open", 0.60, 1.05);
        }
        S2C_HEAL_PROGRESS => {
            if let Some(&pct) = data.get(1) {
                if pct == 100 && cs.heal_progress < 100 {
                    cs.queue_sound("poke_beasts:fx.capture_success", 0.70, 1.15);
                }
                cs.heal_progress = pct;
            }
        }
        S2C_NIGHTFALL_CINEMATIC => {
            if let Some(pkt) = decode_nightfall(data) {
                let scared = pkt.scared_mode;
                cs.cinematic_total = pkt.duration_ticks.max(24);
                cs.cinematic_ticks_left = pkt.duration_ticks;
                cs.cinematic = Some(pkt);
                if scared {
                    cs.queue_sound("poke_beasts:fx.nightfall_scared", 0.85, 1.0);
                } else {
                    cs.queue_sound("poke_beasts:fx.smash_deploy", 0.75, 0.95);
                }
            }
        }
        S2C_CAPTURE_CINEMATIC => {
            if let Some(pkt) = decode_capture_cinematic(data) {
                let dur = match pkt.stage {
                    0 => 22, // shaking segment refreshed on each shake
                    1 | 2 => 54, // Smash victory card (~2.7s)
                    _ => 32, // escaped banner (~1.6s)
                };
                match pkt.stage {
                    0 => {
                        let pitch = 0.94 + f32::from(pkt.shakes) * 0.08;
                        cs.queue_sound("poke_beasts:fx.capture_shake", 0.65, pitch);
                    }
                    1 => cs.queue_sound("poke_beasts:fx.capture_success", 0.80, 1.0),
                    2 => cs.queue_sound("poke_beasts:fx.capture_pc", 0.80, 1.0),
                    _ => cs.queue_sound("poke_beasts:fx.not_effective", 0.65, 0.90),
                }
                cs.capture_ticks_total = dur;
                cs.capture_ticks_left = dur;
                cs.capture_cin = Some(pkt);
            }
        }
        S2C_VS_BANNER => {
            if let Some(pkt) = decode_vs_banner(data) {
                cs.vs_banner = Some(pkt);
                cs.vs_ticks_left = 56; // 2.8s dramatic VS clash!
                cs.queue_sound("poke_beasts:fx.smash_vs", 0.85, 1.0);
            }
        }
        S2C_SOUND_HINT => {
            if let Some((sid, vol, pitch)) = decode_sound_hint(data) {
                cs.queue_sound(&sid, vol, pitch);
            }
        }
        S2C_TOAST => {
            if let Some((color, title, subtitle)) = decode_toast(data) {
                let exp = cs.tick + 76;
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

// === Client Tick: sub-tick entity sampling, sound queue, keybinds, mount steering, timers ===
pub fn on_client_tick(host: &mut dyn ClientHost) {
    let mut send_list = Vec::new();
    let mut sounds_to_play = Vec::new();
    let mut open_main = false;
    let mut open_heal = false;
    let mut close_now = false;
    let riding;

    {
        let mut cs = state().lock().unwrap();
        cs.tick = cs.tick.wrapping_add(1);

        // Sample live client entity positions at exact 20Hz tick cadence for butter-smooth partial_tick interpolation!
        let active_ids: Vec<(u32, [f64; 3])> = cs
            .nearby_bars
            .iter()
            .map(|b| (b.entity_id, b.pos))
            .collect();
        let keep: HashSet<u32> = active_ids.iter().map(|(id, _)| *id).collect();
        cs.bar_tracks.retain(|id, _| keep.contains(id));

        for (eid, fallback_pos) in active_ids {
            let live_head = host.entity(eid).and_then(|e| {
                let p = e.position(host)?;
                let eh = e.eye_height(host).unwrap_or(1.35);
                Some([p[0], p[1] + eh + 0.36, p[2]])
            });
            let next_pos = live_head.unwrap_or(fallback_pos);
            let tr = cs.bar_tracks.entry(eid).or_insert(BarTrack {
                prev: next_pos,
                curr: next_pos,
                smooth: next_pos,
            });
            let dx = next_pos[0] - tr.curr[0];
            let dy = next_pos[1] - tr.curr[1];
            let dz = next_pos[2] - tr.curr[2];
            if dx * dx + dy * dy + dz * dz > 16.0 {
                // Teleported: snap cleanly without streaking across screen
                tr.prev = next_pos;
                tr.curr = next_pos;
                tr.smooth = next_pos;
            } else {
                tr.prev = tr.curr;
                tr.curr = next_pos;
            }
        }

        if cs.cinematic_ticks_left > 0 {
            cs.cinematic_ticks_left -= 1;
            if cs.cinematic_ticks_left == 0 {
                cs.cinematic = None;
            }
        }
        if cs.capture_ticks_left > 0 {
            cs.capture_ticks_left -= 1;
            if cs.capture_ticks_left == 0 {
                cs.capture_cin = None;
            }
        }
        if cs.vs_ticks_left > 0 {
            cs.vs_ticks_left -= 1;
            if cs.vs_ticks_left == 0 {
                cs.vs_banner = None;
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
        sounds_to_play.append(&mut cs.queued_sounds);
        riding = cs.riding_slot.is_some();
    }

    for (sid, vol, pitch) in sounds_to_play {
        let sp = SoundPlay::ui(&sid).with_volume(vol).with_pitch(pitch);
        let _ = host.play_local_sound(&sp, 0);
    }

    if close_now {
        host.mod_screen_close(crate::ID);
    }
    if open_main || open_heal {
        let _ = host.mod_screen_open(crate::ID);
        send_list.push(vec![OP_REQUEST_SYNC]);
    }

    // Registered Mod Keybinds (only when playing with no screen open)
    if host.playing() && host.mod_screen().is_none() {
        if host.consume_click(crate::ID, crate::KEY_OPEN_UI) {
            let mut cs = state().lock().unwrap();
            cs.screen_mode = ScreenMode::Main;
            cs.queue_sound("poke_beasts:ui.open", 0.55, 1.0);
            drop(cs);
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
                let len = cs.party.len();
                let mut next = (cs.selected_slot + 1) % len;
                // Prefer next conscious fighter!
                for step in 1..=len {
                    let cand = (cs.selected_slot + step) % len;
                    if !cs.party[cand].is_fainted() {
                        next = cand;
                        break;
                    }
                }
                let had_active = cs.party.iter().any(|b| b.active);
                cs.selected_slot = next;
                cs.queue_sound("poke_beasts:ui.tab", 0.48, 1.12);
                if had_active {
                    send_list.push(vec![OP_TAG_SWAP, next as u8]);
                }
            }
        }

        // Precision 20Hz mount steering while riding a captured beast!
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

// === 3D Cinematic Camera (`Hooks::camera_pose`) ===
// Priority 1: Nightfall Multiplayer Cinematic (Heroic orbit OR Scared tense handheld shake!)
// Priority 2: Capture Shake Cinematic (Dramatic focus zoom & orbit around shaking target!)
pub fn on_camera_pose(host: &dyn ClientHost, event: &mut CameraPoseEvent<'_>) {
    let (nf_left, nf_total, nf_scared, cap_opt, cap_left, cap_total) = {
        let cs = state().lock().unwrap();
        (
            cs.cinematic_ticks_left,
            cs.cinematic_total,
            cs.cinematic.as_ref().is_some_and(|c| c.scared_mode),
            cs.capture_cin.clone(),
            cs.capture_ticks_left,
            cs.capture_ticks_total,
        )
    };

    if nf_left > 0 && nf_total > 0 {
        let progress = 1.0 - (f32::from(nf_left) - event.partial).max(0.0) / f32::from(nf_total);
        let Some(anchor_ent) = host.camera_entity() else { return };
        let Some(center) = anchor_ent.position(host) else { return };

        if nf_scared {
            // Tense nervous handheld camera: closer orbit + subtle anxious shake!
            let angle = (progress * std::f32::consts::PI * 0.85 - 0.5) as f64;
            let radius = 4.2 - f64::from(progress) * 0.6;
            let tremor_x = (progress * 42.0).sin() as f64 * 0.08;
            let tremor_y = (progress * 58.0).cos() as f64 * 0.06;
            let cam_x = center[0] + angle.cos() * radius + tremor_x;
            let cam_y = center[1] + 1.85 + tremor_y;
            let cam_z = center[2] + angle.sin() * radius;
            aim_camera_at(event, [cam_x, cam_y, cam_z], [center[0], center[1] + 1.15, center[2]]);
        } else {
            // Heroic Smash-style sweeping orbit around player + freshly deployed companion!
            let angle = (progress * std::f32::consts::PI * 1.18 - 0.65) as f64;
            let radius = 5.4 - f64::from(progress) * 1.1;
            let cam_x = center[0] + angle.cos() * radius;
            let cam_y = center[1] + 2.15 + (progress * std::f32::consts::PI).sin() as f64 * 0.45;
            let cam_z = center[2] + angle.sin() * radius;
            aim_camera_at(event, [cam_x, cam_y, cam_z], [center[0], center[1] + 1.1, center[2]]);
        }
        return;
    }

    // Cinematic Capture Shake Camera (during stage 0 shakes only, so movement stays crisp after!)
    if let Some(cap) = cap_opt
        && cap.stage == 0
        && cap_left > 0
        && cap_total > 0
    {
        let p_in_shake = 1.0 - (f32::from(cap_left) - event.partial).max(0.0) / f32::from(cap_total);
        let overall = ((f32::from(cap.shakes.saturating_sub(1)) + p_in_shake) / 3.0).clamp(0.0, 1.0);
        let target = host
            .entity(cap.entity_id)
            .and_then(|e| e.position(host))
            .unwrap_or(cap.pos);
        let base_ang = if let Some(me) = host.camera_entity().and_then(|e| e.position(host)) {
            (me[2] - target[2]).atan2(me[0] - target[0])
        } else {
            0.0
        };
        let orbit = base_ang + f64::from(overall) * 0.65;
        let radius = 4.6 - f64::from(overall) * 1.15;
        let shake_wobble = (p_in_shake * std::f32::consts::TAU * 2.0).sin() as f64 * 0.05;
        let cam_x = target[0] + orbit.cos() * radius;
        let cam_y = target[1] + 1.65 + shake_wobble;
        let cam_z = target[2] + orbit.sin() * radius;
        aim_camera_at(event, [cam_x, cam_y, cam_z], [target[0], target[1] + 0.9, target[2]]);
    }
}

fn aim_camera_at(event: &mut CameraPoseEvent<'_>, cam: [f64; 3], target: [f64; 3]) {
    let dx = target[0] - cam[0];
    let dy = target[1] - cam[1];
    let dz = target[2] - cam[2];
    let horiz = (dx * dx + dz * dz).sqrt().max(0.01);
    *event.position = cam;
    event.yaw = ((-dx).atan2(dz).to_degrees()) as f32;
    event.pitch = (-(dy.atan2(horiz)).to_degrees()) as f32;
}

// === Smash Bros Ultimate Drawing Primitives (`quad` + `sprite`) ===
fn draw_border(batch: &mut dyn DrawContext, r: [f32; 4], col: u32) {
    let [x, y, w, h] = r;
    batch.fill([x, y, w, 1.0], col);
    batch.fill([x, y + h - 1.0, w, 1.0], col);
    batch.fill([x, y, 1.0, h], col);
    batch.fill([x + w - 1.0, y, 1.0, h], col);
}

fn draw_slant(batch: &mut dyn DrawContext, r: [f32; 4], skew: f32, argb: u32) {
    let [x, y, w, h] = r;
    batch.quad(
        [
            [x + skew, y],
            [x + w + skew, y],
            [x + w, y + h],
            [x, y + h],
        ],
        argb,
    );
}

fn draw_smash_panel(
    batch: &mut dyn DrawContext,
    r: [f32; 4],
    sprite: Option<(&str, [f32; 4])>,
    border: u32,
    accent_top: Option<u32>,
) {
    let drew_tex = sprite.is_some_and(|(name, src)| batch.sprite(name, src, r, None));
    if !drew_tex {
        batch.fill_gradient(r, COL_BG_TOP, COL_BG_BOT);
    }
    draw_border(batch, r, border);
    if let Some(ac) = accent_top {
        batch.fill([r[0] + 1.0, r[1] + 1.0, r[2] - 2.0, 2.0], ac);
        // Signature Smash angled corner highlight!
        batch.quad(
            [
                [r[0] + 1.0, r[1] + 1.0],
                [r[0] + 22.0, r[1] + 1.0],
                [r[0] + 14.0, r[1] + 7.0],
                [r[0] + 1.0, r[1] + 7.0],
            ],
            (ac & 0x00FF_FFFF) | 0xAA00_0000,
        );
    }
}

fn draw_smash_card(
    batch: &mut dyn DrawContext,
    r: [f32; 4],
    selected: bool,
    hover: bool,
    accent: u32,
) {
    let tint = if selected {
        Some(0xFFFF_FFFF)
    } else if hover {
        Some(0xFFE0_EEFF)
    } else {
        Some(0xCCBF_CCE0)
    };
    if !batch.sprite("poke_beasts:gui/card_metal", [0.0, 0.0, 128.0, 64.0], r, tint) {
        batch.fill_gradient(
            r,
            if selected { COL_CARD_SEL } else { COL_CARD_TOP },
            COL_CARD_BOT,
        );
    }
    if selected {
        // Bold Smash diagonal left accent stripe + glowing frame
        draw_border(batch, r, accent);
        batch.quad(
            [
                [r[0] + 1.0, r[1] + 1.0],
                [r[0] + 7.0, r[1] + 1.0],
                [r[0] + 3.0, r[1] + r[3] - 1.0],
                [r[0] + 1.0, r[1] + r[3] - 1.0],
            ],
            accent,
        );
    } else {
        draw_border(batch, r, if hover { accent } else { COL_BORDER });
        batch.fill([r[0] + 1.0, r[1] + 1.0, 2.0, r[3] - 2.0], (accent & 0x00FF_FFFF) | 0xAA00_0000);
    }
}

fn draw_bar(batch: &mut dyn DrawContext, r: [f32; 4], ratio: f32, top: u32, bot: u32) {
    batch.fill(r, 0xD406_0912);
    let fill_w = (r[2] - 2.0) * ratio.clamp(0.0, 1.0);
    if fill_w > 0.5 {
        batch.fill_gradient([r[0] + 1.0, r[1] + 1.0, fill_w, (r[3] - 2.0).max(1.0)], top, bot);
    }
}

fn draw_smash_tab(
    batch: &mut dyn DrawContext,
    r: [f32; 4],
    label: &str,
    accent: u32,
    active: bool,
    hover: bool,
) {
    let bg = if active {
        (accent & 0x00FF_FFFF) | 0xD800_0000
    } else if hover {
        0xDD22_3354
    } else {
        0xCC12_1A2E
    };
    draw_slant(batch, [r[0], r[1], r[2] - 4.0, r[3]], 4.0, bg);
    if active {
        draw_slant(batch, [r[0], r[1] + r[3] - 2.0, r[2] - 4.0, 2.0], 0.8, 0xFFFF_FFFF);
    } else if hover {
        draw_slant(batch, [r[0], r[1] + r[3] - 1.5, r[2] - 4.0, 1.5], 0.6, accent);
    }
    let txt_col = if active { 0xFF07_0B14 } else if hover { 0xFFFF_FFFF } else { COL_TEXT };
    let tw = batch.text_width(label);
    let tx = r[0] + 2.0 + ((r[2] - 4.0 - tw) * 0.5).max(2.0);
    let ty = r[1] + (r[3] - 8.0) * 0.5;
    batch.text(label, [tx, ty], txt_col, !active);
}

fn draw_smash_btn(
    batch: &mut dyn DrawContext,
    r: [f32; 4],
    label: &str,
    accent: u32,
    hover: bool,
    active: bool,
) {
    let (top, bot, border, txt) = if !active {
        (0x9911_1622, 0x990B_0F18, 0x5522_2C42, 0xFF64_748B)
    } else if hover {
        (0xF226_3B66, 0xF21A_2948, accent, 0xFFFF_FFFF)
    } else {
        (0xE016_223A, 0xE00F_1728, 0xBB34_4C78, COL_TEXT)
    };
    batch.fill_gradient(r, top, bot);
    draw_border(batch, r, border);
    if active {
        batch.quad(
            [
                [r[0] + 1.0, r[1] + 1.0],
                [r[0] + 5.0, r[1] + 1.0],
                [r[0] + 2.5, r[1] + r[3] - 1.0],
                [r[0] + 1.0, r[1] + r[3] - 1.0],
            ],
            accent,
        );
    }
    let tw = batch.text_width(label);
    let tx = r[0] + ((r[2] - tw) * 0.5).max(4.0);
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

// === In-Game HUD + Silky-Smooth Compact Bars + Rare Radar + 3 Cinematics ===
pub fn render_hud_post(host: &dyn ClientHost, batch: &mut dyn DrawContext) {
    let [sw, sh] = batch.size();
    let now_ms = host.millis();
    let (cs, dt_sec, tracks) = {
        let mut st = state().lock().unwrap();
        let dt = if st.last_render_ms == 0 || now_ms <= st.last_render_ms {
            0.016_f64
        } else {
            ((now_ms - st.last_render_ms) as f64 * 0.001).clamp(0.002, 0.1)
        };
        st.last_render_ms = now_ms;
        // Advance world-space smooth coordinates smoothly at monitor refresh rate (60-120 FPS)!
        let partial = host
            .camera()
            .map_or(1.0_f64, |c| f64::from(c.partial_tick.clamp(0.0, 1.0)));
        let alpha = 1.0 - (-26.0 * dt).exp();
        for tr in st.bar_tracks.values_mut() {
            let target = [
                tr.prev[0] + (tr.curr[0] - tr.prev[0]) * partial,
                tr.prev[1] + (tr.curr[1] - tr.prev[1]) * partial,
                tr.prev[2] + (tr.curr[2] - tr.prev[2]) * partial,
            ];
            for k in 0..3 {
                tr.smooth[k] += (target[k] - tr.smooth[k]) * alpha;
            }
        }
        let map: HashMap<u32, [f64; 3]> = st
            .bar_tracks
            .iter()
            .map(|(&id, tr)| (id, tr.smooth))
            .collect();
        (st.clone_for_render(), dt as f32, map)
    };
    let _ = dt_sec;

    // 1) Nightfall Multiplayer Cinematic Overlay (Heroic OR Scared/No-Beast!)
    if let Some(ref cin) = cs.cinematic
        && cs.cinematic_ticks_left > 0
    {
        render_nightfall_overlay(batch, sw, sh, cin, cs.cinematic_ticks_left, cs.cinematic_total);
        return;
    }

    // 2) Cinematic Capture Overlay (Shaking OR Smash Victory/PC Splash!)
    if let Some(ref cap) = cs.capture_cin
        && cs.capture_ticks_left > 0
    {
        render_capture_overlay(batch, sw, sh, cap, cs.capture_ticks_left, cs.capture_ticks_total);
    }

    // 3) Duel 1v1 Smash Bros Ultimate "VS" Clash Splash!
    if let Some(ref vs) = cs.vs_banner
        && cs.vs_ticks_left > 0
    {
        render_vs_banner_overlay(batch, sw, sh, vs, cs.vs_ticks_left);
    }

    // 4) Silky-Smooth Compact Floating Health Bars (non-invasive!)
    if host.mod_screen().is_none() {
        render_floating_health_bars(host, batch, sw, sh, &cs.nearby_bars, &tracks);
    }

    // 5) Top-Left Smash Bros Ultimate Active Companion HUD Plate
    if host.native_corner_shown(Corner::TopLeft) && !cs.party.is_empty() {
        let idx = cs.selected_slot.min(cs.party.len() - 1);
        let b = &cs.party[idx];
        let el = b.element();
        let accent = if b.shiny { COL_GOLD } else { el.color() };
        let card = [8.0, 8.0, 198.0, 66.0];
        if !batch.sprite("poke_beasts:gui/hud_plate", [0.0, 0.0, 160.0, 48.0], card, None) {
            draw_slant(batch, card, 4.0, 0xE60B_101E);
        }
        // Bold Smash colored diagonal accent slash
        batch.quad(
            [
                [card[0] + 2.0, card[1] + 2.0],
                [card[0] + 10.0, card[1] + 2.0],
                [card[0] + 4.0, card[1] + card[3] - 2.0],
                [card[0] + 1.0, card[1] + card[3] - 2.0],
            ],
            accent,
        );
        batch.fill([card[0] + 8.0, card[1] + 1.0, card[2] - 18.0, 1.5], accent);

        // 3D Live Companion Portrait
        let pbox = [14.0, 13.0, 42.0, 46.0];
        batch.fill_gradient(pbox, 0xCC09_0F1D, 0xCC15_223C);
        draw_border(batch, pbox, (accent & 0x00FF_FFFF) | 0xAA00_0000);
        let sp_scale = find_species(&b.kind).map_or(18.0, |s| s.gui_scale) * 0.56;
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

        let tx = 61.0;
        let star = if b.shiny { "★" } else { "" };
        let title = format!("{star}{} Nv.{}", trunc(&b.name, 11), b.level);
        batch.text(&title, [tx, 12.0], if b.shiny { COL_GOLD } else { COL_TEXT }, true);

        let status_txt = if b.is_fainted() {
            "KO"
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
        batch.text(el.label(), [tx, 22.0], el.color(), true);
        batch.text(&format!("· {status_txt}"), [tx + 44.0, 22.0], status_col, true);

        // Crisp HP bar
        let hp_ratio = (b.hp / b.max_hp.max(1.0)).clamp(0.0, 1.0);
        let (hp_t, hp_b) = if hp_ratio > 0.5 {
            (0xFF4A_DE80, 0xFF16_A34A)
        } else if hp_ratio > 0.25 {
            (0xFFFA_CC15, 0xFFCA_8A04)
        } else {
            (0xFFFF_4655, 0xFFDC_2626)
        };
        draw_bar(batch, [tx, 33.0, 134.0, 8.0], hp_ratio, hp_t, hp_b);
        batch.text(&format!("{:.0}/{:.0}", b.hp, b.max_hp), [tx + 4.0, 33.0], 0xFFFF_FFFF, true);

        // XP strip
        let xp_ratio = (b.xp as f32 / b.xp_to_next().max(1) as f32).clamp(0.0, 1.0);
        draw_bar(batch, [tx, 43.0, 134.0, 4.0], xp_ratio, COL_CYAN, 0xFF02_84C7);

        // Special Ability CD bar [B]
        let ab_ready = cs.special_cd_pct == 0;
        let ab_ratio = 1.0 - f32::from(cs.special_cd_pct) / 100.0;
        draw_bar(
            batch,
            [tx, 49.0, 134.0, 9.0],
            ab_ratio,
            if ab_ready { COL_GOLD } else { COL_VIOLET },
            if ab_ready { 0xFFD9_7706 } else { 0xFF6D_28D9 },
        );
        let ab_label = if ab_ready {
            format!("✦[B] {}", trunc(b.ability().name(), 15))
        } else {
            format!("⏳[B] {}%", 100 - cs.special_cd_pct)
        };
        batch.text(&ab_label, [tx + 3.0, 49.5], 0xFFFF_FFFF, true);

        // Compact Slanted Party Pips + Keybind Strip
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
            draw_slant(batch, [dot_x, 76.0, 10.0, 4.0], 2.0, col);
        }
        batch.text("[R]Menú [G] [V] [M] [X]Tag", [102.0, 74.5], COL_MUTED, true);
    }

    // 6) Top-Right Smash Status + Buffs + Nearby Rare/Shiny/Boss Radar Pill!
    if host.native_corner_shown(Corner::TopRight) {
        let badges = cs.buffs.summary_badges();
        let bw = 152.0;
        let bx = sw - bw - 8.0;
        let bh = if badges.is_empty() { 22.0 } else { 35.0 };
        draw_slant(batch, [bx, 8.0, bw, bh], -4.0, 0xDE0B_1120);
        batch.fill([bx + 2.0, 8.0, bw - 6.0, 1.5], COL_CYAN);
        batch.text(
            &format!("◆ POKEBEASTS  {}/{}", cs.caught.len(), SPECIES.len()),
            [bx + 6.0, 12.0],
            COL_CYAN,
            true,
        );
        if !badges.is_empty() {
            let line = badges.into_iter().take(3).collect::<Vec<_>>().join(" ");
            batch.text(&line, [bx + 6.0, 23.0], COL_GOLD, true);
        }

        let mut ny = 8.0 + bh + 4.0;
        if !cs.duel_status.is_empty() {
            draw_slant(batch, [bx, ny, bw, 16.0], -3.0, 0xE63B_0D18);
            batch.text(&cs.duel_status, [bx + 6.0, ny + 4.0], COL_CRIMSON, true);
            ny += 19.0;
        }
        if !cs.incoming_trade.is_empty() || !cs.incoming_duel.is_empty() {
            draw_slant(batch, [bx, ny, bw, 16.0], -3.0, 0xE63B_2A08);
            let msg = if !cs.incoming_duel.is_empty() {
                format!("⚔ Reto {} · [R]", trunc(&cs.incoming_duel, 8))
            } else {
                "⇄ Trade entrante · [R]".to_owned()
            };
            batch.text(&msg, [bx + 6.0, ny + 4.0], COL_GOLD, true);
            ny += 19.0;
        }

        // Nearby Rare / Shiny / Wild Alpha Boss Radar!
        if let Some((radar_col, radar_txt)) = find_radar_ping(host, &cs.nearby_bars) {
            draw_slant(batch, [bx, ny, bw, 16.0], -3.0, 0xE614_0E29);
            batch.fill([bx + 2.0, ny, 2.5, 16.0], radar_col);
            batch.text(&radar_txt, [bx + 7.0, ny + 4.0], radar_col, true);
        }
    }

    // 7) Mount Telemetry Pill above Hotbar when riding!
    if let Some(rslot) = cs.riding_slot
        && let Some(b) = cs.party.get(usize::from(rslot))
    {
        let txt = match b.mount_kind() {
            MountKind::Flying => format!("✈ {} · [ESP]↑ [SHIFT]↓ [CTRL]Turbo [B]Hab [M]Bajar", trunc(&b.name, 10)),
            MountKind::Aquatic => format!("🌊 {} · [CTRL]Turbo [B]Hab [M]Bajar", trunc(&b.name, 12)),
            _ => format!("⚡ {} · [ESP]Salto [CTRL]Turbo [B]Hab [M]Bajar", trunc(&b.name, 12)),
        };
        let mw = (batch.text_width(&txt) + 22.0).clamp(180.0, sw - 24.0);
        let mx = (sw - mw) * 0.5;
        let my = sh - 60.0;
        let col = if b.mount_kind() == MountKind::Flying {
            COL_CYAN
        } else {
            COL_EMERALD
        };
        draw_slant(batch, [mx, my, mw, 18.0], 4.0, 0xE40B_1222);
        batch.fill([mx + 4.0, my, mw - 4.0, 1.5], col);
        let tw = batch.text_width(&txt);
        batch.text(&txt, [mx + (mw - tw) * 0.5 + 2.0, my + 5.5], COL_TEXT, true);
    }

    // 8) Top-Center Animated Smash Toast Banner
    if let Some(ref t) = cs.toast {
        let tw_max = batch.text_width(&t.title).max(batch.text_width(&t.subtitle)) + 26.0;
        let w = tw_max.clamp(170.0, (sw - 40.0).max(180.0));
        let x = (sw - w) * 0.5;
        draw_slant(batch, [x, 10.0, w, 30.0], 5.0, 0xEA0C_1222);
        batch.fill([x + 5.0, 10.0, w - 5.0, 2.0], t.color);
        let tx1 = x + 3.0 + (w - batch.text_width(&t.title)) * 0.5;
        let tx2 = x + 3.0 + (w - batch.text_width(&t.subtitle)) * 0.5;
        batch.text(&t.title, [tx1, 15.0], t.color, true);
        batch.text(&t.subtitle, [tx2, 26.0], COL_TEXT, true);
    }
}

fn find_radar_ping(host: &dyn ClientHost, bars: &[NearbyBarInfo]) -> Option<(u32, String)> {
    let cam = host.camera()?;
    let mut best: Option<(f64, &NearbyBarInfo)> = None;
    for b in bars {
        if !(b.shiny || b.relation == BarRelation::WildBoss || b.is_rare) {
            continue;
        }
        if matches!(b.relation, BarRelation::OwnBeast | BarRelation::AllyBeast) {
            continue;
        }
        let dx = b.pos[0] - cam.position[0];
        let dz = b.pos[2] - cam.position[2];
        let d2 = dx * dx + dz * dz;
        if best.is_none_or(|(bd, _)| d2 < bd) {
            best = Some((d2, b));
        }
    }
    let (d2, b) = best?;
    let dist = d2.sqrt().round() as i32;
    let dx = b.pos[0] - cam.position[0];
    let dz = b.pos[2] - cam.position[2];
    let world_ang = (-dx).atan2(dz).to_degrees() as f32;
    let rel = (world_ang - cam.yaw).rem_euclid(360.0);
    let arrow = match ((rel + 22.5) / 45.0) as u32 % 8 {
        0 => "↑",
        1 => "↗",
        2 => "→",
        3 => "↘",
        4 => "↓",
        5 => "↙",
        6 => "←",
        _ => "↖",
    };
    let (col, tag) = if b.relation == BarRelation::WildBoss {
        (COL_VIOLET, "♛")
    } else if b.shiny {
        (COL_GOLD, "★")
    } else {
        (COL_ORANGE, "✦")
    };
    Some((col, format!("{tag} {} {arrow} {dist}m", trunc(&b.name, 11))))
}

/// Silky-smooth, compact, non-invasive Smash-themed floating health bars!
/// Uses live 20Hz client entity tracking + `partial_tick` + exponential frame smoothing (60-120 FPS).
fn render_floating_health_bars(
    host: &dyn ClientHost,
    batch: &mut dyn DrawContext,
    sw: f32,
    sh: f32,
    bars: &[NearbyBarInfo],
    tracks: &HashMap<u32, [f64; 3]>,
) {
    let cam_pos = host.camera().map(|c| c.position);
    let crosshair_eid = match host.crosshair_target() {
        Some(CrosshairTarget::Entity { entity, .. }) => Some(entity.id()),
        _ => None,
    };

    for bar in bars {
        let world_pos = tracks.get(&bar.entity_id).copied().unwrap_or(bar.pos);
        let dist = cam_pos.map_or(10.0, |cp| {
            let dx = world_pos[0] - cp[0];
            let dy = world_pos[1] - cp[1];
            let dz = world_pos[2] - cp[2];
            (dx * dx + dy * dy + dz * dz).sqrt()
        });
        // Never block camera face (e.g. currently ridden mount!)
        if dist < 1.15 {
            continue;
        }
        let Some(ndc) = host.project(world_pos) else {
            continue;
        };
        if ndc[2] <= 0.0 || ndc[0].abs() > 1.04 || ndc[1].abs() > 1.04 {
            continue;
        }
        let sx = (ndc[0] + 1.0) * 0.5 * sw;
        let sy = (1.0 - ndc[1]) * 0.5 * sh;

        let (accent, hp_top, hp_bot) = match bar.relation {
            BarRelation::OwnBeast => (COL_EMERALD, 0xFF4A_DE80, 0xFF15_803D),
            BarRelation::AllyBeast => (COL_CYAN, 0xFF38_BDF8, 0xFF03_69A1),
            BarRelation::WildBoss => (COL_VIOLET, 0xFFD9_46EF, 0xFF7E_22CE),
            BarRelation::WildHostile => (COL_CRIMSON, 0xFFFF_4655, 0xFFB9_1C1C),
            BarRelation::WildAnimal => (0xFF2D_D4BF, 0xFF2D_D4BF, 0xFF0F_766E),
        };
        let ratio = (bar.hp / bar.max_hp.max(1.0)).clamp(0.0, 1.0);
        let focused = crosshair_eid == Some(bar.entity_id)
            || bar.relation == BarRelation::WildBoss
            || bar.catch_pct > 0
            || !bar.alert.is_empty();

        // Distant non-focused mobs: ultra-minimal non-invasive 42x6 micro-bar!
        if dist > 15.5 && !focused {
            let w = 42.0;
            let h = 6.0;
            let x = sx - w * 0.5;
            let y = sy - h;
            draw_slant(batch, [x, y, w, h], 1.5, 0xB808_0D1A);
            batch.fill([x + 1.5, y + 1.5, 2.0, 3.0], bar.element.color());
            draw_bar(batch, [x + 4.5, y + 1.5, w - 6.0, 3.0], ratio, hp_top, hp_bot);
            continue;
        }

        let badge = if bar.relation == BarRelation::WildBoss {
            "♛"
        } else if bar.shiny {
            "★"
        } else if bar.rank >= 2 {
            "✦"
        } else if bar.rank == 1 {
            "◆"
        } else {
            ""
        };

        if focused {
            // Focused / Boss / Holding Pokéball: crisp Smash info pill (compact, never bulky!)
            let header = if bar.catch_pct > 0 {
                format!("{badge}{} N{} · {}%", trunc(&bar.name, 10), bar.level, bar.catch_pct)
            } else {
                format!("{badge}{} N{} · {:.0}/{:.0}", trunc(&bar.name, 9), bar.level, bar.hp, bar.max_hp)
            };
            let w = (batch.text_width(&header) + 14.0).clamp(76.0, 124.0);
            let h = 15.5;
            let x = sx - w * 0.5;
            let y = sy - h;

            if !bar.alert.is_empty() {
                let aw = batch.text_width(&bar.alert) + 8.0;
                draw_slant(batch, [sx - aw * 0.5, y - 11.5, aw, 10.5], 2.0, 0xE67F_1D1D);
                batch.text(&bar.alert, [sx - aw * 0.5 + 4.5, y - 10.0], COL_GOLD, true);
            }

            draw_slant(batch, [x, y, w, h], 2.5, 0xCC0A_101E);
            batch.fill([x + 2.5, y, w - 2.5, 1.2], accent);
            batch.fill([x + 2.5, y + 2.5, 2.2, 6.0], bar.element.color());
            let name_col = if bar.shiny {
                COL_GOLD
            } else if bar.relation == BarRelation::WildBoss {
                COL_VIOLET
            } else {
                COL_TEXT
            };
            batch.text(&header, [x + 7.0, y + 2.0], name_col, true);
            draw_bar(batch, [x + 2.5, y + 11.0, w - 5.0, 3.5], ratio, hp_top, hp_bot);
        } else {
            // Standard close bar: slim, refined 12px-tall Smash pill (zero clutter!)
            let header = format!("{badge}{} N{}", trunc(&bar.name, 8), bar.level);
            let w = (batch.text_width(&header) + 12.0).clamp(56.0, 86.0);
            let h = 12.5;
            let x = sx - w * 0.5;
            let y = sy - h;

            draw_slant(batch, [x, y, w, h], 2.0, 0xB809_0E1C);
            batch.fill([x + 2.0, y, w - 2.0, 1.0], (accent & 0x00FF_FFFF) | 0xCC00_0000);
            batch.fill([x + 2.0, y + 2.0, 2.0, 5.0], bar.element.color());
            batch.text(&header, [x + 6.0, y + 1.2], if bar.shiny { COL_GOLD } else { COL_TEXT }, true);
            draw_bar(batch, [x + 2.0, y + 9.0, w - 4.0, 2.8], ratio, hp_top, hp_bot);
        }
    }
}

// === Cinematic Overlay 1: Nightfall Multiplayer (Heroic OR Scared/Huddle Mode!) ===
fn render_nightfall_overlay(
    batch: &mut dyn DrawContext,
    sw: f32,
    sh: f32,
    cin: &NightfallPacket,
    left: u16,
    total: u16,
) {
    let prog = 1.0 - (f32::from(left) / f32::from(total.max(1)));
    let bar_h = (sh * 0.14).clamp(30.0, 54.0);
    let any_huddled = cin.players.iter().any(|p| p.huddled);

    if cin.scared_mode {
        // Nervous crimson/indigo vignette edges + trembling alert cinema bars!
        batch.fill([0.0, 0.0, sw, sh], 0x261B_0512);
        batch.fill([0.0, 0.0, sw, bar_h], 0xF20D_050C);
        batch.fill([0.0, bar_h - 2.0, sw, 2.0], COL_CRIMSON);
        batch.fill([0.0, sh - bar_h - 22.0, sw, bar_h + 22.0], 0xF20D_050C);
        batch.fill([0.0, sh - bar_h - 22.0, sw, 2.0], COL_CRIMSON);

        let title = if any_huddled {
            "☾  NOCHE PELIGROSA — ¡JUNTOS A LA DEFENSIVA!  ☾"
        } else {
            "☾  ¡CAE LA NOCHE SIN COMPAÑEROS ACTIVOS!  ☾"
        };
        let jitter = ((prog * 44.0).sin()) * 1.4;
        let tw = batch.text_width(title);
        batch.text(title, [(sw - tw) * 0.5 + jitter, bar_h * 0.34], COL_CRIMSON, true);
    } else {
        batch.fill([0.0, 0.0, sw, bar_h], 0xF005_0812);
        batch.fill([0.0, bar_h - 2.0, sw, 2.0], COL_VIOLET);
        batch.fill([0.0, sh - bar_h - 22.0, sw, bar_h + 22.0], 0xF005_0812);
        batch.fill([0.0, sh - bar_h - 22.0, sw, 2.0], COL_GOLD);

        let title = "☾  CAE LA NOCHE — COMPAÑEROS EN DEFENSA  ☾";
        let tw = batch.text_width(title);
        batch.text(title, [(sw - tw) * 0.5, bar_h * 0.34], COL_GOLD, true);
    }

    let count = cin.players.len().min(4);
    if count > 0 {
        let card_w = ((sw - 36.0) / (count as f32) - 8.0).clamp(112.0, 148.0);
        let gap = 8.0;
        let total_w = (count as f32) * card_w + ((count - 1) as f32) * gap;
        let start_x = (sw - total_w) * 0.5;
        let cy = sh - bar_h - 16.0;
        let ch = bar_h + 10.0;

        for (i, p) in cin.players.iter().take(count).enumerate() {
            let cx = start_x + (i as f32) * (card_w + gap);
            let is_scared_p = p.stance > 0 || p.lead_kind.is_empty();
            let accent = if is_scared_p { COL_CRIMSON } else { COL_CYAN };
            draw_smash_card(batch, [cx, cy, card_w, ch], true, false, accent);

            if !is_scared_p {
                let sp_sc = find_species(&p.lead_kind).map_or(18.0, |s| s.gui_scale) * 0.52;
                let _ = batch.entity(
                    &GuiEntity::kind(&p.lead_kind),
                    GuiEntityView::new(
                        [cx + 4.0, cy + 3.0, cx + 40.0, cy + ch - 3.0],
                        sp_sc,
                        0.08,
                        GuiEntityLook::Turned {
                            yaw: prog * 90.0 - 25.0,
                            pitch: 6.0,
                        },
                    ),
                );
                batch.text(trunc(&p.name, 11), [cx + 44.0, cy + 6.0], COL_CYAN, true);
                let star = if p.lead_shiny { "★" } else { "" };
                batch.text(
                    &format!("{star}{}", trunc(&p.lead_name, 10)),
                    [cx + 44.0, cy + 17.0],
                    if p.lead_shiny { COL_GOLD } else { COL_TEXT },
                    true,
                );
                batch.text(
                    &format!("Nv.{} · 🛡 DEF", p.lead_level),
                    [cx + 44.0, cy + 28.0],
                    COL_EMERALD,
                    true,
                );
            } else {
                // Scared / No-Beast defensive stance card (Sword or Bare Fists + Huddled badge!)
                let icon = if p.stance == 1 { "⚔" } else { "✊" };
                let stance_lbl = if p.stance == 1 { "ESPADA LISTA" } else { "A PUÑO LIMPIO" };
                batch.text(icon, [cx + 12.0, cy + ch * 0.34], COL_GOLD, true);
                batch.text(trunc(&p.name, 11), [cx + 30.0, cy + 6.0], COL_TEXT, true);
                batch.text(stance_lbl, [cx + 30.0, cy + 17.0], COL_CRIMSON, true);
                let sub = if p.huddled { "⚡ JUNTOS" } else { "⚠ SIN BESTIA" };
                batch.text(sub, [cx + 30.0, cy + 28.0], COL_GOLD, true);
            }
        }
    }
}

// === Cinematic Overlay 2: Capture Shake & Smash Victory/PC Card ===
fn render_capture_overlay(
    batch: &mut dyn DrawContext,
    sw: f32,
    sh: f32,
    cap: &CaptureCinematicPacket,
    left: u16,
    total: u16,
) {
    let prog = 1.0 - (f32::from(left) / f32::from(total.max(1)));
    let ball_col = match cap.ball_kind {
        1 => COL_CYAN,
        2 => COL_VIOLET,
        3 => 0xFF81_8CF8,
        _ => COL_CRIMSON,
    };

    if cap.stage == 0 {
        // Dramatic thin cinema letterbox + bottom Smash capture status bar + 3 pulsing shake orbs!
        let bh = (sh * 0.09).clamp(18.0, 28.0);
        batch.fill([0.0, 0.0, sw, bh], 0xDC06_0913);
        batch.fill([0.0, sh - bh - 16.0, sw, bh + 16.0], 0xDC06_0913);
        batch.fill([0.0, sh - bh - 16.0, sw, 2.0], ball_col);

        let title = format!("CAPTURANDO A {}...", cap.target_name.to_uppercase());
        let tw = batch.text_width(&title);
        batch.text(&title, [(sw - tw) * 0.5, sh - bh - 9.0], COL_TEXT, true);

        // 3 animated shake pips!
        let dot_y = sh - bh + 4.0;
        let pulse = (prog * std::f32::consts::TAU).sin() * 2.0;
        for s in 1..=3u8 {
            let dx = sw * 0.5 + (f32::from(s) - 2.0) * 20.0;
            let active = s <= cap.shakes;
            let col = if active { ball_col } else { 0x6647_5569 };
            let off = if s == cap.shakes { pulse } else { 0.0 };
            draw_slant(batch, [dx - 5.0 + off, dot_y, 10.0, 6.0], 2.0, col);
        }
    } else if cap.stage == 1 || cap.stage == 2 {
        // Smash Bros Ultimate Victory Splash Card!
        let dest_col = if cap.stage == 2 { COL_CYAN } else { COL_GOLD };
        let cw = 236.0_f32.min(sw - 24.0);
        let ch = 64.0;
        let cx = (sw - cw) * 0.5;
        let cy = sh * 0.14;
        // Dramatic diagonal energy slash behind the card
        batch.quad(
            [
                [0.0, cy + 16.0],
                [sw, cy + 4.0],
                [sw, cy + ch - 4.0],
                [0.0, cy + ch - 16.0],
            ],
            (dest_col & 0x00FF_FFFF) | 0x3300_0000,
        );
        draw_smash_card(batch, [cx, cy, cw, ch], true, false, dest_col);
        let sp_sc = find_species(&cap.target_kind).map_or(18.0, |s| s.gui_scale) * 0.62;
        let _ = batch.entity(
            &GuiEntity::kind(&cap.target_kind),
            GuiEntityView::new(
                [cx + 8.0, cy + 6.0, cx + 56.0, cy + ch - 6.0],
                sp_sc,
                0.08,
                GuiEntityLook::Turned {
                    yaw: prog * 180.0 - 30.0,
                    pitch: 8.0,
                },
            ),
        );
        let hdr = if cap.shiny { "★ ¡SHINY CAPTURADO! ★" } else { "✦ ¡CAPTURADO! ✦" };
        batch.text(hdr, [cx + 64.0, cy + 10.0], dest_col, true);
        batch.text(&cap.target_name, [cx + 64.0, cy + 25.0], COL_TEXT, true);
        let dest = if cap.stage == 2 {
            format!("💻 ENVIADO A CAJA PC #{}", cap.slot_or_pc)
        } else {
            format!("★ AÑADIDO AL EQUIPO #{}", cap.slot_or_pc)
        };
        batch.text(&dest, [cx + 64.0, cy + 42.0], COL_EMERALD, true);
    } else {
        // Escaped brief Smash flash
        let w = 196.0;
        let x = (sw - w) * 0.5;
        let y = sh * 0.16;
        draw_slant(batch, [x, y, w, 28.0], 5.0, 0xEA2B_0912);
        batch.fill([x + 5.0, y, w - 5.0, 2.0], COL_CRIMSON);
        let msg = format!("✕ {} SE ESCAPÓ", trunc(&cap.target_name, 14));
        let tw = batch.text_width(&msg);
        batch.text(&msg, [x + (w - tw) * 0.5, y + 6.0], COL_CRIMSON, true);
        let sub = "¡Debilítalo más antes de lanzar!";
        let sw2 = batch.text_width(sub);
        batch.text(sub, [x + (w - sw2) * 0.5, y + 17.0], COL_MUTED, false);
    }
}

// === Cinematic Overlay 3: Smash Bros Ultimate 1v1 Duel "VS" Clash! ===
fn render_vs_banner_overlay(
    batch: &mut dyn DrawContext,
    sw: f32,
    sh: f32,
    vs: &VsBannerPacket,
    left: u16,
) {
    let prog = 1.0 - (f32::from(left) / 56.0);
    let cy = sh * 0.28;
    let bh = 86.0;
    let mid = sw * 0.5;

    // Dramatic diagonal Red vs Blue Smash split!
    batch.quad(
        [[0.0, cy], [mid + 12.0, cy], [mid - 12.0, cy + bh], [0.0, cy + bh]],
        0xDD8C_1124,
    );
    batch.quad(
        [[mid + 12.0, cy], [sw, cy], [sw, cy + bh], [mid - 12.0, cy + bh]],
        0xDD0D_3B82,
    );
    // Razor white-gold diagonal lightning seam
    batch.quad(
        [[mid + 10.0, cy - 6.0], [mid + 16.0, cy - 6.0], [mid - 8.0, cy + bh + 6.0], [mid - 14.0, cy + bh + 6.0]],
        COL_GOLD,
    );

    // Left fighter 3D + label
    if !vs.left_kind.is_empty() {
        let sc = find_species(&vs.left_kind).map_or(20.0, |s| s.gui_scale) * 0.80;
        let _ = batch.entity(
            &GuiEntity::kind(&vs.left_kind),
            GuiEntityView::new(
                [mid - 165.0, cy + 4.0, mid - 95.0, cy + bh - 4.0],
                sc,
                0.08,
                GuiEntityLook::Turned { yaw: -35.0 + prog * 30.0, pitch: 6.0 },
            ),
        );
    }
    batch.text(&vs.left_player, [mid - 90.0, cy + 20.0], COL_GOLD, true);
    batch.text(&vs.left_beast, [mid - 90.0, cy + 38.0], COL_TEXT, true);

    // Right fighter 3D + label
    if !vs.right_kind.is_empty() {
        let sc = find_species(&vs.right_kind).map_or(20.0, |s| s.gui_scale) * 0.80;
        let _ = batch.entity(
            &GuiEntity::kind(&vs.right_kind),
            GuiEntityView::new(
                [mid + 95.0, cy + 4.0, mid + 165.0, cy + bh - 4.0],
                sc,
                0.08,
                GuiEntityLook::Turned { yaw: 35.0 - prog * 30.0, pitch: 6.0 },
            ),
        );
    }
    batch.text(&vs.right_player, [mid + 24.0, cy + 20.0], COL_CYAN, true);
    batch.text(&vs.right_beast, [mid + 24.0, cy + 38.0], COL_TEXT, true);

    // Center "VS" Smash badge
    draw_slant(batch, [mid - 20.0, cy + bh * 0.5 - 12.0, 40.0, 24.0], 4.0, 0xFF0A_0D18);
    batch.text("⚡VS⚡", [mid - 14.0, cy + bh * 0.5 - 4.0], COL_GOLD, true);
}

// === Responsive Main 5-Tab Smash Bros Ultimate Screen & Dedicated Healing Machine Screen ===
struct Layout {
    px: f32,
    py: f32,
    pw: f32,
    ph: f32,
}

fn main_layout(sw: f32, sh: f32) -> Layout {
    let pw = (sw - 14.0).clamp(360.0, 504.0);
    let ph = (sh - 12.0).clamp(210.0, 296.0);
    Layout {
        px: (sw - pw) * 0.5,
        py: (sh - ph) * 0.5,
        pw,
        ph,
    }
}

fn tab_rects(l: &Layout) -> [(MainTab, [f32; 4]); 5] {
    let start_x = l.px + 72.0;
    let avail = (l.pw - 102.0).max(200.0);
    let gap = 3.0;
    let tw = (avail - gap * 4.0) / 5.0;
    let tabs = [
        MainTab::Team,
        MainTab::PcBox,
        MainTab::Bestiary,
        MainTab::Recipes,
        MainTab::Guide,
    ];
    let mut out = [(MainTab::Team, [0.0; 4]); 5];
    for (i, t) in tabs.iter().enumerate() {
        out[i] = (*t, [start_x + (i as f32) * (tw + gap), l.py + 4.0, tw, 18.0]);
    }
    out
}

pub fn render_screen_post(host: &dyn ClientHost, batch: &mut dyn DrawContext, mouse: [f32; 2]) {
    let [sw, sh] = batch.size();
    let (mode, cs) = {
        let mut st = state().lock().unwrap();
        st.last_screen_size = [sw, sh];
        (st.screen_mode, st.clone_for_render())
    };

    // Detect hover transitions so UI hover click plays crisply once per widget!
    let hover_id = compute_hover_id(mode, sw, sh, mouse, &cs);
    {
        let mut st = state().lock().unwrap();
        if hover_id != 0 && hover_id != st.last_hover_id {
            let sp = SoundPlay::ui("poke_beasts:ui.hover").with_volume(0.30).with_pitch(1.06);
            let _ = host.play_local_sound(&sp, 0);
        }
        st.last_hover_id = hover_id;
    }

    if mode == ScreenMode::HealingMachine {
        render_heal_machine_screen(batch, sw, sh, mouse, &cs);
        return;
    }

    // Smash Ultimate dark arena backdrop
    batch.fill_gradient([0.0, 0.0, sw, sh], 0xC804_0710, 0xDC0A_0F20);

    let l = main_layout(sw, sh);
    draw_smash_panel(
        batch,
        [l.px, l.py, l.pw, l.ph],
        Some(("poke_beasts:gui/smash_bg", [0.0, 0.0, 256.0, 144.0])),
        COL_CYAN,
        Some(COL_CRIMSON),
    );

    // Top Smash Header Bar
    batch.fill([l.px + 1.0, l.py + 2.0, l.pw - 2.0, 22.0], 0xE209_0F20);
    draw_slant(batch, [l.px + 4.0, l.py + 4.0, 62.0, 18.0], 4.0, COL_CRIMSON);
    batch.text("POKEBEAST", [l.px + 10.0, l.py + 9.0], 0xFFFF_FFFF, true);

    let trects = tab_rects(&l);
    let compact = l.pw < 445.0;
    let tab_labels = [
        (if compact { format!("EQUIP({})", cs.party.len()) } else { format!("LUCHADORES({})", cs.party.len()) }, COL_EMERALD),
        (if compact { format!("PC({})", cs.pc.len()) } else { format!("CAJA PC({})", cs.pc.len()) }, COL_CYAN),
        (if compact { format!("DEX {}/{}", cs.caught.len(), SPECIES.len()) } else { format!("BESTIARIO {}", cs.caught.len()) }, COL_GOLD),
        ("RECETAS".to_owned(), COL_ORANGE),
        ("GUÍA".to_owned(), COL_VIOLET),
    ];
    for (i, (t, r)) in trects.iter().enumerate() {
        draw_smash_tab(batch, *r, &tab_labels[i].0, tab_labels[i].1, cs.tab == *t, in_rect(mouse, *r));
    }

    let close_r = [l.px + l.pw - 24.0, l.py + 4.0, 19.0, 18.0];
    draw_smash_btn(batch, close_r, "×", COL_CRIMSON, in_rect(mouse, close_r), true);

    let by = l.py + 27.0;
    let bh = l.ph - 32.0;

    match cs.tab {
        MainTab::Team => render_tab_team(batch, &l, by, bh, mouse, &cs),
        MainTab::PcBox => render_tab_pc(batch, &l, by, bh, mouse, &cs),
        MainTab::Bestiary => render_tab_bestiary(batch, &l, by, bh, mouse, &cs),
        MainTab::Recipes => render_tab_recipes(batch, &l, by, bh, mouse, &cs),
        MainTab::Guide => render_tab_guide(batch, &l, by, bh),
    }
}

fn render_tab_team(
    batch: &mut dyn DrawContext,
    l: &Layout,
    by: f32,
    bh: f32,
    mouse: [f32; 2],
    cs: &ClientStateRender,
) {
    let left_w = (l.pw * 0.43).clamp(164.0, 214.0);
    let card_w = (left_w - 5.0) * 0.5;
    let card_h = ((bh - 10.0) / 3.0).floor().max(54.0);

    for slot in 0..MAX_PARTY {
        let col = (slot % 2) as f32;
        let row = (slot / 2) as f32;
        let r = [l.px + 8.0 + col * (card_w + 5.0), by + 2.0 + row * (card_h + 4.0), card_w, card_h];
        let sel = slot == cs.selected_slot;
        let hov = in_rect(mouse, r);
        if let Some(b) = cs.party.get(slot) {
            let ac = if b.shiny { COL_GOLD } else { b.element().color() };
            draw_smash_card(batch, r, sel, hov, ac);
            let sp_sc = find_species(&b.kind).map_or(17.0, |s| s.gui_scale) * (card_h / 128.0);
            let _ = batch.entity(
                &make_gui_entity(&b.kind, &b.variant),
                GuiEntityView::new(
                    [r[0] + 4.0, r[1] + 4.0, r[0] + 36.0, r[1] + card_h - 12.0],
                    sp_sc,
                    0.06,
                    GuiEntityLook::Turned {
                        yaw: ((cs.tick as f32) * 1.15 + (slot as f32) * 45.0) % 360.0,
                        pitch: 6.0,
                    },
                ),
            );
            let star = if b.shiny { "★" } else { "" };
            batch.text(&format!("{star}{}", trunc(&b.name, 7)), [r[0] + 38.0, r[1] + 6.0], if b.shiny { COL_GOLD } else { COL_TEXT }, true);
            batch.text(&format!("Nv.{}", b.level), [r[0] + 38.0, r[1] + 17.0], COL_CYAN, true);
            let (st_txt, st_col) = if b.is_fainted() {
                ("KO", COL_CRIMSON)
            } else if b.active {
                ("ACTIVO", COL_EMERALD)
            } else {
                ("LISTO", COL_MUTED)
            };
            batch.text(st_txt, [r[0] + 38.0, r[1] + 28.0], st_col, true);
            draw_bar(
                batch,
                [r[0] + 5.0, r[1] + card_h - 10.0, r[2] - 10.0, 6.0],
                b.hp / b.max_hp.max(1.0),
                if b.is_fainted() { COL_CRIMSON } else { COL_EMERALD },
                0xFF15_803D,
            );
        } else {
            draw_smash_card(batch, r, false, false, 0x6633_4155);
            batch.text("— Vacío —", [r[0] + (r[2] - 42.0) * 0.5, r[1] + card_h * 0.42], 0xFF47_5569, false);
        }
    }

    // Right Showcase & Smash Fighter Controls
    let rx = l.px + left_w + 14.0;
    let rw = l.pw - left_w - 22.0;
    let rbox = [rx, by + 2.0, rw, bh - 4.0];
    draw_smash_panel(batch, rbox, None, COL_BORDER, None);

    if let Some(b) = cs.party.get(cs.selected_slot) {
        let el = b.element();
        let ac = if b.shiny { COL_GOLD } else { el.color() };
        let top_h = (bh * 0.44).clamp(78.0, 112.0);
        let vw = (rw * 0.36).clamp(70.0, 96.0);

        // 3D Interactive Fighter Showcase (tracks mouse!)
        let view_r = [rx + 6.0, by + 7.0, vw, top_h - 4.0];
        batch.fill_gradient(view_r, 0xEE07_0C18, 0xEE15_223D);
        draw_border(batch, view_r, ac);
        let sp_sc = find_species(&b.kind).map_or(22.0, |s| s.gui_scale) * (top_h / 106.0);
        let _ = batch.entity(
            &make_gui_entity(&b.kind, &b.variant),
            GuiEntityView::new(
                [view_r[0], view_r[1], view_r[0] + view_r[2], view_r[1] + view_r[3]],
                sp_sc,
                0.08,
                GuiEntityLook::At(mouse),
            ),
        );

        // Right Fighter Stats & Visual Comparison Bars
        let ix = rx + vw + 12.0;
        let iw = rw - vw - 18.0;
        let star = if b.shiny { "★ " } else { "" };
        batch.text(&format!("{star}{}", trunc(&b.name, 14)), [ix, by + 8.0], ac, true);
        batch.text(
            &format!("Nv.{} {} · {}", b.level, b.rank_badge(), el.label()),
            [ix, by + 19.0],
            COL_TEXT,
            true,
        );
        batch.text(&format!("{} · {}", b.nature.label(), b.mount_kind().label()), [ix, by + 29.0], COL_MUTED, false);

        // Visual stat comparison bars (HP, ATQ, VEL)!
        let bar_x = ix + 24.0;
        let bar_w = (iw - 26.0).max(40.0);
        batch.text("HP", [ix, by + 40.0], COL_EMERALD, true);
        draw_bar(batch, [bar_x, by + 41.0, bar_w, 5.0], (b.max_hp / 160.0).clamp(0.08, 1.0), COL_EMERALD, 0xFF15_803D);
        batch.text("ATQ", [ix, by + 49.0], COL_CRIMSON, true);
        draw_bar(batch, [bar_x, by + 50.0, bar_w, 5.0], (b.atk / 32.0).clamp(0.08, 1.0), COL_CRIMSON, 0xFFB9_1C1C);
        let vel: f32 = match b.mount_kind() {
            MountKind::Flying => 1.38,
            MountKind::FastGround => 1.28,
            MountKind::Aquatic => 1.20,
            MountKind::Ground => 1.05,
        } * b.nature.speed_mult();
        batch.text("VEL", [ix, by + 58.0], COL_CYAN, true);
        draw_bar(batch, [bar_x, by + 59.0, bar_w, 5.0], (vel / 1.65_f32).clamp(0.12, 1.0), COL_CYAN, 0xFF02_84C7);

        batch.text(&format!("✦ {}", trunc(b.ability().name(), 15)), [ix, by + 68.0], COL_GOLD, true);

        // Nickname editor / Rename button right below top block
        let nick_y = by + top_h + 6.0;
        let nick_r = [rx + 6.0, nick_y, rw - 58.0, 16.0];
        let up_r = [rx + rw - 48.0, nick_y, 20.0, 16.0];
        let dn_r = [rx + rw - 26.0, nick_y, 20.0, 16.0];
        if cs.editing_name {
            batch.fill(nick_r, 0xFF0A_1224);
            draw_border(batch, nick_r, COL_GOLD);
            batch.text(&format!("{}_", cs.name_buf), [nick_r[0] + 4.0, nick_r[1] + 4.0], COL_GOLD, true);
        } else {
            draw_smash_btn(batch, nick_r, "✎ Cambiar Apodo", COL_CYAN, in_rect(mouse, nick_r), true);
        }
        draw_smash_btn(batch, up_r, "▲", COL_BORDER, in_rect(mouse, up_r), cs.selected_slot > 0);
        draw_smash_btn(batch, dn_r, "▼", COL_BORDER, in_rect(mouse, dn_r), cs.selected_slot + 1 < cs.party.len());

        // Compact Responsive Action Rows (4 rows always fit!)
        let rem_h = (bh - (top_h + 28.0)).max(72.0);
        let rh = ((rem_h - 12.0) / 4.0).clamp(15.0, 21.0);
        let r1 = nick_y + 19.0;
        let r2 = r1 + rh + 3.0;
        let r3 = r2 + rh + 3.0;
        let r4 = r3 + rh + 3.0;

        let btn_w = (rw - 16.0) * 0.5;
        let ow = (rw - 20.0) / 3.0;

        let b_dep = [rx + 6.0, r1, btn_w, rh];
        let b_mnt = [rx + 10.0 + btn_w, r1, btn_w, rh];
        draw_smash_btn(
            batch,
            b_dep,
            if b.active { "Guardar [G]" } else { "Sacar [G]" },
            if b.active { COL_GOLD } else { COL_EMERALD },
            in_rect(mouse, b_dep),
            !b.is_fainted(),
        );
        draw_smash_btn(batch, b_mnt, "Montar [M]", COL_CYAN, in_rect(mouse, b_mnt), !b.is_fainted());

        let b_atk = [rx + 6.0, r2, ow, rh];
        let b_def = [rx + 10.0 + ow, r2, ow, rh];
        let b_sty = [rx + 14.0 + ow * 2.0, r2, ow, rh];
        draw_smash_btn(batch, b_atk, "⚔ Atq", COL_CRIMSON, b.order == BeastOrder::Attack || in_rect(mouse, b_atk), true);
        draw_smash_btn(batch, b_def, "🛡 Def", COL_CYAN, b.order == BeastOrder::Defend || in_rect(mouse, b_def), true);
        draw_smash_btn(batch, b_sty, "✋ Quieto", COL_GOLD, b.order == BeastOrder::Stay || in_rect(mouse, b_sty), true);

        let b_pc = [rx + 6.0, r3, btn_w, rh];
        let b_rel = [rx + 10.0 + btn_w, r3, btn_w, rh];
        draw_smash_btn(batch, b_pc, "💻 A Caja PC", COL_CYAN, in_rect(mouse, b_pc), cs.pc.len() < MAX_PC);
        draw_smash_btn(batch, b_rel, "✕ Liberar", COL_CRIMSON, in_rect(mouse, b_rel), true);

        let b_l = [rx + 6.0, r4, btn_w, rh];
        let b_r = [rx + 10.0 + btn_w, r4, btn_w, rh];
        if !cs.incoming_trade.is_empty() {
            draw_smash_btn(batch, b_l, "✓ Aceptar Trade", COL_EMERALD, in_rect(mouse, b_l), true);
            draw_smash_btn(batch, b_r, "✕ Rechazar", COL_CRIMSON, in_rect(mouse, b_r), true);
        } else if !cs.incoming_duel.is_empty() {
            draw_smash_btn(batch, b_l, "⚔ Aceptar Duelo", COL_GOLD, in_rect(mouse, b_l), true);
            draw_smash_btn(batch, b_r, "✕ Rechazar", COL_CRIMSON, in_rect(mouse, b_r), true);
        } else if let Some(peer) = cs.peers.first() {
            draw_smash_btn(batch, b_l, &format!("⇄ {}", trunc(peer, 9)), COL_CYAN, in_rect(mouse, b_l), true);
            draw_smash_btn(batch, b_r, &format!("⚔ {}", trunc(peer, 9)), COL_VIOLET, in_rect(mouse, b_r), true);
        } else {
            batch.text("✚ Cura solo en Máquina de Curación", [rx + 8.0, r4 + 4.0], COL_MUTED, false);
        }
    } else {
        batch.text("¡Lanza una Esfera a un animal o monstruo!", [rx + 12.0, by + 68.0], COL_CYAN, true);
        batch.text("Revisa la pestaña RECETAS para ver", [rx + 12.0, by + 84.0], COL_MUTED, false);
        batch.text("cómo fabricar Esferas, Armas y Máquinas.", [rx + 12.0, by + 96.0], COL_MUTED, false);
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
        &format!("CAJA PC · Pág {}/3 · Capturas >6 llegan aquí (clic para mover al Equipo)", cs.pc_page + 1),
        [l.px + 10.0, by + 3.0],
        COL_CYAN,
        true,
    );

    let cw = (l.pw - 32.0) / 4.0;
    let ch = ((bh - 40.0) / 3.0).floor().max(48.0);
    for i in 0..per_page {
        let col = (i % 4) as f32;
        let row = (i / 4) as f32;
        let r = [l.px + 10.0 + col * (cw + 4.0), by + 16.0 + row * (ch + 4.0), cw, ch];
        let idx = start + i;
        if let Some(b) = cs.pc.get(idx) {
            let ac = if b.shiny { COL_GOLD } else { b.element().color() };
            draw_smash_card(batch, r, in_rect(mouse, r), false, ac);
            let sp_sc = find_species(&b.kind).map_or(15.0, |s| s.gui_scale) * (ch / 128.0);
            let _ = batch.entity(
                &make_gui_entity(&b.kind, &b.variant),
                GuiEntityView::new(
                    [r[0] + 3.0, r[1] + 4.0, r[0] + 34.0, r[1] + ch - 4.0],
                    sp_sc,
                    0.08,
                    GuiEntityLook::Turned { yaw: 24.0, pitch: 8.0 },
                ),
            );
            batch.text(trunc(&b.name, 8), [r[0] + 36.0, r[1] + 6.0], if b.shiny { COL_GOLD } else { COL_TEXT }, true);
            batch.text(&format!("Nv.{}", b.level), [r[0] + 36.0, r[1] + 18.0], COL_CYAN, false);
            batch.text(&format!("HP {:.0}", b.hp), [r[0] + 36.0, r[1] + 29.0], COL_MUTED, false);
            batch.text("→ Equipo", [r[0] + 36.0, r[1] + ch - 12.0], COL_EMERALD, true);
        } else {
            draw_smash_card(batch, r, false, false, 0x442D_4066);
            batch.text("Vacío", [r[0] + (cw - 24.0) * 0.5, r[1] + ch * 0.42], 0xFF33_4155, false);
        }
    }

    let py = by + bh - 18.0;
    let prev_r = [l.px + 10.0, py, 78.0, 16.0];
    let next_r = [l.px + l.pw - 88.0, py, 78.0, 16.0];
    draw_smash_btn(batch, prev_r, "◀ Ant", COL_CYAN, in_rect(mouse, prev_r), cs.pc_page > 0);
    draw_smash_btn(batch, next_r, "Sig ▶", COL_CYAN, in_rect(mouse, next_r), cs.pc_page < 2);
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
            "BESTIARIO 3D · Descubiertos: {}/{} · Pág {}/{}",
            cs.caught.len(),
            SPECIES.len(),
            page + 1,
            total_pages
        ),
        [l.px + 10.0, by + 3.0],
        COL_GOLD,
        true,
    );

    let cw = (l.pw - 32.0) / 4.0;
    let ch = ((bh - 40.0) / 3.0).floor().max(48.0);
    for i in 0..per_page {
        let Some(sp) = SPECIES.get(start + i) else { break };
        let col = (i % 4) as f32;
        let row = (i / 4) as f32;
        let r = [l.px + 10.0 + col * (cw + 4.0), by + 16.0 + row * (ch + 4.0), cw, ch];
        let caught = cs.caught.contains(sp.id);
        let ac = if caught { sp.element.color() } else { 0x6647_5569 };
        draw_smash_card(batch, r, caught, in_rect(mouse, r), ac);

        let _ = batch.entity(
            &GuiEntity::kind(sp.id),
            GuiEntityView::new(
                [r[0] + 3.0, r[1] + 4.0, r[0] + 34.0, r[1] + ch - 4.0],
                sp.gui_scale * (ch / 128.0),
                0.08,
                GuiEntityLook::Turned {
                    yaw: ((cs.tick as f32) * 1.2 + (i as f32) * 28.0) % 360.0,
                    pitch: 6.0,
                },
            ),
        );
        let badge = if sp.is_custom { "★" } else { "" };
        batch.text(&format!("{badge}{}", trunc(sp.name, 8)), [r[0] + 36.0, r[1] + 6.0], if caught { COL_TEXT } else { COL_MUTED }, true);
        batch.text(sp.element.label(), [r[0] + 36.0, r[1] + 17.0], sp.element.color(), false);
        batch.text(sp.mount.label(), [r[0] + 36.0, r[1] + 27.0], COL_CYAN, false);
        batch.text(
            if caught { "✓ ATRAP" } else { "○ Salvaje" },
            [r[0] + 36.0, r[1] + ch - 12.0],
            if caught { COL_EMERALD } else { 0xFF64_748B },
            true,
        );
    }

    let py = by + bh - 18.0;
    let prev_r = [l.px + 10.0, py, 78.0, 16.0];
    let next_r = [l.px + l.pw - 88.0, py, 78.0, 16.0];
    draw_smash_btn(batch, prev_r, "◀ Ant", COL_GOLD, in_rect(mouse, prev_r), page > 0);
    draw_smash_btn(batch, next_r, "Sig ▶", COL_GOLD, in_rect(mouse, next_r), page + 1 < total_pages);
}

// === Tab 4: Visual 3x3 Recipe Book (ALL 20 PokeBeasts Recipes with REAL 3D Item Icons!) ===
struct RecipeSpec {
    title: &'static str,
    count: u8,
    desc1: &'static str,
    desc2: &'static str,
    ingredients: &'static str,
    grid: [char; 9],
    result_code: char,
}

const RECIPES: &[RecipeSpec] = &[
    RecipeSpec {
        title: "Esfera de Captura",
        count: 4,
        desc1: "Captura animales y monstruos debilitados.",
        desc2: "Lánzala con clic derecho.",
        ingredients: "Tinte Rojo + Hierro + Redstone",
        grid: [' ', 'R', ' ', 'I', 'A', 'I', ' ', 'I', ' '],
        result_code: '0',
    },
    RecipeSpec {
        title: "Super Esfera",
        count: 2,
        desc1: "x1.65 probabilidad de captura.",
        desc2: "Ideal para animales grandes y monstruos.",
        ingredients: "Lapislázuli + Oro + Esfera Captura",
        grid: [' ', 'L', ' ', 'G', '0', 'G', ' ', 'G', ' '],
        result_code: '1',
    },
    RecipeSpec {
        title: "Esfera Oscura",
        count: 2,
        desc1: "x2.2 probabilidad a monstruos y de noche.",
        desc2: "Esencial para Jefes Alfa y criaturas nocturnas.",
        ingredients: "Obsidiana + Perla Ender + Super Esfera",
        grid: [' ', 'O', ' ', 'E', '1', 'E', ' ', 'O', ' '],
        result_code: '2',
    },
    RecipeSpec {
        title: "Master Esfera",
        count: 2,
        desc1: "100% captura garantizada siempre.",
        desc2: "Úsala en Fénix, Dragón Cristal o Shinies.",
        ingredients: "Diamante + Amatista + Super Esfera",
        grid: [' ', 'D', ' ', 'M', '1', 'M', ' ', 'D', ' '],
        result_code: '3',
    },
    RecipeSpec {
        title: "Máquina de Curación",
        count: 1,
        desc1: "ÚNICO modo de curar al equipo (1-6).",
        desc2: "Colócala y clic derecho (PC no se cura).",
        ingredients: "Hierro + Cristal + Bloque Redstone + Diamante",
        grid: ['I', 'C', 'I', 'B', 'D', 'B', 'I', 'I', 'I'],
        result_code: '4',
    },
    RecipeSpec {
        title: "Libro de Recetas",
        count: 1,
        desc1: "Abre esta guía visual con clic derecho.",
        desc2: "Todas las recetas también están en tu Mesa.",
        ingredients: "Redstone + Papel + Libro",
        grid: [' ', 'A', ' ', 'P', 'K', 'P', ' ', 'P', ' '],
        result_code: '5',
    },
    RecipeSpec {
        title: "Silbato de Bestias",
        count: 1,
        desc1: "Abre el menú PokeBeasts sin usar teclado.",
        desc2: "También puedes pulsar [R] en cualquier lugar.",
        ingredients: "Oro + Amatista + Hilo",
        grid: [' ', 'G', ' ', 'G', 'M', 'G', ' ', 'S', ' '],
        result_code: '6',
    },
    RecipeSpec {
        title: "Montura de Bestias",
        count: 1,
        desc1: "Clic derecho a tu compañero para montarlo.",
        desc2: "Control total 100% manual (o tecla [M]).",
        ingredients: "Cuero + Oro + Amatista + Hierro",
        grid: ['U', 'U', 'U', 'G', 'M', 'G', 'I', ' ', 'I'],
        result_code: '7',
    },
    RecipeSpec {
        title: "Caramelo de XP",
        count: 4,
        desc1: "Da +180 XP al instante a tu compañero.",
        desc2: "Sube a Nv.20 (Alfa) y Nv.40 (Legendario).",
        ingredients: "Azúcar + Lapislázuli",
        grid: [' ', 'Z', ' ', 'Z', 'L', 'Z', ' ', 'Z', ' '],
        result_code: '8',
    },
    RecipeSpec {
        title: "Látigo de Domador",
        count: 1,
        desc1: "Debilita enemigos dejándolos en 1 HP.",
        desc2: "Nunca mata: captura fácil sin accidentes.",
        ingredients: "Hilo + Cuero",
        grid: [' ', ' ', 'S', ' ', 'U', 'S', 'U', ' ', ' '],
        result_code: '9',
    },
    RecipeSpec {
        title: "Espada Alfa",
        count: 1,
        desc1: "Marca objetivos: tus bestias hacen +25% daño.",
        desc2: "Arma cuerpo a cuerpo de alto daño.",
        ingredients: "Amatista + Diamante + Oro",
        grid: [' ', 'M', ' ', ' ', 'D', ' ', ' ', 'G', ' '],
        result_code: 'a',
    },
    RecipeSpec {
        title: "Báculo Astral",
        count: 1,
        desc1: "Dispara rayo arcano con clic derecho.",
        desc2: "Reduce 35% el cooldown de habilidades [B].",
        ingredients: "Amatista + Vara de Blaze",
        grid: [' ', 'M', 'M', ' ', 'F', 'M', 'F', ' ', ' '],
        result_code: 'b',
    },
    RecipeSpec {
        title: "Gorra Entrenador",
        count: 1,
        desc1: "+15% Captura y muestra % en barras.",
        desc2: "Parte del Set Entrenador Élite.",
        ingredients: "Lana Roja + Cuero",
        grid: ['W', 'W', 'W', 'U', ' ', 'U', ' ', ' ', ' '],
        result_code: 'c',
    },
    RecipeSpec {
        title: "Chaqueta Entrenador",
        count: 1,
        desc1: "+20% Vida Máxima a tus compañeros.",
        desc2: "Parte del Set Entrenador Élite.",
        ingredients: "Lana Azul + Cuero + Oro",
        grid: ['Q', ' ', 'Q', 'U', 'U', 'U', 'U', 'G', 'U'],
        result_code: 'd',
    },
    RecipeSpec {
        title: "Pantalón Entrenador",
        count: 1,
        desc1: "+20% Velocidad de compañeros y monturas.",
        desc2: "Parte del Set Entrenador Élite.",
        ingredients: "Cuero + Hierro",
        grid: ['U', 'U', 'U', 'U', ' ', 'U', 'I', ' ', 'I'],
        result_code: 'e',
    },
    RecipeSpec {
        title: "Botas Entrenador",
        count: 1,
        desc1: "+20% Experiencia ganada en combate.",
        desc2: "Parte del Set Entrenador Élite.",
        ingredients: "Lana Roja + Cuero",
        grid: ['W', ' ', 'W', 'U', ' ', 'U', ' ', ' ', ' '],
        result_code: 'f',
    },
    RecipeSpec {
        title: "Corona Alfa",
        count: 1,
        desc1: "+35% ATQ Bestias, +20% Cap, +25% Hab.",
        desc2: "Pieza endgame del Set Campeón Alfa.",
        ingredients: "Oro + Amatista + Diamante",
        grid: ['G', 'M', 'G', 'D', 'D', 'D', ' ', ' ', ' '],
        result_code: 'g',
    },
    RecipeSpec {
        title: "Peto Campeón Alfa",
        count: 1,
        desc1: "+35% HP Bestias y Aura de Resistencia.",
        desc2: "Pieza endgame del Set Campeón Alfa.",
        ingredients: "Diamante + Amatista + Oro",
        grid: ['D', ' ', 'D', 'D', 'M', 'D', 'G', 'D', 'G'],
        result_code: 'h',
    },
    RecipeSpec {
        title: "Grebas Campeón Alfa",
        count: 1,
        desc1: "+35% Velocidad y -20% Cooldown [B].",
        desc2: "Pieza endgame del Set Campeón Alfa.",
        ingredients: "Diamante + Oro",
        grid: ['D', 'D', 'D', 'G', ' ', 'G', 'D', ' ', 'D'],
        result_code: 'i',
    },
    RecipeSpec {
        title: "Botas Campeón Alfa",
        count: 1,
        desc1: "+35% Experiencia para subir rápido a Nv.50.",
        desc2: "Pieza endgame del Set Campeón Alfa.",
        ingredients: "Oro + Diamante",
        grid: ['G', ' ', 'G', 'D', ' ', 'D', ' ', ' ', ' '],
        result_code: 'j',
    },
];

fn item_for_code(k: &ModKeys, code: char) -> Option<ItemKey> {
    match code {
        'I' => Some(k.v_iron),
        'G' => Some(k.v_gold),
        'D' => Some(k.v_diamond),
        'M' => Some(k.v_amethyst),
        'R' => Some(k.v_red_dye),
        'A' => Some(k.v_redstone),
        'B' => Some(k.v_redstone_block),
        'L' => Some(k.v_lapis),
        'O' => Some(k.v_obsidian),
        'E' => Some(k.v_ender_pearl),
        'S' => Some(k.v_string),
        'U' => Some(k.v_leather),
        'Z' => Some(k.v_sugar),
        'C' => Some(k.v_glass),
        'F' => Some(k.v_blaze_rod),
        'W' => Some(k.v_red_wool),
        'Q' => Some(k.v_blue_wool),
        'P' => Some(k.v_paper),
        'K' => Some(k.v_book),
        '0' => Some(k.capture_ball),
        '1' => Some(k.great_ball),
        '2' => Some(k.dark_ball),
        '3' => Some(k.master_ball),
        '4' => Some(k.healing_machine_item),
        '5' => Some(k.recipe_book),
        '6' => Some(k.whistle),
        '7' => Some(k.saddle),
        '8' => Some(k.xp_candy),
        '9' => Some(k.tamer_whip),
        'a' => Some(k.beast_blade),
        'b' => Some(k.astral_staff),
        'c' => Some(k.trainer_cap),
        'd' => Some(k.trainer_jacket),
        'e' => Some(k.trainer_pants),
        'f' => Some(k.trainer_boots),
        'g' => Some(k.alpha_crown),
        'h' => Some(k.alpha_chestplate),
        'i' => Some(k.alpha_leggings),
        'j' => Some(k.alpha_boots),
        _ => None,
    }
}

fn render_tab_recipes(
    batch: &mut dyn DrawContext,
    l: &Layout,
    by: f32,
    bh: f32,
    mouse: [f32; 2],
    cs: &ClientStateRender,
) {
    let keys = KEYS.get();
    let per_page = 10usize;
    let page = cs.recipe_page.min(1);
    let start = page * per_page;

    let left_w = (l.pw * 0.44).clamp(162.0, 212.0);
    let row_h = ((bh - 24.0) / (per_page as f32)).floor().clamp(15.0, 23.0);

    for i in 0..per_page {
        let idx = start + i;
        let Some(rec) = RECIPES.get(idx) else { break };
        let r = [l.px + 8.0, by + 2.0 + (i as f32) * (row_h + 1.0), left_w, row_h];
        let sel = idx == cs.recipe_idx;
        draw_smash_btn(batch, r, "", COL_ORANGE, sel || in_rect(mouse, r), true);
        if let Some(k) = keys
            && let Some(ik) = item_for_code(k, rec.result_code)
        {
            let isz = (row_h - 3.0).clamp(11.0, 15.0);
            let _ = batch.item(ik, [r[0] + 6.0, r[1] + (row_h - isz) * 0.5], isz);
        }
        batch.text(
            trunc(rec.title, 18),
            [r[0] + 24.0, r[1] + (row_h - 8.0) * 0.5],
            if sel { COL_GOLD } else { COL_TEXT },
            true,
        );
    }

    // Recipe page buttons (Page 1/2: Items & Weapons, Page 2/2: Armor Sets)
    let py = by + bh - 17.0;
    let p1 = [l.px + 8.0, py, (left_w - 4.0) * 0.5, 15.0];
    let p2 = [l.px + 12.0 + (left_w - 4.0) * 0.5, py, (left_w - 4.0) * 0.5, 15.0];
    draw_smash_btn(batch, p1, "1/2 Objetos", COL_ORANGE, page == 0 || in_rect(mouse, p1), true);
    draw_smash_btn(batch, p2, "2/2 Armaduras", COL_GOLD, page == 1 || in_rect(mouse, p2), true);

    // Right: Visual 3x3 Crafting Workbench!
    let rx = l.px + left_w + 14.0;
    let rw = l.pw - left_w - 22.0;
    draw_smash_panel(batch, [rx, by + 2.0, rw, bh - 4.0], None, COL_ORANGE, Some(COL_GOLD));

    let rec = &RECIPES[cs.recipe_idx.min(RECIPES.len() - 1)];
    batch.text(rec.title, [rx + 10.0, by + 10.0], COL_GOLD, true);
    batch.text(&format!("MESA DE CRAFTEO 3×3 (x{})", rec.count), [rx + 10.0, by + 22.0], COL_CYAN, false);

    // 3x3 Grid with custom recessed metallic texture + real 3D Minecraft item icons!
    let grid_sz = (bh * 0.46).clamp(78.0, 96.0);
    let gx = rx + 12.0;
    let gy = by + 36.0;
    if !batch.sprite("poke_beasts:gui/craft_grid", [0.0, 0.0, 96.0, 96.0], [gx, gy, grid_sz, grid_sz], None) {
        batch.fill([gx, gy, grid_sz, grid_sz], 0xEE10_1624);
        draw_border(batch, [gx, gy, grid_sz, grid_sz], COL_GOLD);
    }
    let cell = grid_sz / 3.0;
    let icon_sz = (cell - 8.0).clamp(14.0, 22.0);
    if let Some(k) = keys {
        for slot in 0..9 {
            let cx = gx + ((slot % 3) as f32) * cell + (cell - icon_sz) * 0.5;
            let cy = gy + ((slot / 3) as f32) * cell + (cell - icon_sz) * 0.5;
            if let Some(ik) = item_for_code(k, rec.grid[slot]) {
                let _ = batch.item(ik, [cx, cy], icon_sz);
            }
        }
    }

    // Golden Arrow + Output Slot
    let ax = gx + grid_sz + 10.0;
    let ay = gy + grid_sz * 0.5 - 4.0;
    batch.text("➜", [ax, ay], COL_GOLD, true);

    let out_sz = 38.0;
    let ox = ax + 18.0;
    let oy = gy + (grid_sz - out_sz) * 0.5;
    draw_smash_card(batch, [ox, oy, out_sz, out_sz], true, false, COL_GOLD);
    if let Some(k) = keys
        && let Some(ok) = item_for_code(k, rec.result_code)
    {
        let _ = batch.item(ok, [ox + 7.0, oy + 7.0], 24.0);
    }
    if rec.count > 1 {
        batch.text(&format!("x{}", rec.count), [ox + out_sz - 14.0, oy + out_sz - 10.0], COL_GOLD, true);
    }

    // Ingredient & Effect Notes
    let ty = gy + grid_sz + 10.0;
    batch.text("Ingredientes:", [rx + 10.0, ty], COL_ORANGE, true);
    batch.text(rec.ingredients, [rx + 10.0, ty + 12.0], COL_TEXT, false);
    batch.text(rec.desc1, [rx + 10.0, ty + 26.0], COL_EMERALD, true);
    batch.text(rec.desc2, [rx + 10.0, ty + 38.0], COL_MUTED, false);
}

fn render_tab_guide(batch: &mut dyn DrawContext, l: &Layout, by: f32, bh: f32) {
    let cw = (l.pw - 28.0) / 3.0;
    let ch = bh - 6.0;
    let step_y = ((ch - 26.0) / 9.5).clamp(13.0, 18.0);
    let cols = [
        (
            "CONTROLES Y MONTURAS",
            COL_CYAN,
            &[
                "[R] Menú Smash PokeBeasts",
                "[G] Sacar / Guardar bestia",
                "[V] Atacar al objetivo",
                "[B] Habilidad Especial",
                "[M] Montar / Volar (100% tuyo)",
                "[X] Cambio rápido Tag-Swap",
                "Voladoras: ESP↑ SHIFT↓",
                "CTRL = Turbo en toda montura",
                "Premios: carne/pescado/bayas",
            ][..],
        ),
        (
            "CAPTURA, JEFES Y NOCHE",
            COL_EMERALD,
            &[
                "Debilita con Látigo (1 HP)",
                "Lanza Esfera: cinemática 3D!",
                ">6 capturados → Caja PC auto",
                "CURACIÓN ÚNICA: Máquina de",
                "Curación (equipo 1-6, no PC)",
                "Jefes Alfa (aura morada): x1.5",
                "Radar arriba-derecha = Raros",
                "Noche: cinemática en grupo;",
                "sin bestia → espada o puños!",
            ][..],
        ),
        (
            "82 ESPECIES Y EQUIPO",
            COL_GOLD,
            &[
                "20 animales/monstruos 3D:",
                "Jirafa, León, Tigre, Oso,",
                "Tiburón, Orca, Gorila, Rino,",
                "Fénix, Zorro Ártico, Dragón...",
                "Sonidos únicos en cada uno!",
                "Efectividad: x1.5 / x0.75",
                "Espada Alfa: +25% daño aliado",
                "Set Élite / Set Campeón Alfa",
                "Ver RECETAS para craftearlos",
            ][..],
        ),
    ];

    for (i, (title, ac, lines)) in cols.iter().enumerate() {
        let rx = l.px + 8.0 + (i as f32) * (cw + 6.0);
        draw_smash_panel(batch, [rx, by + 3.0, cw, ch], None, *ac, Some(*ac));
        batch.text(title, [rx + 6.0, by + 10.0], *ac, true);
        for (li, line) in lines.iter().enumerate() {
            batch.text(line, [rx + 6.0, by + 24.0 + (li as f32) * step_y], COL_TEXT, false);
        }
    }
}

// === Dedicated Pokémon-Style Healing Machine 3D Screen ===
fn render_heal_machine_screen(
    batch: &mut dyn DrawContext,
    sw: f32,
    sh: f32,
    mouse: [f32; 2],
    cs: &ClientStateRender,
) {
    batch.fill_gradient([0.0, 0.0, sw, sh], 0xC403_0812, 0xDC07_1222);
    let pw = (sw - 22.0).clamp(360.0, 444.0);
    let ph = (sh - 18.0).clamp(198.0, 250.0);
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
    draw_smash_panel(
        batch,
        [px, py, pw, ph],
        Some(("poke_beasts:gui/heal_bg", [0.0, 0.0, 256.0, 144.0])),
        accent,
        Some(COL_CRIMSON),
    );

    batch.text("✚  MÁQUINA DE CURACIÓN POKÉCENTER", [px + 12.0, py + 8.0], COL_CRIMSON, true);
    batch.text("Solo equipo principal (1-6) · Caja PC no incluida", [px + 12.0, py + 19.0], COL_MUTED, false);

    let close_r = [px + pw - 24.0, py + 5.0, 18.0, 16.0];
    draw_smash_btn(batch, close_r, "×", COL_CRIMSON, in_rect(mouse, close_r), true);

    // 6 Glowing 3D Capsules (3x2 responsive grid)
    let cw = (pw - 36.0) / 3.0;
    let ch = ((ph - 74.0) / 2.0).floor().max(56.0);
    for slot in 0..MAX_PARTY {
        let col = (slot % 3) as f32;
        let row = (slot / 3) as f32;
        let r = [px + 10.0 + col * (cw + 8.0), py + 32.0 + row * (ch + 6.0), cw, ch];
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
            draw_smash_card(batch, r, healing || cs.heal_progress >= 100, false, pod_col);
            let sp_sc = find_species(&b.kind).map_or(17.0, |s| s.gui_scale) * (ch / 128.0);
            let _ = batch.entity(
                &make_gui_entity(&b.kind, &b.variant),
                GuiEntityView::new(
                    [r[0] + 4.0, r[1] + 4.0, r[0] + 40.0, r[1] + ch - 12.0],
                    sp_sc,
                    0.08,
                    GuiEntityLook::Turned {
                        yaw: ((cs.tick as f32) * if healing { 6.0 } else { 1.3 }) % 360.0,
                        pitch: 6.0,
                    },
                ),
            );
            batch.text(trunc(&b.name, 9), [r[0] + 42.0, r[1] + 7.0], COL_TEXT, true);
            batch.text(&format!("Nv.{}", b.level), [r[0] + 42.0, r[1] + 18.0], COL_CYAN, false);

            let base_r = (b.hp / b.max_hp.max(1.0)).clamp(0.0, 1.0);
            let prog = f32::from(cs.heal_progress) / 100.0;
            let shown_r = base_r + (1.0 - base_r) * prog;
            draw_bar(batch, [r[0] + 6.0, r[1] + ch - 11.0, r[2] - 12.0, 6.0], shown_r, COL_EMERALD, 0xFF15_803D);
            batch.text(
                if cs.heal_progress >= 100 {
                    "✓ 100%"
                } else if healing {
                    "Curando..."
                } else if b.is_fainted() {
                    "KO"
                } else {
                    "Listo"
                },
                [r[0] + 42.0, r[1] + 29.0],
                pod_col,
                true,
            );
        } else {
            draw_smash_card(batch, r, false, false, 0x442D_4066);
            batch.text("Cápsula vacía", [r[0] + (cw - 56.0) * 0.5, r[1] + ch * 0.42], 0xFF33_4155, false);
        }
    }

    let by = py + ph - 28.0;
    if healing {
        draw_bar(batch, [px + 12.0, by, pw - 24.0, 19.0], f32::from(cs.heal_progress) / 100.0, COL_GOLD, COL_EMERALD);
        let msg = format!("✚ CURANDO EQUIPO PRINCIPAL... {}%", cs.heal_progress);
        let tw = batch.text_width(&msg);
        batch.text(&msg, [px + (pw - tw) * 0.5, by + 5.5], 0xFFFF_FFFF, true);
    } else {
        let start_r = [px + 60.0, by, pw - 120.0, 20.0];
        let lbl = if cs.heal_progress >= 100 {
            "✓ ¡EQUIPO CURADO AL 100%!"
        } else {
            "▶ INICIAR CURACIÓN DEL EQUIPO"
        };
        draw_smash_btn(
            batch,
            start_r,
            lbl,
            COL_EMERALD,
            in_rect(mouse, start_r),
            !cs.party.is_empty() && cs.heal_progress < 100,
        );
    }
}

fn compute_hover_id(mode: ScreenMode, sw: f32, sh: f32, mouse: [f32; 2], cs: &ClientStateRender) -> u32 {
    if mode == ScreenMode::HealingMachine {
        let pw = (sw - 22.0).clamp(360.0, 444.0);
        let ph = (sh - 18.0).clamp(198.0, 250.0);
        let px = (sw - pw) * 0.5;
        let py = (sh - ph) * 0.5;
        if in_rect(mouse, [px + pw - 24.0, py + 5.0, 18.0, 16.0]) {
            return 900;
        }
        if in_rect(mouse, [px + 60.0, py + ph - 28.0, pw - 120.0, 20.0]) {
            return 901;
        }
        return 0;
    }
    let l = main_layout(sw, sh);
    if in_rect(mouse, [l.px + l.pw - 24.0, l.py + 4.0, 19.0, 18.0]) {
        return 1;
    }
    for (i, (_, r)) in tab_rects(&l).iter().enumerate() {
        if in_rect(mouse, *r) {
            return 10 + i as u32;
        }
    }
    let by = l.py + 27.0;
    let bh = l.ph - 32.0;
    match cs.tab {
        MainTab::Team => {
            let left_w = (l.pw * 0.43).clamp(164.0, 214.0);
            let card_w = (left_w - 5.0) * 0.5;
            let card_h = ((bh - 10.0) / 3.0).floor().max(54.0);
            for slot in 0..MAX_PARTY {
                let r = [l.px + 8.0 + ((slot % 2) as f32) * (card_w + 5.0), by + 2.0 + ((slot / 2) as f32) * (card_h + 4.0), card_w, card_h];
                if in_rect(mouse, r) && slot < cs.party.len() {
                    return 100 + slot as u32;
                }
            }
        }
        MainTab::Recipes => {
            let left_w = (l.pw * 0.44).clamp(162.0, 212.0);
            let row_h = ((bh - 24.0) / 10.0).floor().clamp(15.0, 23.0);
            for i in 0..10 {
                let r = [l.px + 8.0, by + 2.0 + (i as f32) * (row_h + 1.0), left_w, row_h];
                if in_rect(mouse, r) {
                    return 400 + i as u32;
                }
            }
        }
        _ => {}
    }
    0
}

// === Mouse & Keyboard Input on Custom Screens ===
pub fn on_screen_mouse_pressed(mouse: [f32; 2], button: i32) -> bool {
    if button != 0 {
        return false;
    }
    let mut cs = state().lock().unwrap();
    let [sw, sh] = cs.last_screen_size;

    if cs.screen_mode == ScreenMode::HealingMachine {
        let pw = (sw - 22.0).clamp(360.0, 444.0);
        let ph = (sh - 18.0).clamp(198.0, 250.0);
        let px = (sw - pw) * 0.5;
        let py = (sh - ph) * 0.5;
        let close_r = [px + pw - 24.0, py + 5.0, 18.0, 16.0];
        let start_r = [px + 60.0, py + ph - 28.0, pw - 120.0, 20.0];
        if in_rect(mouse, close_r) {
            cs.queue_sound("poke_beasts:ui.close", 0.50, 1.0);
            cs.close_screen_queued = true;
            return true;
        }
        if in_rect(mouse, start_r) && !cs.party.is_empty() && cs.heal_progress == 0 {
            cs.queue_sound("poke_beasts:ui.click", 0.65, 1.08);
            cs.queued_c2s.push(vec![OP_HEAL_MACHINE_START]);
            return true;
        }
        return true;
    }

    let l = main_layout(sw, sh);

    let close_r = [l.px + l.pw - 24.0, l.py + 4.0, 19.0, 18.0];
    if in_rect(mouse, close_r) {
        cs.editing_name = false;
        cs.queue_sound("poke_beasts:ui.close", 0.50, 1.0);
        cs.close_screen_queued = true;
        return true;
    }

    for (t, tr) in tab_rects(&l) {
        if in_rect(mouse, tr) {
            if cs.tab != t {
                cs.tab = t;
                cs.queue_sound("poke_beasts:ui.tab", 0.55, 1.0);
            }
            cs.editing_name = false;
            return true;
        }
    }

    let by = l.py + 27.0;
    let bh = l.ph - 32.0;

    match cs.tab {
        MainTab::Team => {
            let left_w = (l.pw * 0.43).clamp(164.0, 214.0);
            let card_w = (left_w - 5.0) * 0.5;
            let card_h = ((bh - 10.0) / 3.0).floor().max(54.0);
            for slot in 0..MAX_PARTY {
                let col = (slot % 2) as f32;
                let row = (slot / 2) as f32;
                let r = [l.px + 8.0 + col * (card_w + 5.0), by + 2.0 + row * (card_h + 4.0), card_w, card_h];
                if in_rect(mouse, r) && slot < cs.party.len() {
                    cs.selected_slot = slot;
                    cs.editing_name = false;
                    cs.queue_sound("poke_beasts:ui.click", 0.55, 1.05);
                    return true;
                }
            }
            if cs.selected_slot >= cs.party.len() {
                return true;
            }
            let sel = cs.selected_slot;
            let sel_u8 = sel as u8;
            let rx = l.px + left_w + 14.0;
            let rw = l.pw - left_w - 22.0;
            let top_h = (bh * 0.44).clamp(78.0, 112.0);
            let nick_y = by + top_h + 6.0;
            let nick_r = [rx + 6.0, nick_y, rw - 58.0, 16.0];
            let up_r = [rx + rw - 48.0, nick_y, 20.0, 16.0];
            let dn_r = [rx + rw - 26.0, nick_y, 20.0, 16.0];

            if in_rect(mouse, nick_r) {
                cs.editing_name = !cs.editing_name;
                if cs.editing_name {
                    cs.name_buf = cs.party[sel].name.clone();
                }
                cs.queue_sound("poke_beasts:ui.click", 0.50, 1.0);
                return true;
            }
            if in_rect(mouse, up_r) && sel > 0 {
                cs.queued_c2s.push(vec![OP_SWAP_PARTY, sel_u8, sel_u8 - 1]);
                cs.selected_slot -= 1;
                cs.queue_sound("poke_beasts:ui.click", 0.55, 1.15);
                return true;
            }
            if in_rect(mouse, dn_r) && sel + 1 < cs.party.len() {
                cs.queued_c2s.push(vec![OP_SWAP_PARTY, sel_u8, sel_u8 + 1]);
                cs.selected_slot += 1;
                cs.queue_sound("poke_beasts:ui.click", 0.55, 0.95);
                return true;
            }

            let rem_h = (bh - (top_h + 28.0)).max(72.0);
            let rh = ((rem_h - 12.0) / 4.0).clamp(15.0, 21.0);
            let r1 = nick_y + 19.0;
            let r2 = r1 + rh + 3.0;
            let r3 = r2 + rh + 3.0;
            let r4 = r3 + rh + 3.0;
            let btn_w = (rw - 16.0) * 0.5;
            let ow = (rw - 20.0) / 3.0;

            let b_dep = [rx + 6.0, r1, btn_w, rh];
            let b_mnt = [rx + 10.0 + btn_w, r1, btn_w, rh];
            if in_rect(mouse, b_dep) {
                cs.queued_c2s.push(vec![OP_TOGGLE_DEPLOY, sel_u8]);
                cs.queue_sound("poke_beasts:ui.click", 0.60, 1.0);
                return true;
            }
            if in_rect(mouse, b_mnt) {
                cs.queued_c2s.push(vec![OP_TOGGLE_MOUNT, sel_u8]);
                cs.queue_sound("poke_beasts:fx.smash_deploy", 0.60, 1.1);
                cs.close_screen_queued = true;
                return true;
            }
            let b_atk = [rx + 6.0, r2, ow, rh];
            let b_def = [rx + 10.0 + ow, r2, ow, rh];
            let b_sty = [rx + 14.0 + ow * 2.0, r2, ow, rh];
            if in_rect(mouse, b_atk) {
                cs.queued_c2s.push(vec![OP_SET_ORDER, sel_u8, BeastOrder::Attack as u8]);
                cs.queue_sound("poke_beasts:ui.click", 0.55, 1.1);
                return true;
            }
            if in_rect(mouse, b_def) {
                cs.queued_c2s.push(vec![OP_SET_ORDER, sel_u8, BeastOrder::Defend as u8]);
                cs.queue_sound("poke_beasts:ui.click", 0.55, 1.0);
                return true;
            }
            if in_rect(mouse, b_sty) {
                cs.queued_c2s.push(vec![OP_SET_ORDER, sel_u8, BeastOrder::Stay as u8]);
                cs.queue_sound("poke_beasts:ui.click", 0.55, 0.9);
                return true;
            }
            let b_pc = [rx + 6.0, r3, btn_w, rh];
            let b_rel = [rx + 10.0 + btn_w, r3, btn_w, rh];
            if in_rect(mouse, b_pc) && cs.pc.len() < MAX_PC {
                cs.queued_c2s.push(vec![OP_MOVE_TO_PC, sel_u8]);
                cs.queue_sound("poke_beasts:fx.capture_pc", 0.55, 1.05);
                return true;
            }
            if in_rect(mouse, b_rel) {
                cs.queued_c2s.push(vec![OP_RELEASE, sel_u8]);
                cs.queue_sound("poke_beasts:ui.close", 0.55, 0.85);
                return true;
            }
            let b_l = [rx + 6.0, r4, btn_w, rh];
            let b_r = [rx + 10.0 + btn_w, r4, btn_w, rh];
            if !cs.incoming_trade.is_empty() {
                if in_rect(mouse, b_l) {
                    cs.queued_c2s.push(vec![OP_ACCEPT_TRADE, sel_u8]);
                    cs.queue_sound("poke_beasts:fx.capture_success", 0.65, 1.0);
                    return true;
                }
                if in_rect(mouse, b_r) {
                    cs.queued_c2s.push(vec![OP_DECLINE_TRADE]);
                    cs.queue_sound("poke_beasts:ui.close", 0.55, 1.0);
                    return true;
                }
            } else if !cs.incoming_duel.is_empty() {
                if in_rect(mouse, b_l) {
                    cs.queued_c2s.push(vec![OP_ACCEPT_DUEL]);
                    cs.close_screen_queued = true;
                    return true;
                }
                if in_rect(mouse, b_r) {
                    cs.queued_c2s.push(vec![OP_DECLINE_DUEL]);
                    cs.queue_sound("poke_beasts:ui.close", 0.55, 1.0);
                    return true;
                }
            } else if !cs.peers.is_empty() {
                if in_rect(mouse, b_l) {
                    cs.queued_c2s.push(vec![OP_PROPOSE_TRADE, sel_u8, 0]);
                    cs.queue_sound("poke_beasts:ui.click", 0.60, 1.0);
                    return true;
                }
                if in_rect(mouse, b_r) {
                    cs.queued_c2s.push(vec![OP_CHALLENGE_DUEL, 0]);
                    cs.queue_sound("poke_beasts:ui.click", 0.60, 1.15);
                    return true;
                }
            }
        }
        MainTab::PcBox => {
            let cw = (l.pw - 32.0) / 4.0;
            let ch = ((bh - 40.0) / 3.0).floor().max(48.0);
            let start = cs.pc_page * 12;
            for i in 0..12 {
                let col = (i % 4) as f32;
                let row = (i / 4) as f32;
                let r = [l.px + 10.0 + col * (cw + 4.0), by + 16.0 + row * (ch + 4.0), cw, ch];
                if in_rect(mouse, r) && start + i < cs.pc.len() {
                    cs.queued_c2s.push(vec![OP_MOVE_FROM_PC, (start + i) as u8]);
                    cs.queue_sound("poke_beasts:ui.click", 0.60, 1.12);
                    return true;
                }
            }
            let py = by + bh - 18.0;
            let prev_r = [l.px + 10.0, py, 78.0, 16.0];
            let next_r = [l.px + l.pw - 88.0, py, 78.0, 16.0];
            if in_rect(mouse, prev_r) && cs.pc_page > 0 {
                cs.pc_page -= 1;
                cs.queue_sound("poke_beasts:ui.tab", 0.50, 0.95);
                return true;
            }
            if in_rect(mouse, next_r) && cs.pc_page < 2 {
                cs.pc_page += 1;
                cs.queue_sound("poke_beasts:ui.tab", 0.50, 1.05);
                return true;
            }
        }
        MainTab::Bestiary => {
            let total_pages = SPECIES.len().div_ceil(12);
            let py = by + bh - 18.0;
            let prev_r = [l.px + 10.0, py, 78.0, 16.0];
            let next_r = [l.px + l.pw - 88.0, py, 78.0, 16.0];
            if in_rect(mouse, prev_r) && cs.bestiary_page > 0 {
                cs.bestiary_page -= 1;
                cs.queue_sound("poke_beasts:ui.tab", 0.50, 0.95);
                return true;
            }
            if in_rect(mouse, next_r) && cs.bestiary_page + 1 < total_pages {
                cs.bestiary_page += 1;
                cs.queue_sound("poke_beasts:ui.tab", 0.50, 1.05);
                return true;
            }
        }
        MainTab::Recipes => {
            let left_w = (l.pw * 0.44).clamp(162.0, 212.0);
            let row_h = ((bh - 24.0) / 10.0).floor().clamp(15.0, 23.0);
            let start = cs.recipe_page.min(1) * 10;
            for i in 0..10 {
                let r = [l.px + 8.0, by + 2.0 + (i as f32) * (row_h + 1.0), left_w, row_h];
                if in_rect(mouse, r) && start + i < RECIPES.len() {
                    cs.recipe_idx = start + i;
                    cs.queue_sound("poke_beasts:ui.click", 0.50, 1.05);
                    return true;
                }
            }
            let py = by + bh - 17.0;
            let p1 = [l.px + 8.0, py, (left_w - 4.0) * 0.5, 15.0];
            let p2 = [l.px + 12.0 + (left_w - 4.0) * 0.5, py, (left_w - 4.0) * 0.5, 15.0];
            if in_rect(mouse, p1) {
                cs.recipe_page = 0;
                cs.recipe_idx = 0;
                cs.queue_sound("poke_beasts:ui.tab", 0.50, 0.95);
                return true;
            }
            if in_rect(mouse, p2) {
                cs.recipe_page = 1;
                cs.recipe_idx = 10;
                cs.queue_sound("poke_beasts:ui.tab", 0.50, 1.05);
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
            cs.queue_sound("poke_beasts:ui.close", 0.50, 1.0);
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
                cs.queue_sound("poke_beasts:ui.click", 0.55, 1.12);
            }
            return true;
        }
        return true;
    }
    if cs.screen_mode == ScreenMode::Main && key == "key.keyboard.r" {
        cs.queue_sound("poke_beasts:ui.close", 0.50, 1.0);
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
    recipe_idx: usize,
    recipe_page: usize,
    editing_name: bool,
    name_buf: String,
    heal_progress: u8,
    cinematic: Option<NightfallPacket>,
    cinematic_ticks_left: u16,
    cinematic_total: u16,
    capture_cin: Option<CaptureCinematicPacket>,
    capture_ticks_left: u16,
    capture_ticks_total: u16,
    vs_banner: Option<VsBannerPacket>,
    vs_ticks_left: u16,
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
            recipe_idx: self.recipe_idx,
            recipe_page: self.recipe_page,
            editing_name: self.editing_name,
            name_buf: self.name_buf.clone(),
            heal_progress: self.heal_progress,
            cinematic: self.cinematic.clone(),
            cinematic_ticks_left: self.cinematic_ticks_left,
            cinematic_total: self.cinematic_total,
            capture_cin: self.capture_cin.clone(),
            capture_ticks_left: self.capture_ticks_left,
            capture_ticks_total: self.capture_ticks_total,
            vs_banner: self.vs_banner.clone(),
            vs_ticks_left: self.vs_ticks_left,
            tick: self.tick,
            toast: self.toast.clone(),
        }
    }
}
