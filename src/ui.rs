//! Modern Rounded PokeBeasts Client UI (v3.1.0), Rounded HUD,
//! Silky-Smooth Rounded Floating Health Bars with Always-Visible HP Numbers,
//! Visual 3x3 Simplified Recipe Book, Dedicated 3D Healing Machine Screen,
//! Nearby Rare/Boss Radar, and 3D Cinematics (Capture, Nightfall Heroic/Scared, Duel VS)!

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Mutex, OnceLock};

use mod_api::{
    CalculatePlayerTurnEvent, CameraPoseEvent, CameraType, ClientHost, ComputeFovEvent, ConfigPath,
    Corner, CrosshairTarget, DrawContext, EntityRef, GuiEntity, GuiEntityLook, GuiEntityView,
    ItemKey, MovementInputEvent, PayloadBytes, PayloadId, ShaderParamsEvent, SoundPlay,
};

use crate::model::{BeastEntry, BeastOrder, TrainerBuffs, EVOLUTION_LEVEL, MAX_PARTY, MAX_PC};
use crate::net::{
    decode_attack_anim, decode_capture_cinematic, decode_nearby_bars, decode_nightfall,
    decode_sound_hint, decode_sync_full, decode_toast, decode_vs_banner, decode_world_map,
    encode_mount_input, encode_rename, BarRelation, CaptureCinematicPacket, NearbyBarInfo,
    NightfallPacket, VsBannerPacket, WorldMapPacket, MFLAG_BACK, MFLAG_FWD, MFLAG_JUMP,
    MFLAG_LEFT, MFLAG_RIGHT, MFLAG_SNEAK, MFLAG_SPRINT, OP_ACCEPT_DUEL, OP_ACCEPT_TRADE,
    OP_ATTACK_LOOK, OP_CHALLENGE_DUEL, OP_DECLINE_DUEL, OP_DECLINE_TRADE, OP_HEAL_MACHINE_START,
    OP_MOVE_FROM_PC, OP_MOVE_TO_PC, OP_PROPOSE_TRADE, OP_RELEASE, OP_REQUEST_MAP, OP_REQUEST_SYNC,
    OP_SET_ORDER, OP_SHOP_BUY, OP_SWAP_PARTY, OP_TAG_SWAP, OP_TOGGLE_DEPLOY, OP_TOGGLE_MOUNT,
    OP_TOGGLE_SADDLE, OP_USE_SPECIAL, PAYLOAD_C2S, S2C_ATTACK_ANIM, S2C_CAPTURE_CINEMATIC,
    S2C_HEAL_PROGRESS, S2C_NEARBY_BARS, S2C_NIGHTFALL_CINEMATIC, S2C_OPEN_BEAST_UI,
    S2C_OPEN_HEAL_MACHINE, S2C_OPEN_SHOP, S2C_SOUND_HINT, S2C_SYNC_FULL, S2C_TOAST, S2C_VS_BANNER,
    S2C_WORLD_MAP,
};
use crate::server::{build_variant_nbt, is_passable_non_solid, ModKeys, KEYS, SHOP_OFFERS};
use crate::species::{find_species, MountKind, StatusKind, SPECIES};

/// Lock-free active UI skin (0=Cyber Neon, 1=Hyrule RPG, 2=PokéLab Tech, 3=Sakura Zen) & scale %.
static ACTIVE_SKIN: AtomicU8 = AtomicU8::new(0);
static ACTIVE_SCALE_PCT: AtomicU8 = AtomicU8::new(100);
/// Lock-free Minecraft Dungeons top-down isometric camera flags.
static DUNGEONS_CAM_ENABLED: AtomicBool = AtomicBool::new(false);
static DUNGEONS_CAM_ROTATE: AtomicBool = AtomicBool::new(false);
static DUNGEONS_CUTAWAY_ENABLED: AtomicBool = AtomicBool::new(true);
static DUNGEONS_CAM_ZOOM: AtomicU8 = AtomicU8::new(1); // 0=Cerca, 1=Normal, 2=Lejos

const DUNGEONS_FIXED_YAW: f32 = 45.0;
const DUNGEONS_PITCH_DEG: f32 = 50.0;

fn dungeons_cam_dist() -> f64 {
    match DUNGEONS_CAM_ZOOM.load(Ordering::Relaxed) {
        0 => 9.5,
        2 => 18.0,
        _ => 13.5,
    }
}

fn ui_scale() -> f32 {
    f32::from(ACTIVE_SCALE_PCT.load(Ordering::Relaxed).clamp(75, 130)) / 100.0
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum ScreenMode {
    #[default]
    Main,
    SettingsMenu,
    CompendiumMenu,
    HealingMachine,
    RadialWheel,
    Shop,
    WorldMap,
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum CompendiumTab {
    #[default]
    Recipes,
    Guide,
    Bestiary,
}

#[derive(Clone, Debug)]
pub struct MapMarker {
    pub x: i32,
    pub y: i16,
    pub z: i32,
    pub icon_kind: u8, // 0=Base, 1=Camp, 2=Mine, 3=Fauna, 4=Boss, 5=Star
    pub label: String,
}

const MARKER_KINDS: [(&str, &str, u32); 6] = [
    ("🏠", "Base", 0xFF4A_DE80),
    ("⛺", "Campamento", 0xFF38_BDF8),
    ("💎", "Mina/Tesoro", 0xFF22_D3EE),
    ("🐾", "Fauna Rara", 0xFFFA_CC15),
    ("☠", "Jefe/Peligro", 0xFFFF_4D61),
    ("★", "Favorito", 0xFFC0_84FC),
];

const UI_SKINS: [(&str, &str, &str, u32); 4] = [
    ("Cyber Neon", "Cristal obsidiana con brillo cian", "Pack: PokeBeasts_UI_Cyber.zip", 0xFF38_BDF8),
    ("Hyrule Pergamino", "Madera oscura, doble marco dorado RPG", "Pack: PokeBeasts_UI_Hyrule.zip", 0xFFD4_AF37),
    ("PokéLab Holo", "Paneles claros técnicos y banda carmesí", "Pack: PokeBeasts_UI_PokeLab.zip", 0xFFFF_4D61),
    ("Sakura Zen", "Cristal ciruela suave y pétalos rosa", "Pack: PokeBeasts_UI_Sakura.zip", 0xFFFF_8CC8),
];

const UI_SCALE_PRESETS: [u8; 5] = [75, 85, 100, 115, 130];

pub fn set_screen_mode(mode: ScreenMode) {
    let mut cs = state().lock().unwrap();
    cs.screen_mode = mode;
    cs.queue_sound("poke_beasts:ui.open", 0.55, 1.0);
}

pub fn open_recipes_tab() {
    let mut cs = state().lock().unwrap();
    cs.screen_mode = ScreenMode::CompendiumMenu;
    cs.compendium_tab = CompendiumTab::Recipes;
    cs.queue_sound("poke_beasts:ui.open", 0.55, 1.08);
}

/// Lock-free tint lookup called by `render3d.rs` for Shiny golden shimmer & Wild Alpha Boss aura!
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

/// Lock-free saddle lookup called by `render3d.rs` to draw the 3D saddle on saddled PokeBeasts!
pub fn is_entity_saddled(entity_id: u32) -> bool {
    let Ok(cs) = state().try_lock() else {
        return false;
    };
    cs.nearby_bars
        .iter()
        .find(|b| b.entity_id == entity_id)
        .is_some_and(|b| (b.status_mask & 0x80) != 0)
}

/// Lock-free 3D attack animation lookup called by `render3d.rs`.
/// Returns `(anim_kind, progress 0.0..=1.0)` while an entity is performing an attack.
pub fn entity_attack_anim(entity_id: u32) -> Option<(u8, f32)> {
    let cs = state().try_lock().ok()?;
    let &(kind, start, end) = cs.attack_anims.get(&entity_id)?;
    if cs.tick >= end || end <= start {
        return None;
    }
    let prog = ((cs.tick - start) as f32) / ((end - start) as f32);
    Some((kind, prog.clamp(0.0, 1.0)))
}

// Modern Rounded Obsidian-Glass & Neon Palette
const COL_SURFACE: u32 = 0xE60D_1324;
const COL_SURFACE_HI: u32 = 0xF015_2038;
const COL_CARD: u32 = 0xE413_1C31;
const COL_CARD_HOV: u32 = 0xEE1B_2947;
const COL_CARD_SEL: u32 = 0xF21E_3054;
const COL_BORDER: u32 = 0xBB3A_517D;
const COL_CYAN: u32 = 0xFF38_BDF8;
const COL_GOLD: u32 = 0xFFFA_CC15;
const COL_EMERALD: u32 = 0xFF4A_DE80;
const COL_CRIMSON: u32 = 0xFFFF_4D61;
const COL_VIOLET: u32 = 0xFFC0_84FC;
const COL_ORANGE: u32 = 0xFFFB_923C;
const COL_TEXT: u32 = 0xFFF8_FAFC;
const COL_MUTED: u32 = 0xFF94_A3B8;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum MainTab {
    #[default]
    Team,
    PcBox,
    BeastInfo,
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
    pub compendium_tab: CompendiumTab,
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

    pub cinematic: Option<NightfallPacket>,
    pub cinematic_ticks_left: u16,
    pub cinematic_total: u16,

    pub capture_cin: Option<CaptureCinematicPacket>,
    pub capture_ticks_left: u16,
    pub capture_ticks_total: u16,
    pub prev_camera_type: Option<CameraType>,

    pub vs_banner: Option<VsBannerPacket>,
    pub vs_ticks_left: u16,

    pub tick: u64,
    toast: Option<Toast>,
    pub open_shop_queued: bool,
    pub open_map_queued: bool,
    pub open_beast_ui_queued: Option<u8>,
    pub beast_sheet_slot: usize,
    pub attack_anims: HashMap<u32, (u8, u64, u64)>,
    pub prefs_loaded: bool,
    pub prefs_dirty: bool,
    pub ui_skin: u8,
    pub ui_scale_pct: u8,
    pub world_map: Option<WorldMapPacket>,
    pub map_zoom: u8,          // 0=1x(128b), 1=2x(64b), 2=3x(32b)
    pub map_filter_mask: u8,   // bit0=Animals, bit1=Monsters, bit2=Rare/Boss, bit3=Camps, bit4=Markers
    pub marker_kind_sel: u8,
    pub markers: Vec<MapMarker>,

    // v3.6.0: Minecraft Dungeons isometric camera, zoom, smooth interpolation & floor/ceiling cutaway
    pub dungeons_cam: bool,
    pub dungeons_rotate: bool,
    pub dungeons_cutaway: bool,
    pub dungeons_zoom: u8,
    pub dungeons_prev_cam: Option<CameraType>,
    pub cam_prev_pos: Option<[f64; 3]>,
    pub cam_curr_pos: Option<[f64; 3]>,
    pub cutaway_y_smooth: f32,
    pub cutaway_floor_y_smooth: f32,
    pub cutaway_rad_smooth: f32,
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
            compendium_tab: CompendiumTab::Recipes,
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
            prev_camera_type: None,
            vs_banner: None,
            vs_ticks_left: 0,
            tick: 0,
            toast: None,
            open_shop_queued: false,
            open_map_queued: false,
            open_beast_ui_queued: None,
            beast_sheet_slot: 0,
            attack_anims: HashMap::new(),
            prefs_loaded: false,
            prefs_dirty: false,
            ui_skin: 0,
            ui_scale_pct: 100,
            world_map: None,
            map_zoom: 1,
            map_filter_mask: 0x1F,
            marker_kind_sel: 0,
            markers: Vec::new(),
            dungeons_cam: false,
            dungeons_rotate: false,
            dungeons_cutaway: true,
            dungeons_zoom: 1,
            dungeons_prev_cam: None,
            cam_prev_pos: None,
            cam_curr_pos: None,
            cutaway_y_smooth: 0.0,
            cutaway_floor_y_smooth: 0.0,
            cutaway_rad_smooth: 0.0,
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
                    0 => 22,
                    1 | 2 => 54,
                    _ => 32,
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
                cs.vs_ticks_left = 56;
                cs.queue_sound("poke_beasts:fx.smash_vs", 0.85, 1.0);
            }
        }
        S2C_SOUND_HINT => {
            if let Some((sid, vol, pitch)) = decode_sound_hint(data) {
                cs.queue_sound(&sid, vol, pitch);
            }
        }
        S2C_ATTACK_ANIM => {
            if let Some(pkt) = decode_attack_anim(data) {
                let start = cs.tick;
                let end = start + u64::from(pkt.duration_ticks.max(4));
                cs.attack_anims.insert(pkt.entity_id, (pkt.anim_kind, start, end));
            }
        }
        S2C_OPEN_SHOP => {
            cs.open_shop_queued = true;
            cs.queue_sound("poke_beasts:ui.open", 0.55, 1.05);
        }
        S2C_WORLD_MAP => {
            if let Some(pkt) = decode_world_map(data) {
                cs.world_map = Some(pkt);
            }
        }
        S2C_OPEN_BEAST_UI => {
            let slot = data.get(1).copied().unwrap_or(0);
            cs.open_beast_ui_queued = Some(slot);
            cs.queue_sound("poke_beasts:ui.open", 0.55, 1.08);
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

// === Client Tick: live sub-tick tracking, sounds, keybinds, mount steering ===
pub fn on_client_tick(host: &mut dyn ClientHost) {
    let mut send_list = Vec::new();
    let mut sounds_to_play = Vec::new();
    let mut open_main = false;
    let mut open_heal = false;
    let mut open_shop = false;
    let mut open_map = false;
    let mut open_beast_ui = false;
    let mut close_now = false;
    let mut need_load_prefs = false;
    let mut save_prefs_snap: Option<(u8, u8, bool, bool, bool, u8, Vec<MapMarker>)> = None;
    let mut cin_cam_switch: Option<CameraType> = None;
    let riding;

    {
        let mut cs = state().lock().unwrap();
        cs.tick = cs.tick.wrapping_add(1);
        if !cs.prefs_loaded {
            cs.prefs_loaded = true;
            need_load_prefs = true;
        }
        if cs.prefs_dirty {
            cs.prefs_dirty = false;
            save_prefs_snap = Some((
                cs.ui_skin,
                cs.ui_scale_pct,
                cs.dungeons_cam,
                cs.dungeons_rotate,
                cs.dungeons_cutaway,
                cs.dungeons_zoom,
                cs.markers.clone(),
            ));
        }
        if cs.screen_mode == ScreenMode::WorldMap && cs.tick.is_multiple_of(20) {
            send_list.push(vec![OP_REQUEST_MAP]);
        }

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
                Some([p[0], p[1] + eh + 0.40, p[2]])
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
        // Detach from FirstPerson during cinematics or Dungeons top-down camera, then restore!
        let cin_active = (cs.cinematic.is_some() && cs.cinematic_ticks_left > 0)
            || (cs.capture_cin.as_ref().is_some_and(|c| c.stage == 0) && cs.capture_ticks_left > 0);
        if cin_active && cs.prev_camera_type.is_none() {
            cs.prev_camera_type = Some(host.camera_type());
            cin_cam_switch = Some(CameraType::ThirdPersonFront);
        } else if !cin_active && let Some(prev) = cs.prev_camera_type.take() {
            cin_cam_switch = Some(prev);
        } else if !cin_active {
            if cs.dungeons_cam && cs.dungeons_prev_cam.is_none() {
                cs.dungeons_prev_cam = Some(host.camera_type());
                cin_cam_switch = Some(CameraType::ThirdPersonBack);
            } else if !cs.dungeons_cam
                && let Some(prev) = cs.dungeons_prev_cam.take()
            {
                cin_cam_switch = Some(prev);
            }
        }

        // Track previous & current player position once per tick for silky-smooth 60+ FPS camera interpolation (zero jitter!).
        if let Some(anchor) = host.camera_entity()
            && let Some(pos) = anchor.position(host)
        {
            match cs.cam_curr_pos {
                Some(prev) => {
                    let d2 = (pos[0] - prev[0]).powi(2)
                        + (pos[1] - prev[1]).powi(2)
                        + (pos[2] - prev[2]).powi(2);
                    if d2 > 16.0 {
                        cs.cam_prev_pos = Some(pos);
                        cs.cam_curr_pos = Some(pos);
                    } else {
                        cs.cam_prev_pos = Some(prev);
                        cs.cam_curr_pos = Some(pos);
                    }
                }
                None => {
                    cs.cam_prev_pos = Some(pos);
                    cs.cam_curr_pos = Some(pos);
                }
            }
        }

        // Update multi-story indoor ceiling & floor cutaway planes when Dungeons camera is active.
        if cs.dungeons_cam && cs.dungeons_cutaway && !cin_active {
            if let Some(anchor) = host.camera_entity()
                && let Some(pos) = anchor.position(host)
            {
                let cam_yaw = if cs.dungeons_rotate {
                    anchor.rotation(host).map_or(DUNGEONS_FIXED_YAW, |r| r[0])
                } else {
                    DUNGEONS_FIXED_YAW
                };
                if let Some(target_y) = detect_indoor_ceiling_y(host, anchor, pos, cam_yaw) {
                    let target_floor_y = pos[1].floor() as f32 - 1.05;
                    if cs.cutaway_rad_smooth < 0.25 {
                        cs.cutaway_y_smooth = target_y;
                        cs.cutaway_floor_y_smooth = target_floor_y;
                    } else {
                        cs.cutaway_y_smooth += (target_y - cs.cutaway_y_smooth) * 0.28;
                        cs.cutaway_floor_y_smooth +=
                            (target_floor_y - cs.cutaway_floor_y_smooth) * 0.35;
                    }
                    cs.cutaway_rad_smooth += (12.5 - cs.cutaway_rad_smooth) * 0.25;
                } else {
                    cs.cutaway_rad_smooth *= 0.72;
                    if cs.cutaway_rad_smooth < 0.08 {
                        cs.cutaway_rad_smooth = 0.0;
                    }
                }
            }
        } else {
            cs.cutaway_rad_smooth = 0.0;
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
        if cs.open_shop_queued {
            cs.open_shop_queued = false;
            cs.screen_mode = ScreenMode::Shop;
            open_shop = true;
        }
        if cs.open_map_queued {
            cs.open_map_queued = false;
            cs.screen_mode = ScreenMode::WorldMap;
            open_map = true;
            send_list.push(vec![OP_REQUEST_MAP]);
        }
        if let Some(sl) = cs.open_beast_ui_queued.take() {
            cs.beast_sheet_slot = usize::from(sl);
            cs.selected_slot = usize::from(sl);
            cs.screen_mode = ScreenMode::Main;
            cs.tab = MainTab::BeastInfo;
            open_beast_ui = true;
        }
        if cs.tick.is_multiple_of(40) {
            let now = cs.tick;
            cs.attack_anims.retain(|_, &mut (_, _, end)| now < end);
        }
        if cs.close_screen_queued {
            cs.close_screen_queued = false;
            close_now = true;
        }
        send_list.append(&mut cs.queued_c2s);
        sounds_to_play.append(&mut cs.queued_sounds);
        riding = cs.riding_slot.is_some();
    }

    if let Some(ct) = cin_cam_switch {
        host.set_camera_type(ct);
    }

    for (sid, vol, pitch) in sounds_to_play {
        let sp = SoundPlay::ui(&sid).with_volume(vol).with_pitch(pitch);
        let _ = host.play_local_sound(&sp, 0);
    }

    if need_load_prefs {
        load_client_prefs(host);
    }
    if let Some((sk, sc, dcam, drot, dcut, dzoom, mk)) = save_prefs_snap {
        save_client_prefs(host, sk, sc, dcam, drot, dcut, dzoom, &mk);
    }

    if close_now {
        host.mod_screen_close(crate::ID);
    }
    if open_main || open_heal || open_shop || open_map || open_beast_ui {
        let _ = host.mod_screen_open(crate::ID);
        send_list.push(vec![OP_REQUEST_SYNC]);
    }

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
        // Key [H] ONLY opens the Quick Order & Ability Radial Wheel — no other action on [H]!
        if host.consume_click(crate::ID, crate::KEY_SPECIAL) {
            set_screen_mode(ScreenMode::RadialWheel);
            let _ = host.mod_screen_open(crate::ID);
            send_list.push(vec![OP_REQUEST_SYNC]);
        }
        // Key [N] opens the Global World Map with altitude layers & specialized markers!
        if host.consume_click(crate::ID, crate::KEY_MAP) {
            set_screen_mode(ScreenMode::WorldMap);
            let _ = host.mod_screen_open(crate::ID);
            send_list.push(vec![OP_REQUEST_MAP]);
        }
        // Key [O] opens the separate Camera, Zoom & Interface Settings menu!
        if host.consume_click(crate::ID, crate::KEY_SETTINGS_MENU) {
            set_screen_mode(ScreenMode::SettingsMenu);
            let _ = host.mod_screen_open(crate::ID);
        }
        // Key [J] opens the separate Recipes, Guide & Bestiary Compendium menu!
        if host.consume_click(crate::ID, crate::KEY_COMPENDIUM_MENU) {
            set_screen_mode(ScreenMode::CompendiumMenu);
            let _ = host.mod_screen_open(crate::ID);
            send_list.push(vec![OP_REQUEST_SYNC]);
        }
        // Key [K] toggles Minecraft Dungeons isometric top-down camera!
        if host.consume_click(crate::ID, crate::KEY_DUNGEONS_CAM) {
            let mut cs = state().lock().unwrap();
            cs.dungeons_cam = !cs.dungeons_cam;
            DUNGEONS_CAM_ENABLED.store(cs.dungeons_cam, Ordering::Relaxed);
            cs.prefs_dirty = true;
            let on = cs.dungeons_cam;
            let exp = cs.tick + 56;
            cs.toast = Some(Toast {
                color: if on { COL_GOLD } else { COL_CYAN },
                title: if on {
                    "Cámara Cenital (Dungeons): ACTIVADA".into()
                } else {
                    "Cámara Cenital (Dungeons): DESACTIVADA".into()
                },
                subtitle: if on {
                    if cs.dungeons_rotate {
                        "Rotación horizontal: LIBRE · Abrir techos activo".into()
                    } else {
                        "Rotación horizontal: FIJA · Abrir techos activo".into()
                    }
                } else {
                    "Perspectiva original restaurada".into()
                },
                expires_tick: exp,
            });
            cs.queue_sound("poke_beasts:ui.click", 0.65, if on { 1.15 } else { 0.90 });
        }
        if host.consume_click(crate::ID, crate::KEY_MOUNT) {
            send_list.push(vec![OP_TOGGLE_MOUNT, sel]);
        }
        if host.consume_click(crate::ID, crate::KEY_SWAP) {
            let mut cs = state().lock().unwrap();
            if !cs.party.is_empty() {
                let len = cs.party.len();
                let mut next = (cs.selected_slot + 1) % len;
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

        // Fixed Dungeons camera: WASD decides character facing rotation (NOT the mouse!)
        if is_dungeons_cam_active()
            && !is_cinematic_active()
            && !DUNGEONS_CAM_ROTATE.load(Ordering::Relaxed)
            && !riding
        {
            let fwd = (if is_vanilla_down(host, "key.forward") { 1.0 } else { 0.0 })
                - (if is_vanilla_down(host, "key.back") { 1.0 } else { 0.0 });
            let strafe = (if is_vanilla_down(host, "key.left") { 1.0 } else { 0.0 })
                - (if is_vanilla_down(host, "key.right") { 1.0 } else { 0.0 });
            if (fwd != 0.0 || strafe != 0.0)
                && let Some(cur_yaw) = host
                    .camera_entity()
                    .and_then(|e| e.rotation(host))
                    .map(|r| r[0])
            {
                let target_yaw = dungeons_wasd_facing_yaw(fwd, strafe, DUNGEONS_FIXED_YAW);
                let next_yaw = shortest_angle_step(cur_yaw, target_yaw, 0.42);
                let _ = host.set_local_rotation(next_yaw, 0.0);
            }
        }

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

// === 3D Detached Multi-Shot Cinematic & Dungeons Top-Down Camera ===
pub fn is_cinematic_active() -> bool {
    let Ok(cs) = state().try_lock() else {
        return false;
    };
    (cs.cinematic.is_some() && cs.cinematic_ticks_left > 0)
        || (cs.capture_cin.as_ref().is_some_and(|c| c.stage == 0) && cs.capture_ticks_left > 0)
}

pub fn is_dungeons_cam_active() -> bool {
    DUNGEONS_CAM_ENABLED.load(Ordering::Relaxed)
}

pub fn should_hide_first_person_hand() -> bool {
    is_cinematic_active() || is_dungeons_cam_active()
}

/// Disables mouse player turning when fixed Dungeons camera is active (WASD rotates character instead).
pub fn on_calculate_player_turn(event: &mut CalculatePlayerTurnEvent) {
    if is_dungeons_cam_active()
        && !is_cinematic_active()
        && !DUNGEONS_CAM_ROTATE.load(Ordering::Relaxed)
    {
        event.mouse_sensitivity = 0.0;
    }
}

/// Target Minecraft yaw (degrees) that faces the screen-aligned WASD movement direction.
pub fn dungeons_wasd_facing_yaw(fwd: f32, strafe: f32, cam_yaw_deg: f32) -> f32 {
    let y = cam_yaw_deg.to_radians();
    let dx = strafe * y.cos() - fwd * y.sin();
    let dz = fwd * y.cos() + strafe * y.sin();
    (-dx).atan2(dz).to_degrees()
}

/// Shortest-arc angular interpolation (degrees) for smooth character turning.
pub fn shortest_angle_step(current_deg: f32, target_deg: f32, alpha: f32) -> f32 {
    let mut diff = (target_deg - current_deg) % 360.0;
    if diff > 180.0 {
        diff -= 360.0;
    } else if diff < -180.0 {
        diff += 360.0;
    }
    current_deg + diff * alpha.clamp(0.0, 1.0)
}

fn interpolated_player_pos(host: &dyn ClientHost, partial: f32) -> Option<[f64; 3]> {
    let (prev, curr) = {
        let Ok(cs) = state().try_lock() else {
            return host.camera_entity().and_then(|e| e.position(host));
        };
        (cs.cam_prev_pos, cs.cam_curr_pos)
    };
    if let (Some(p), Some(c)) = (prev, curr) {
        let t = f64::from(partial.clamp(0.0, 1.0));
        return Some([
            p[0] + (c[0] - p[0]) * t,
            p[1] + (c[1] - p[1]) * t,
            p[2] + (c[2] - p[2]) * t,
        ]);
    }
    host.camera_entity().and_then(|e| e.position(host))
}

/// Pure screen-aligned WASD remapping for fixed-yaw isometric camera.
pub fn remap_dungeons_movement(
    fwd: f32,
    strafe: f32,
    cam_yaw_deg: f32,
    player_yaw_deg: f32,
) -> (f32, f32) {
    let d = (cam_yaw_deg - player_yaw_deg).to_radians();
    let (s, c) = d.sin_cos();
    let nf = (fwd * c + strafe * s).clamp(-1.0, 1.0);
    let ns = (-fwd * s + strafe * c).clamp(-1.0, 1.0);
    (nf, ns)
}

/// Remaps WASD to match the fixed isometric screen axes when horizontal rotation is locked.
pub fn on_movement_input(host: &dyn ClientHost, event: &mut MovementInputEvent) {
    if !is_dungeons_cam_active()
        || is_cinematic_active()
        || DUNGEONS_CAM_ROTATE.load(Ordering::Relaxed)
    {
        return;
    }
    if event.forward.abs() < 0.01 && event.strafe.abs() < 0.01 {
        return;
    }
    let Some(player_yaw) = host
        .camera_entity()
        .and_then(|e| e.rotation(host))
        .map(|r| r[0])
    else {
        return;
    };
    let (nf, ns) = remap_dungeons_movement(event.forward, event.strafe, DUNGEONS_FIXED_YAW, player_yaw);
    event.forward = nf;
    event.strafe = ns;
}

/// Hands dynamic multi-story ceiling & floor cutaway planes to `PokeSky Lite` (`frame.mods[0..1]`).
pub fn on_shader_params(host: &dyn ClientHost, event: &mut ShaderParamsEvent<'_>) {
    if !is_dungeons_cam_active()
        || is_cinematic_active()
        || !DUNGEONS_CUTAWAY_ENABLED.load(Ordering::Relaxed)
    {
        event.params[0] = [0.0; 4];
        event.params[1] = [0.0; 4];
        return;
    }
    let (cut_y, floor_y, cut_rad) = {
        let Ok(cs) = state().try_lock() else {
            return;
        };
        (cs.cutaway_y_smooth, cs.cutaway_floor_y_smooth, cs.cutaway_rad_smooth)
    };
    if cut_rad <= 0.1 {
        event.params[0] = [0.0; 4];
        event.params[1] = [0.0; 4];
        return;
    }
    let Some(pos) = interpolated_player_pos(host, event.partial) else {
        event.params[0] = [0.0; 4];
        event.params[1] = [0.0; 4];
        return;
    };
    event.params[0] = [pos[0] as f32, cut_y, pos[2] as f32, cut_rad];
    event.params[1] = [floor_y, 0.0, 0.0, 0.0];
}

/// Scans columns above the player's current floor to find the lowest solid ceiling Y (works on any story!).
fn detect_indoor_ceiling_y(
    host: &dyn ClientHost,
    anchor: EntityRef,
    pos: [f64; 3],
    cam_yaw_deg: f32,
) -> Option<f32> {
    let level = anchor.level(host)?;
    let bx = pos[0].floor() as i32;
    let by = pos[1].floor() as i32;
    let bz = pos[2].floor() as i32;
    let y_rad = f64::from(cam_yaw_deg).to_radians();
    // 1 column toward the camera catches doorways/overhangs right as you step in.
    let cx = (pos[0] + y_rad.sin() * 2.0).floor() as i32;
    let cz = (pos[2] - y_rad.cos() * 2.0).floor() as i32;
    let cols = [
        (bx, bz),
        (bx + 1, bz),
        (bx - 1, bz),
        (bx, bz + 1),
        (bx, bz - 1),
        (cx, cz),
    ];

    let mut center_hit = false;
    let mut hit_count = 0u8;
    let mut min_ceil_y = i32::MAX;
    for (idx, (x, z)) in cols.iter().enumerate() {
        for dy in 2..=10 {
            let cy = by + dy;
            if let Some(st) = level.block_state(host, [*x, cy, *z]) {
                let id = st.block().id(host);
                if !is_passable_non_solid(&id) && id != "minecraft:water" {
                    if idx == 0 {
                        center_hit = true;
                    }
                    hit_count += 1;
                    if cy < min_ceil_y {
                        min_ceil_y = cy;
                    }
                    break;
                }
            }
        }
    }
    if center_hit || hit_count >= 2 {
        Some((min_ceil_y as f32 - 0.12).max(pos[1] as f32 + 2.05))
    } else {
        None
    }
}

pub fn on_compute_fov(event: &mut ComputeFovEvent) {
    let Ok(cs) = state().try_lock() else {
        return;
    };
    if cs.cinematic.is_some() && cs.cinematic_ticks_left > 0 && cs.cinematic_total > 0 {
        let progress =
            1.0 - (f32::from(cs.cinematic_ticks_left) - event.partial).max(0.0) / f32::from(cs.cinematic_total);
        // Tight telephoto close-up FOV for individual character & PokeBeast cuts, wider for finale two-shot.
        event.degrees = if progress < 0.68 { 47.0 } else { 62.0 };
        return;
    }
    if let Some(ref cap) = cs.capture_cin
        && cap.stage == 0
        && cs.capture_ticks_left > 0
        && cs.capture_ticks_total > 0
    {
        let p_in = 1.0
            - (f32::from(cs.capture_ticks_left) - event.partial).max(0.0)
                / f32::from(cs.capture_ticks_total);
        let overall = ((f32::from(cap.shakes.saturating_sub(1)) + p_in) / 3.0).clamp(0.0, 1.0);
        event.degrees = if overall < 0.34 { 48.0 } else { 45.0 };
        return;
    }
    if cs.dungeons_cam {
        event.degrees = 42.0;
    }
}

pub fn on_camera_pose(host: &dyn ClientHost, event: &mut CameraPoseEvent<'_>) {
    let (nf_opt, nf_left, nf_total, cap_opt, cap_left, cap_total, own_beast_ids) = {
        let cs = state().lock().unwrap();
        let own_ids: Vec<u32> = cs
            .nearby_bars
            .iter()
            .filter(|b| b.relation == BarRelation::OwnBeast)
            .map(|b| b.entity_id)
            .collect();
        (
            cs.cinematic.clone(),
            cs.cinematic_ticks_left,
            cs.cinematic_total,
            cs.capture_cin.clone(),
            cs.capture_ticks_left,
            cs.capture_ticks_total,
            own_ids,
        )
    };

    if let Some(nf) = nf_opt
        && nf_left > 0
        && nf_total > 0
    {
        // Keep ThirdPersonFront active so the player's own 3D character body is visible in frame!
        if host.camera_type() == CameraType::FirstPerson {
            host.set_camera_type(CameraType::ThirdPersonFront);
        }
        let progress = (1.0 - (f32::from(nf_left) - event.partial).max(0.0) / f32::from(nf_total))
            .clamp(0.0, 1.0);
        let Some(anchor_ent) = host.camera_entity() else { return };
        let Some(center) = anchor_ent.position(host) else { return };
        let player_yaw = anchor_ent.rotation(host).map_or(0.0, |r| r[0]);
        let player_eye = anchor_ent.eye_height(host).unwrap_or(1.62);
        let p_fwd_ang = f64::from(player_yaw).to_radians();

        // Locate the player's deployed PokeBeast for its dedicated close-up cut & two-shot!
        let mut beast_info: Option<([f64; 3], f32, f64)> = None;
        let mut best_d2 = 576.0_f64;
        for eid in own_beast_ids {
            if let Some(ent) = host.entity(eid)
                && let Some(pos) = ent.position(host)
            {
                let d2 = (pos[0] - center[0]).powi(2) + (pos[2] - center[2]).powi(2);
                if d2 < best_d2 {
                    best_d2 = d2;
                    let byaw = ent.rotation(host).map_or(player_yaw, |r| r[0]);
                    let beye = ent.eye_height(host).unwrap_or(1.2);
                    beast_info = Some((pos, byaw, beye));
                }
            }
        }
        if beast_info.is_none() {
            for p in &nf.players {
                if p.stance == 0
                    && !p.lead_kind.is_empty()
                    && let Some(ent) = host.entity(p.entity_id)
                    && let Some(pos) = ent.position(host)
                {
                    let d2 = (pos[0] - center[0]).powi(2) + (pos[2] - center[2]).powi(2);
                    if d2 < best_d2 {
                        best_d2 = d2;
                        let byaw = ent.rotation(host).map_or(player_yaw, |r| r[0]);
                        let beye = ent.eye_height(host).unwrap_or(1.2);
                        beast_info = Some((pos, byaw, beye));
                    }
                }
            }
        }

        if progress < 0.34 {
            // CUT 1: Individual 3/4 portrait close-up pushing in on the player character!
            let t = f64::from((progress / 0.34).clamp(0.0, 1.0));
            let ang = p_fwd_ang + 0.42 - t * 0.28;
            let dist = 2.35 - t * 0.60;
            let trem = if nf.scared_mode {
                (progress * 48.0).sin() as f64 * 0.04
            } else {
                0.0
            };
            let target = [center[0], center[1] + player_eye - 0.16, center[2]];
            let desired = [
                center[0] - ang.sin() * dist + trem,
                center[1] + player_eye - 0.04 + trem * 0.5,
                center[2] + ang.cos() * dist,
            ];
            let cam = safe_cam_pos(host, anchor_ent, target, desired);
            aim_camera_at(event, cam, target);
        } else if progress < 0.68 {
            // CUT 2: Individual dramatic close-up on their PokeBeast (or defensive stance if solo/scared)!
            let t = f64::from(((progress - 0.34) / 0.34).clamp(0.0, 1.0));
            if let Some((bpos, byaw, beye)) = beast_info
                && !nf.scared_mode
            {
                let b_ang = f64::from(byaw).to_radians() - 0.36 + t * 0.56;
                let dist = 2.45 - t * 0.58;
                let aim_y = bpos[1] + (beye * 0.86).clamp(0.55, 2.20);
                let target = [bpos[0], aim_y, bpos[2]];
                let desired = [
                    bpos[0] - b_ang.sin() * dist,
                    aim_y + 0.24 - t * 0.12,
                    bpos[2] + b_ang.cos() * dist,
                ];
                let cam = safe_cam_pos(host, anchor_ent, target, desired);
                aim_camera_at(event, cam, target);
            } else {
                let ang = p_fwd_ang - 0.72 - t * 0.28;
                let dist = 2.10 - t * 0.48;
                let trem_x = (progress * 52.0).sin() as f64 * 0.05;
                let trem_y = (progress * 64.0).cos() as f64 * 0.04;
                let target = [center[0], center[1] + 1.24, center[2]];
                let desired = [
                    center[0] - ang.sin() * dist + trem_x,
                    center[1] + 1.38 + trem_y,
                    center[2] + ang.cos() * dist,
                ];
                let cam = safe_cam_pos(host, anchor_ent, target, desired);
                aim_camera_at(event, cam, target);
            }
        } else {
            // CUT 3: Heroic wide two-shot framing BOTH trainer and PokeBeast together!
            let t = f64::from(((progress - 0.68) / 0.32).clamp(0.0, 1.0));
            let mid = match beast_info {
                Some((bp, _, _)) if !nf.scared_mode => [
                    (center[0] + bp[0]) * 0.5,
                    (center[1] + bp[1]) * 0.5,
                    (center[2] + bp[2]) * 0.5,
                ],
                _ => center,
            };
            let ang = p_fwd_ang + 0.65 - t * 1.15;
            let dist = 4.65 - t * 0.75;
            let target = [mid[0], mid[1] + 1.15, mid[2]];
            let desired = [
                mid[0] - ang.sin() * dist,
                mid[1] + 2.05 + (t * std::f64::consts::PI).sin() * 0.25,
                mid[2] + ang.cos() * dist,
            ];
            let cam = safe_cam_pos(host, anchor_ent, target, desired);
            aim_camera_at(event, cam, target);
        }
        return;
    }

    if let Some(cap) = cap_opt
        && cap.stage == 0
        && cap_left > 0
        && cap_total > 0
    {
        if host.camera_type() == CameraType::FirstPerson {
            host.set_camera_type(CameraType::ThirdPersonFront);
        }
        let p_in_shake = 1.0 - (f32::from(cap_left) - event.partial).max(0.0) / f32::from(cap_total);
        let overall = ((f32::from(cap.shakes.saturating_sub(1)) + p_in_shake) / 3.0).clamp(0.0, 1.0);
        let target = host
            .entity(cap.entity_id)
            .and_then(|e| e.position(host))
            .unwrap_or(cap.pos);
        let anchor_ent = host.camera_entity();
        let me_pos = anchor_ent.and_then(|e| e.position(host));

        if overall < 0.34
            && let (Some(a_ent), Some(me)) = (anchor_ent, me_pos)
        {
            // CUT 1 (Shake 1): Individual close-up on the Trainer watching the Capture Ball!
            let t = f64::from((overall / 0.34).clamp(0.0, 1.0));
            let dir_yaw = (-(target[0] - me[0])).atan2(target[2] - me[2]);
            let ang = dir_yaw + 0.58 - t * 0.22;
            let dist = 2.25 - t * 0.38;
            let aim = [me[0], me[1] + 1.42, me[2]];
            let desired = [
                me[0] - ang.sin() * dist,
                me[1] + 1.56,
                me[2] + ang.cos() * dist,
            ];
            let cam = safe_cam_pos(host, a_ent, aim, desired);
            aim_camera_at(event, cam, aim);
        } else {
            // CUT 2 (Shakes 2-3): Tight dramatic close-up pushing in on the wild PokeBeast / Ball!
            let t = f64::from(((overall - 0.34) / 0.66).clamp(0.0, 1.0));
            let base_ang = me_pos.map_or(0.0, |me| (me[2] - target[2]).atan2(me[0] - target[0]));
            let orbit = base_ang + 0.25 + t * 0.55;
            let radius = 3.15 - t * 1.15;
            let shake_wobble = (p_in_shake * std::f32::consts::TAU * 2.0).sin() as f64 * 0.05;
            let aim = [target[0], target[1] + 0.88, target[2]];
            let desired = [
                target[0] + orbit.cos() * radius,
                target[1] + 1.42 + shake_wobble,
                target[2] + orbit.sin() * radius,
            ];
            let cam = anchor_ent.map_or(desired, |a_ent| safe_cam_pos(host, a_ent, aim, desired));
            aim_camera_at(event, cam, aim);
        }
        return;
    }

    // Minecraft Dungeons isometric top-down camera (smooth sub-tick interpolated position — zero jitter!)
    if is_dungeons_cam_active() {
        if host.camera_type() == CameraType::FirstPerson {
            host.set_camera_type(CameraType::ThirdPersonBack);
        }
        let Some(anchor_ent) = host.camera_entity() else {
            return;
        };
        let Some(pos) = interpolated_player_pos(host, event.partial) else {
            return;
        };
        let cam_yaw = if DUNGEONS_CAM_ROTATE.load(Ordering::Relaxed) {
            anchor_ent.rotation(host).map_or(DUNGEONS_FIXED_YAW, |r| r[0])
        } else {
            DUNGEONS_FIXED_YAW
        };
        let yaw_r = f64::from(cam_yaw).to_radians();
        let pitch_r = f64::from(DUNGEONS_PITCH_DEG).to_radians();
        let dist = dungeons_cam_dist();
        let horiz = dist * pitch_r.cos();
        let vert = dist * pitch_r.sin();
        let aim = [pos[0], pos[1] + 0.9, pos[2]];
        let cam = [
            aim[0] + yaw_r.sin() * horiz,
            aim[1] + vert,
            aim[2] - yaw_r.cos() * horiz,
        ];
        aim_camera_at(event, cam, aim);
    }
}

/// Pulls a detached cinematic camera forward if a solid block sits between `target` and `desired`.
fn safe_cam_pos(
    host: &dyn ClientHost,
    anchor: EntityRef,
    target: [f64; 3],
    desired: [f64; 3],
) -> [f64; 3] {
    let Some(level) = anchor.level(host) else {
        return desired;
    };
    let steps = 8;
    let mut last_safe = desired;
    for i in 1..=steps {
        let f = (i as f64) / (steps as f64);
        let p = [
            target[0] + (desired[0] - target[0]) * f,
            target[1] + (desired[1] - target[1]) * f,
            target[2] + (desired[2] - target[2]) * f,
        ];
        let bp = [p[0].floor() as i32, p[1].floor() as i32, p[2].floor() as i32];
        if let Some(st) = level.block_state(host, bp) {
            let id = st.block().id(host);
            if !is_passable_non_solid(&id) && id != "minecraft:water" {
                let back = ((i - 1) as f64 / (steps as f64)).max(0.28);
                return [
                    target[0] + (desired[0] - target[0]) * back,
                    target[1] + (desired[1] - target[1]) * back,
                    target[2] + (desired[2] - target[2]) * back,
                ];
            }
        }
        last_safe = p;
    }
    last_safe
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

// === Pixel-Perfect Anti-Aliased Rounded 9-Slice Drawing Primitives ===
/// Draws a 9-sliced 48x48 rounded sprite without EVER distorting corner curves!
fn draw_nine_slice_48(
    batch: &mut dyn DrawContext,
    sprite: &str,
    dst: [f32; 4],
    rad: f32,
    tint: u32,
) -> bool {
    let [x, y, w, h] = dst;
    if w <= 1.0 || h <= 1.0 {
        return true;
    }
    let c = rad.min(w * 0.48).min(h * 0.48).max(2.0);
    let mid_w = (w - c * 2.0).max(0.0);
    let mid_h = (h - c * 2.0).max(0.0);
    let s = 14.0; // source corner slice (14px out of 48px)
    let sm = 20.0; // source middle slice (48 - 28 = 20px)
    let t = Some(tint);

    // 4 crisp unstretched corners
    if !batch.sprite(sprite, [0.0, 0.0, s, s], [x, y, c, c], t) {
        return false;
    }
    let _ = batch.sprite(sprite, [48.0 - s, 0.0, s, s], [x + w - c, y, c, c], t);
    let _ = batch.sprite(sprite, [0.0, 48.0 - s, s, s], [x, y + h - c, c, c], t);
    let _ = batch.sprite(sprite, [48.0 - s, 48.0 - s, s, s], [x + w - c, y + h - c, c, c], t);

    // 4 stretched edges + center
    if mid_w > 0.1 {
        let _ = batch.sprite(sprite, [s, 0.0, sm, s], [x + c, y, mid_w, c], t);
        let _ = batch.sprite(sprite, [s, 48.0 - s, sm, s], [x + c, y + h - c, mid_w, c], t);
    }
    if mid_h > 0.1 {
        let _ = batch.sprite(sprite, [0.0, s, s, sm], [x, y + c, c, mid_h], t);
        let _ = batch.sprite(sprite, [48.0 - s, s, s, sm], [x + w - c, y + c, c, mid_h], t);
    }
    if mid_w > 0.1 && mid_h > 0.1 {
        let _ = batch.sprite(sprite, [s, s, sm, sm], [x + c, y + c, mid_w, mid_h], t);
    }
    true
}

/// Crisp rounded rectangle with smooth anti-aliased fill and optional rounded glow ring!
fn draw_round_box(
    batch: &mut dyn DrawContext,
    r: [f32; 4],
    rad: f32,
    fill: u32,
    border: Option<u32>,
) {
    // Soft floating drop shadow for modern layered glass depth
    let shadow = [r[0] + 1.0, r[1] + 2.0, r[2], r[3]];
    let _ = draw_nine_slice_48(batch, "poke_beasts:gui/rbox_fill", shadow, rad, 0x5202_050D);

    let skin = ACTIVE_SKIN.load(Ordering::Relaxed);
    match skin {
        1 => {
            // HYRULE PERGAMINO (Zelda RPG): Warm dark walnut/parchment, ornate double gold frame & 4 corner brass rivets!
            let h_fill = if fill == COL_SURFACE || fill == COL_SURFACE_HI {
                0xEC22_180E
            } else if fill == COL_CARD || fill == COL_CARD_HOV || fill == COL_CARD_SEL {
                0xE62E_2114
            } else {
                fill
            };
            batch.fill(r, h_fill);
            let gold_frame = border.unwrap_or(0xE8D4_AF37);
            // Outer border
            batch.fill([r[0], r[1], r[2], 1.2], gold_frame);
            batch.fill([r[0], r[1] + r[3] - 1.2, r[2], 1.2], gold_frame);
            batch.fill([r[0], r[1], 1.2, r[3]], gold_frame);
            batch.fill([r[0] + r[2] - 1.2, r[1], 1.2, r[3]], gold_frame);
            // Inner ornate hairline + 4 gold corner crests
            if r[2] > 18.0 && r[3] > 16.0 {
                batch.fill([r[0] + 2.5, r[1] + 2.5, r[2] - 5.0, 0.8], 0x55F3_D27A);
                batch.fill([r[0] + 2.5, r[1] + r[3] - 3.3, r[2] - 5.0, 0.8], 0x55F3_D27A);
                let rv = 0xFFD4_AF37;
                batch.fill([r[0] + 1.5, r[1] + 1.5, 2.5, 2.5], rv);
                batch.fill([r[0] + r[2] - 4.0, r[1] + 1.5, 2.5, 2.5], rv);
                batch.fill([r[0] + 1.5, r[1] + r[3] - 4.0, 2.5, 2.5], rv);
                batch.fill([r[0] + r[2] - 4.0, r[1] + r[3] - 4.0, 2.5, 2.5], rv);
            }
        }
        2 => {
            // POKÉLAB HOLO (Sci-Fi Crimson/Platinum Tech): Clean beveled steel-slate + crimson top tech bar!
            let p_fill = if fill == COL_SURFACE || fill == COL_SURFACE_HI {
                0xEC1B_2333
            } else if fill == COL_CARD || fill == COL_CARD_HOV || fill == COL_CARD_SEL {
                0xE824_2F44
            } else {
                fill
            };
            batch.fill(r, p_fill);
            if r[3] > 16.0 {
                batch.fill([r[0], r[1], r[2], 2.2], 0xFFFF_3B55);
            }
            let bc = border.unwrap_or(0xDDE2_E8F0);
            batch.fill([r[0], r[1] + r[3] - 1.2, r[2], 1.2], bc);
            batch.fill([r[0], r[1], 1.2, r[3]], bc);
            batch.fill([r[0] + r[2] - 1.2, r[1], 1.2, r[3]], bc);
            if r[2] > 24.0 && r[3] > 18.0 {
                batch.fill([r[0] + r[2] - 10.0, r[1] + 2.5, 8.0, 1.5], 0xCCFF_FFFF);
            }
        }
        3 => {
            // SAKURA MINIMAL (Pastel Zen Frosted Plum): Ultra-rounded plum glass + rose border + blossom petal dots!
            let s_fill = if fill == COL_SURFACE || fill == COL_SURFACE_HI {
                0xE422_1124
            } else if fill == COL_CARD || fill == COL_CARD_HOV || fill == COL_CARD_SEL {
                0xE02D_1830
            } else {
                fill
            };
            if !draw_nine_slice_48(batch, "poke_beasts:gui/rbox_fill", r, rad + 1.5, s_fill) {
                batch.fill(r, s_fill);
            }
            let sb = border.map_or(0xBBFF_9EC9, |c| if c == COL_BORDER { 0xBBFF_9EC9 } else { c });
            let _ = draw_nine_slice_48(batch, "poke_beasts:gui/rbox_ring", r, rad + 1.5, sb);
            if r[2] > 28.0 && r[3] > 18.0 {
                draw_capsule_shape(batch, [r[0] + r[2] - 8.5, r[1] + 3.5, 3.5, 3.5], 0xDDFF_B7D5);
                draw_capsule_shape(batch, [r[0] + r[2] - 13.5, r[1] + 5.0, 2.5, 2.5], 0xAAFF_D6E8);
            }
        }
        _ => {
            // CYBER OBSIDIAN (Neon Glass): Sleek rounded dark glass + glossy highlight + neon border!
            if !draw_nine_slice_48(batch, "poke_beasts:gui/rbox_fill", r, rad, fill) {
                batch.fill(r, fill);
            }
            if r[2] > rad * 2.0 + 4.0 && r[3] > 10.0 {
                batch.fill([r[0] + rad, r[1] + 1.0, r[2] - rad * 2.0, 1.0], 0x26FF_FFFF);
            }
            if let Some(bc) = border {
                let _ = draw_nine_slice_48(batch, "poke_beasts:gui/rbox_ring", r, rad, bc);
            }
        }
    }
}

/// Full-capsule rounded progress bar (`rcapsule.png` 32x16 sliced 8 | 16 | 8) for HP/XP/CD/Stats!
fn draw_capsule_shape(batch: &mut dyn DrawContext, r: [f32; 4], color: u32) {
    let [x, y, w, h] = r;
    if w <= 0.5 || h <= 0.5 {
        return;
    }
    let cap = (h * 0.5).min(w * 0.5);
    let mid = (w - cap * 2.0).max(0.0);
    let t = Some(color);
    if !batch.sprite("poke_beasts:gui/rcapsule", [0.0, 0.0, 8.0, 16.0], [x, y, cap, h], t) {
        batch.fill(r, color);
        return;
    }
    let _ = batch.sprite("poke_beasts:gui/rcapsule", [24.0, 0.0, 8.0, 16.0], [x + w - cap, y, cap, h], t);
    if mid > 0.1 {
        let _ = batch.sprite("poke_beasts:gui/rcapsule", [8.0, 0.0, 16.0, 16.0], [x + cap, y, mid, h], t);
    }
}

fn draw_round_bar(batch: &mut dyn DrawContext, r: [f32; 4], ratio: f32, fill_col: u32) {
    draw_capsule_shape(batch, r, 0xE006_0A14);
    let inner_w = (r[2] - 2.0) * ratio.clamp(0.0, 1.0);
    if inner_w > 1.2 {
        let bar_w = inner_w.max(r[3] - 2.0).min(r[2] - 2.0);
        let bar_h = (r[3] - 2.0).max(2.0);
        draw_capsule_shape(batch, [r[0] + 1.0, r[1] + 1.0, bar_w, bar_h], fill_col);
        // Glossy top-half sheen on HP / XP / CD bars
        if bar_h >= 4.0 && bar_w > 6.0 {
            let cap = (bar_h * 0.45).min(bar_w * 0.35);
            batch.fill([r[0] + 1.0 + cap, r[1] + 1.5, (bar_w - cap * 2.0).max(1.0), (bar_h * 0.32).max(1.0)], 0x42FF_FFFF);
        }
    }
}

fn draw_round_card(
    batch: &mut dyn DrawContext,
    r: [f32; 4],
    selected: bool,
    hover: bool,
    accent: u32,
) {
    let bg = if selected {
        COL_CARD_SEL
    } else if hover {
        COL_CARD_HOV
    } else {
        COL_CARD
    };
    let border = if selected || hover {
        accent
    } else {
        COL_BORDER
    };
    if selected {
        // Subtle outer neon halo behind the selected card
        let glow = [r[0] - 1.0, r[1] - 1.0, r[2] + 2.0, r[3] + 2.0];
        let _ = draw_nine_slice_48(batch, "poke_beasts:gui/rbox_ring", glow, 7.0, (accent & 0x00FF_FFFF) | 0x4800_0000);
    }
    draw_round_box(batch, r, 6.0, bg, Some(border));
    // Crisp left neon accent pill on selected/hovered cards
    if (selected || hover) && r[3] > 16.0 {
        let pill_a = if selected { 0xFF00_0000 } else { 0x9900_0000 };
        draw_capsule_shape(batch, [r[0] + 3.0, r[1] + 6.0, 2.5, r[3] - 12.0], (accent & 0x00FF_FFFF) | pill_a);
    }
}

fn draw_round_tab(
    batch: &mut dyn DrawContext,
    r: [f32; 4],
    label: &str,
    accent: u32,
    active: bool,
    hover: bool,
) {
    let (bg, border, txt) = if active {
        (accent, Some(0xFFFF_FFFF), 0xFF07_0B14)
    } else if hover {
        (COL_CARD_HOV, Some(accent), 0xFFFF_FFFF)
    } else {
        (0xD811_192B, Some(0x8833_4973), COL_TEXT)
    };
    draw_round_box(batch, r, 5.5, bg, border);
    if active && r[2] > 16.0 {
        draw_capsule_shape(batch, [r[0] + 8.0, r[1] + r[3] - 2.5, r[2] - 16.0, 2.0], 0xE6FF_FFFF);
    }
    let tw = batch.text_width(label);
    let tx = r[0] + ((r[2] - tw) * 0.5).max(3.0);
    let ty = r[1] + (r[3] - 8.0) * 0.5;
    batch.text(label, [tx, ty], txt, !active);
}

fn draw_round_btn(
    batch: &mut dyn DrawContext,
    r: [f32; 4],
    label: &str,
    accent: u32,
    hover: bool,
    enabled: bool,
) {
    let (bg, border, txt) = if !enabled {
        (0xA010_1522, Some(0x5528_3550), 0xFF64_748B)
    } else if hover {
        ((accent & 0x00FF_FFFF) | 0x5400_0000, Some(0xFFFF_FFFF), 0xFFFF_FFFF)
    } else {
        (0xE415_2139, Some((accent & 0x00FF_FFFF) | 0xBB00_0000), COL_TEXT)
    };
    if enabled && hover {
        let glow = [r[0] - 1.0, r[1] - 1.0, r[2] + 2.0, r[3] + 2.0];
        let _ = draw_nine_slice_48(batch, "poke_beasts:gui/rbox_ring", glow, 6.0, (accent & 0x00FF_FFFF) | 0x5500_0000);
    }
    draw_round_box(batch, r, 5.0, bg, border);
    if !label.is_empty() {
        let tw = batch.text_width(label);
        let tx = r[0] + ((r[2] - tw) * 0.5).max(4.0);
        let ty = r[1] + (r[3] - 8.0) * 0.5;
        batch.text(label, [tx, ty], txt, true);
    }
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

// === In-Game HUD + Silky-Smooth Rounded Health Bars + Radar + Cinematics ===
pub fn render_hud_post(host: &dyn ClientHost, batch: &mut dyn DrawContext) {
    // Keep open modal menus 100% clean (never bleed HUD behind menus!)
    if host.mod_screen().is_some() {
        return;
    }

    let [sw, sh] = batch.size();
    let now_ms = host.millis();
    let (cs, tracks) = {
        let mut st = state().lock().unwrap();
        let dt = if st.last_render_ms == 0 || now_ms <= st.last_render_ms {
            0.016_f64
        } else {
            ((now_ms - st.last_render_ms) as f64 * 0.001).clamp(0.002, 0.1)
        };
        st.last_render_ms = now_ms;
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
        (st.clone_for_render(), map)
    };

    // 1) Nightfall Multiplayer Cinematic
    if let Some(ref cin) = cs.cinematic
        && cs.cinematic_ticks_left > 0
    {
        render_nightfall_overlay(batch, sw, sh, cin, cs.cinematic_ticks_left, cs.cinematic_total);
        return;
    }

    // 2) Cinematic Capture Overlay
    if let Some(ref cap) = cs.capture_cin
        && cs.capture_ticks_left > 0
    {
        render_capture_overlay(batch, sw, sh, cap, cs.capture_ticks_left, cs.capture_ticks_total);
    }

    // 3) Duel 1v1 "VS" Clash Splash
    if let Some(ref vs) = cs.vs_banner
        && cs.vs_ticks_left > 0
    {
        render_vs_banner_overlay(batch, sw, sh, vs, cs.vs_ticks_left);
    }

    // 4) Silky-Smooth Rounded Floating Health Bars with Always-Visible HP Numbers!
    render_floating_health_bars(host, batch, sw, sh, &cs.nearby_bars, &tracks);

    // 5) Top-Left Rounded Active Companion Card (y = 20 so it NEVER covers `54 fps`!)
    if host.native_corner_shown(Corner::TopLeft) && !cs.party.is_empty() {
        let idx = cs.selected_slot.min(cs.party.len() - 1);
        let b = &cs.party[idx];
        let el = b.element();
        let accent = if b.shiny { COL_GOLD } else { el.color() };
        let card = [8.0, 20.0, 210.0, 68.0];
        draw_round_box(batch, card, 8.0, COL_SURFACE, Some(accent));

        // 3D Live Portrait in rounded dark recess
        let pbox = [14.0, 26.0, 44.0, 48.0];
        draw_round_box(batch, pbox, 6.0, 0xEE08_0D1A, Some((accent & 0x00FF_FFFF) | 0x8800_0000));
        let sp_scale = find_species(&b.kind).map_or(18.0, |s| s.gui_scale) * 0.58;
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

        let tx = 64.0;
        let bar_w = 146.0;
        let star = if b.shiny { "★ " } else { "" };
        let title = format!("{star}{}  Nv.{}", trunc(&b.name, 12), b.level);
        batch.text(&title, [tx, 25.0], if b.shiny { COL_GOLD } else { COL_TEXT }, true);

        let (status_txt, status_col) = if b.is_fainted() {
            ("DEBILITADO", COL_CRIMSON)
        } else if b.active {
            (b.order.label(), b.order.color())
        } else {
            ("EN ESFERA", COL_MUTED)
        };
        batch.text(el.label(), [tx, 36.0], el.color(), true);
        let st_w = batch.text_width(status_txt);
        batch.text(status_txt, [tx + bar_w - st_w, 36.0], status_col, true);

        // Rounded HP Capsule with crisp visible HP numbers!
        let hp_ratio = (b.hp / b.max_hp.max(1.0)).clamp(0.0, 1.0);
        let hp_col = if hp_ratio > 0.5 {
            COL_EMERALD
        } else if hp_ratio > 0.25 {
            COL_GOLD
        } else {
            COL_CRIMSON
        };
        draw_round_bar(batch, [tx, 47.0, bar_w, 9.5], hp_ratio, hp_col);
        let hp_txt = format!("HP {:.0}/{:.0}", b.hp, b.max_hp);
        let htw = batch.text_width(&hp_txt);
        batch.text(&hp_txt, [tx + (bar_w - htw) * 0.5, 47.5], 0xFFFF_FFFF, true);

        // Rounded XP Capsule
        let xp_ratio = (b.xp as f32 / b.xp_to_next().max(1) as f32).clamp(0.0, 1.0);
        draw_round_bar(batch, [tx, 59.0, bar_w, 4.5], xp_ratio, COL_CYAN);

        // Rounded Special Ability Capsule [B] (wide enough for full Spanish ability name!)
        let ab_ready = cs.special_cd_pct == 0;
        let ab_ratio = 1.0 - f32::from(cs.special_cd_pct) / 100.0;
        draw_round_bar(
            batch,
            [tx, 66.0, bar_w, 10.5],
            ab_ratio,
            if ab_ready { COL_GOLD } else { COL_VIOLET },
        );
        let ab_label = if ab_ready {
            format!("✦[H] {}", trunc(b.ability().name(), 19))
        } else {
            format!("⏳[H] {}%", 100 - cs.special_cd_pct)
        };
        batch.text(&ab_label, [tx + 5.0, 67.0], if ab_ready { 0xFF10_1420 } else { 0xFFFF_FFFF }, !ab_ready);

        // Rounded Keybind & Party Dots Pill below card + Quick 4-Move HUD Bar when deployed!
        let strip = [8.0, 91.0, 210.0, 14.0];
        draw_round_box(batch, strip, 5.0, 0xCC0A_101E, Some(0x773A_517D));
        for i in 0..cs.party.len() {
            let dot_x = 14.0 + (i as f32) * 11.0;
            let col = if cs.party[i].is_fainted() {
                COL_CRIMSON
            } else if i == idx {
                COL_GOLD
            } else if cs.party[i].active {
                COL_EMERALD
            } else {
                0xFF47_5569
            };
            draw_capsule_shape(batch, [dot_x, 95.5, 8.0, 5.0], col);
        }
        batch.text("[R]Menú [H]Hab [N]Mapa", [84.0, 94.0], COL_TEXT, true);

        // Quick 4-Move Bar right on HUD when active so all 4 moves are visible at a glance!
        if b.active && let Some(sp) = find_species(&b.kind) {
            let ms = sp.moveset();
            let mb = [8.0, 108.0, 210.0, 22.0];
            draw_round_box(batch, mb, 5.0, COL_SURFACE, Some(0x8838_BDF8));
            let cw = 50.0;
            for (mi, ab) in ms.iter().enumerate() {
                let mx = 11.0 + (mi as f32) * (cw + 1.5);
                draw_capsule_shape(batch, [mx, 111.5, 3.0, 15.0], ab.color());
                batch.text(&format!("[{}]", mi + 1), [mx + 5.0, 110.5], ab.color(), true);
                batch.text(trunc(ab.name(), 7), [mx + 5.0, 119.5], COL_TEXT, false);
            }
        }
    }

    // 6) Top-Right Rounded Status + Buffs + Nearby Rare/Shiny/Boss Radar Pill!
    if host.native_corner_shown(Corner::TopRight) {
        let badges = cs.buffs.summary_badges();
        let bw = 154.0;
        let bx = sw - bw - 8.0;
        let bh = if badges.is_empty() { 22.0 } else { 35.0 };
        draw_round_box(batch, [bx, 8.0, bw, bh], 7.0, COL_SURFACE, Some(COL_CYAN));
        batch.text(
            &format!("◆ POKEBEASTS  {}/{}", cs.caught.len(), SPECIES.len()),
            [bx + 9.0, 14.0],
            COL_CYAN,
            true,
        );
        if !badges.is_empty() {
            let line = badges.into_iter().take(3).collect::<Vec<_>>().join(" ");
            batch.text(&line, [bx + 9.0, 26.0], COL_GOLD, true);
        }

        let mut ny = 8.0 + bh + 4.0;
        if !cs.duel_status.is_empty() {
            draw_round_box(batch, [bx, ny, bw, 17.0], 6.0, 0xE63A_0C17, Some(COL_CRIMSON));
            batch.text(&cs.duel_status, [bx + 8.0, ny + 4.5], COL_CRIMSON, true);
            ny += 20.0;
        }
        if !cs.incoming_trade.is_empty() || !cs.incoming_duel.is_empty() {
            draw_round_box(batch, [bx, ny, bw, 17.0], 6.0, 0xE63B_2A08, Some(COL_GOLD));
            let msg = if !cs.incoming_duel.is_empty() {
                format!("⚔ Reto {} · [R]", trunc(&cs.incoming_duel, 8))
            } else {
                "⇄ Trade entrante · [R]".to_owned()
            };
            batch.text(&msg, [bx + 8.0, ny + 4.5], COL_GOLD, true);
            ny += 20.0;
        }

        if let Some((radar_col, radar_txt)) = find_radar_ping(host, &cs.nearby_bars) {
            draw_round_box(batch, [bx, ny, bw, 17.0], 6.0, 0xE614_0F2A, Some(radar_col));
            batch.text(&radar_txt, [bx + 8.0, ny + 4.5], radar_col, true);
        }
    }

    // 7) Rounded Mount Telemetry Pill above Hotbar when riding!
    if let Some(rslot) = cs.riding_slot
        && let Some(b) = cs.party.get(usize::from(rslot))
    {
        let txt = match b.mount_kind() {
            MountKind::Flying => format!("✈ {} · WASD+Mira · [ESP]Subir · [CTRL]Turbo · [M]Bajar", trunc(&b.name, 10)),
            MountKind::Aquatic => format!("🌊 {} · WASD+Mira · [ESP]Subir · [CTRL]Turbo · [M]Bajar", trunc(&b.name, 10)),
            _ => format!("⚡ {} · WASD · [ESP]Saltar · [CTRL]Turbo · [M]Bajar", trunc(&b.name, 11)),
        };
        let mw = (batch.text_width(&txt) + 22.0).clamp(184.0, sw - 24.0);
        let mx = (sw - mw) * 0.5;
        let my = sh - 60.0;
        let col = if b.mount_kind() == MountKind::Flying {
            COL_CYAN
        } else {
            COL_EMERALD
        };
        draw_round_box(batch, [mx, my, mw, 18.0], 7.0, COL_SURFACE, Some(col));
        let tw = batch.text_width(&txt);
        batch.text(&txt, [mx + (mw - tw) * 0.5, my + 5.0], COL_TEXT, true);
    }

    // 8) Top-Center Rounded Toast Banner
    if let Some(ref t) = cs.toast {
        let tw_max = batch.text_width(&t.title).max(batch.text_width(&t.subtitle)) + 28.0;
        let w = tw_max.clamp(174.0, (sw - 40.0).max(180.0));
        let x = (sw - w) * 0.5;
        draw_round_box(batch, [x, 10.0, w, 32.0], 8.0, COL_SURFACE, Some(t.color));
        let tx1 = x + (w - batch.text_width(&t.title)) * 0.5;
        let tx2 = x + (w - batch.text_width(&t.subtitle)) * 0.5;
        batch.text(&t.title, [tx1, 15.0], t.color, true);
        batch.text(&t.subtitle, [tx2, 26.5], COL_TEXT, true);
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

/// Crystal-clear, smooth 60-120 FPS ROUNDED Floating Health Bars with ALWAYS-visible HP numbers!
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
        if dist < 1.15 || dist > 30.0 {
            continue;
        }
        let Some(ndc) = host.project(world_pos) else {
            continue;
        };
        if ndc[2] <= 0.0 || ndc[0].abs() > 1.03 || ndc[1].abs() > 1.03 {
            continue;
        }
        let sx = (ndc[0] + 1.0) * 0.5 * sw;
        let sy = (1.0 - ndc[1]) * 0.5 * sh;

        let ratio = (bar.hp / bar.max_hp.max(1.0)).clamp(0.0, 1.0);
        let (border_col, hp_col) = match bar.relation {
            BarRelation::OwnBeast => (COL_EMERALD, if ratio > 0.35 { COL_EMERALD } else { COL_GOLD }),
            BarRelation::AllyBeast => (COL_CYAN, COL_CYAN),
            BarRelation::WildBoss => (COL_VIOLET, 0xFFD9_46EF),
            BarRelation::WildHostile => (COL_CRIMSON, if ratio > 0.5 { COL_CRIMSON } else if ratio > 0.25 { COL_ORANGE } else { COL_GOLD }),
            BarRelation::WildAnimal => (0xFF2D_D4BF, if ratio > 0.5 { 0xFF34_D399 } else if ratio > 0.25 { COL_GOLD } else { COL_CRIMSON }),
        };

        let focused = crosshair_eid == Some(bar.entity_id)
            || bar.relation == BarRelation::WildBoss
            || bar.catch_pct > 0
            || !bar.alert.is_empty();

        // Distant non-focused mobs: super compact rounded pill STILL showing exact HP numbers!
        if dist > 17.5 && !focused {
            let hp_num = format!("{:.0}/{:.0}", bar.hp.ceil(), bar.max_hp.ceil());
            let w = (batch.text_width(&hp_num) + 18.0).clamp(50.0, 74.0);
            let h = 14.5;
            let x = sx - w * 0.5;
            let y = sy - h;
            draw_round_box(batch, [x, y, w, h], 4.5, 0xCC0A_101E, Some((border_col & 0x00FF_FFFF) | 0xAA00_0000));
            draw_round_bar(batch, [x + 4.0, y + 8.5, w - 8.0, 4.0], ratio, hp_col);
            let nw = batch.text_width(&hp_num);
            batch.text(&hp_num, [x + (w - nw) * 0.5, y + 1.0], COL_TEXT, true);
            continue;
        }

        let badge = if bar.relation == BarRelation::WildBoss {
            "♛ "
        } else if bar.shiny {
            "★ "
        } else if bar.rank >= 2 {
            "✦ "
        } else if bar.rank == 1 {
            "◆ "
        } else {
            ""
        };

        let left_lbl = format!("{badge}{} N{}", trunc(&bar.name, 9), bar.level);
        let right_lbl = format!("{:.0}/{:.0}", bar.hp.ceil(), bar.max_hp.ceil());
        let lw = batch.text_width(&left_lbl);
        let rw = batch.text_width(&right_lbl);
        let catch_badge = if bar.catch_pct > 0 {
            format!("⚡{}%", bar.catch_pct)
        } else {
            String::new()
        };
        let cbw = if catch_badge.is_empty() { 0.0 } else { batch.text_width(&catch_badge) + 8.0 };

        let w = (lw + rw + 22.0 + cbw).clamp(84.0, 146.0);
        let h = 20.0;
        let x = sx - w * 0.5;
        let y = sy - h;

        // Ability warning above wild monster
        if !bar.alert.is_empty() {
            let aw = batch.text_width(&bar.alert) + 12.0;
            draw_round_box(batch, [sx - aw * 0.5, y - 13.0, aw, 11.5], 4.5, 0xEE7F_1D1D, Some(COL_GOLD));
            batch.text(&bar.alert, [sx - aw * 0.5 + 6.0, y - 11.2], COL_GOLD, true);
        }

        // Combat status pills (Burn / Freeze / Paralyze / Bleed — ignore bit 7 which encodes saddled!)
        if (bar.status_mask & 0x0F) != 0 {
            let mut pills = Vec::new();
            for st_kind in StatusKind::ALL {
                if (bar.status_mask & st_kind.bit()) != 0 {
                    pills.push(st_kind);
                }
            }
            let total_w = (pills.len() as f32) * 28.0 - 2.0;
            let mut px = sx - total_w * 0.5;
            let py_s = if bar.alert.is_empty() { y - 12.0 } else { y - 24.5 };
            for st_kind in pills {
                draw_round_box(batch, [px, py_s, 26.0, 10.0], 3.5, 0xEE0D_1324, Some(st_kind.color()));
                batch.text(st_kind.label(), [px + 3.0, py_s + 1.2], st_kind.color(), true);
                px += 28.0;
            }
        }

        // Sleek rounded obsidian pill card with glowing accent border!
        draw_round_box(batch, [x, y, w, h], 6.0, 0xD80A_101F, Some(border_col));

        // Element round dot + Name + Level on left, ALWAYS visible crisp HP/MAX on right!
        draw_capsule_shape(batch, [x + 4.5, y + 4.0, 4.0, 4.0], bar.element.color());
        let name_col = if bar.shiny {
            COL_GOLD
        } else if bar.relation == BarRelation::WildBoss {
            COL_VIOLET
        } else {
            COL_TEXT
        };
        batch.text(&left_lbl, [x + 10.5, y + 2.2], name_col, true);

        let hp_txt_col = if ratio > 0.5 {
            COL_EMERALD
        } else if ratio > 0.25 {
            COL_GOLD
        } else {
            COL_CRIMSON
        };
        batch.text(&right_lbl, [x + w - rw - cbw - 5.0, y + 2.2], hp_txt_col, true);

        // Optional golden rounded catch % pill when holding a Pokéball!
        if !catch_badge.is_empty() {
            let cx = x + w - cbw - 3.0;
            draw_round_box(batch, [cx, y + 2.0, cbw, 9.0], 3.5, 0xEE42_2A04, Some(COL_GOLD));
            batch.text(&catch_badge, [cx + 4.0, y + 2.6], COL_GOLD, true);
        }

        // Smooth glossy rounded HP capsule bar at bottom!
        draw_round_bar(batch, [x + 4.5, y + 12.0, w - 9.0, 5.2], ratio, hp_col);
    }
}

// === Cinematic Overlay 1: Nightfall Multiplayer (Heroic OR Scared/Huddle!) ===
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
            draw_round_card(batch, [cx, cy, card_w, ch], true, false, accent);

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

// === Cinematic Overlay 2: Rounded Capture Shake & Victory Card ===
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
        let bh = (sh * 0.09).clamp(18.0, 28.0);
        batch.fill([0.0, 0.0, sw, bh], 0xDC06_0913);
        batch.fill([0.0, sh - bh - 16.0, sw, bh + 16.0], 0xDC06_0913);
        batch.fill([0.0, sh - bh - 16.0, sw, 2.0], ball_col);

        let title = format!("CAPTURANDO A {}...", cap.target_name.to_uppercase());
        let tw = batch.text_width(&title);
        batch.text(&title, [(sw - tw) * 0.5, sh - bh - 9.0], COL_TEXT, true);

        let dot_y = sh - bh + 4.0;
        let pulse = (prog * std::f32::consts::TAU).sin() * 2.0;
        for s in 1..=3u8 {
            let dx = sw * 0.5 + (f32::from(s) - 2.0) * 20.0;
            let active = s <= cap.shakes;
            let col = if active { ball_col } else { 0x6647_5569 };
            let off = if s == cap.shakes { pulse } else { 0.0 };
            draw_capsule_shape(batch, [dx - 5.0 + off, dot_y, 10.0, 6.0], col);
        }
    } else if cap.stage == 1 || cap.stage == 2 {
        let dest_col = if cap.stage == 2 { COL_CYAN } else { COL_GOLD };
        let cw = 242.0_f32.min(sw - 24.0);
        let ch = 64.0;
        let cx = (sw - cw) * 0.5;
        let cy = sh * 0.14;
        draw_round_box(batch, [cx, cy, cw, ch], 10.0, COL_SURFACE_HI, Some(dest_col));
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
        let w = 204.0;
        let x = (sw - w) * 0.5;
        let y = sh * 0.16;
        draw_round_box(batch, [x, y, w, 30.0], 8.0, 0xEA2B_0912, Some(COL_CRIMSON));
        let msg = format!("✕ {} SE ESCAPÓ", trunc(&cap.target_name, 14));
        let tw = batch.text_width(&msg);
        batch.text(&msg, [x + (w - tw) * 0.5, y + 6.0], COL_CRIMSON, true);
        let sub = "¡Debilítalo más antes de lanzar!";
        let sw2 = batch.text_width(sub);
        batch.text(sub, [x + (w - sw2) * 0.5, y + 17.0], COL_MUTED, false);
    }
}

// === Cinematic Overlay 3: 1v1 Duel "VS" Clash ===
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

    batch.quad([[0.0, cy], [mid + 12.0, cy], [mid - 12.0, cy + bh], [0.0, cy + bh]], 0xDD8C_1124);
    batch.quad([[mid + 12.0, cy], [sw, cy], [sw, cy + bh], [mid - 12.0, cy + bh]], 0xDD0D_3B82);
    batch.quad(
        [[mid + 10.0, cy - 6.0], [mid + 16.0, cy - 6.0], [mid - 8.0, cy + bh + 6.0], [mid - 14.0, cy + bh + 6.0]],
        COL_GOLD,
    );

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

    draw_round_box(batch, [mid - 22.0, cy + bh * 0.5 - 12.0, 44.0, 24.0], 7.0, 0xFF0A_0D18, Some(COL_GOLD));
    batch.text("⚡VS⚡", [mid - 14.0, cy + bh * 0.5 - 4.0], COL_GOLD, true);
}

// === Responsive Rounded 5-Tab Main Screen & Healing Machine Screen ===
struct Layout {
    px: f32,
    py: f32,
    pw: f32,
    ph: f32,
}

fn main_layout(sw: f32, sh: f32) -> Layout {
    let sc = ui_scale();
    let pw = ((446.0 * sc).min(sw - 12.0)).clamp(330.0, sw - 12.0);
    let ph = ((256.0 * sc).min(sh - 12.0)).clamp(192.0, sh - 12.0);
    Layout {
        px: (sw - pw) * 0.5,
        py: (sh - ph) * 0.5,
        pw,
        ph,
    }
}

fn tab_rects(l: &Layout) -> [(MainTab, [f32; 4]); 3] {
    let start_x = l.px + 68.0;
    let avail = (l.pw - 98.0).max(180.0);
    let gap = 5.0;
    let tw = (avail - gap * 2.0) / 3.0;
    let tabs = [MainTab::Team, MainTab::PcBox, MainTab::BeastInfo];
    let mut out = [(MainTab::Team, [0.0; 4]); 3];
    for (i, t) in tabs.iter().enumerate() {
        out[i] = (*t, [start_x + (i as f32) * (tw + gap), l.py + 6.0, tw, 18.0]);
    }
    out
}

fn compendium_tab_rects(l: &Layout) -> [(CompendiumTab, [f32; 4]); 3] {
    let start_x = l.px + 68.0;
    let avail = (l.pw - 98.0).max(180.0);
    let gap = 5.0;
    let tw = (avail - gap * 2.0) / 3.0;
    let tabs = [CompendiumTab::Recipes, CompendiumTab::Guide, CompendiumTab::Bestiary];
    let mut out = [(CompendiumTab::Recipes, [0.0; 4]); 3];
    for (i, t) in tabs.iter().enumerate() {
        out[i] = (*t, [start_x + (i as f32) * (tw + gap), l.py + 6.0, tw, 18.0]);
    }
    out
}

/// Trims text with an ellipsis so it NEVER overflows `max_w` pixels on any UI scale.
fn fit_text(batch: &mut dyn DrawContext, text: &str, max_w: f32) -> String {
    if max_w <= 8.0 || batch.text_width(text) <= max_w {
        return text.to_owned();
    }
    let mut out = String::new();
    for ch in text.chars() {
        let mut cand = out.clone();
        cand.push(ch);
        cand.push('…');
        if batch.text_width(&cand) > max_w {
            break;
        }
        out.push(ch);
    }
    out.push('…');
    out
}

pub fn render_screen_post(host: &dyn ClientHost, batch: &mut dyn DrawContext, mouse: [f32; 2]) {
    let [sw, sh] = batch.size();
    let (mode, cs) = {
        let mut st = state().lock().unwrap();
        st.last_screen_size = [sw, sh];
        (st.screen_mode, st.clone_for_render())
    };

    let hover_id = compute_hover_id(mode, sw, sh, mouse, &cs);
    {
        let mut st = state().lock().unwrap();
        if hover_id != 0 && hover_id != st.last_hover_id {
            let sp = SoundPlay::ui("poke_beasts:ui.hover").with_volume(0.28).with_pitch(1.06);
            let _ = host.play_local_sound(&sp, 0);
        }
        st.last_hover_id = hover_id;
    }

    if mode == ScreenMode::HealingMachine {
        render_heal_machine_screen(batch, sw, sh, mouse, &cs);
        return;
    }
    if mode == ScreenMode::RadialWheel {
        render_radial_wheel_screen(batch, sw, sh, mouse, &cs);
        return;
    }
    if mode == ScreenMode::Shop {
        render_shop_screen(batch, sw, sh, mouse, &cs);
        return;
    }
    if mode == ScreenMode::WorldMap {
        render_world_map_screen(batch, sw, sh, mouse, &cs);
        return;
    }

    batch.fill_gradient([0.0, 0.0, sw, sh], 0xC604_0710, 0xDA0A_0F20);
    let l = main_layout(sw, sh);
    let by = l.py + 30.0;
    let bh = l.ph - 36.0;
    let close_r = [l.px + l.pw - 26.0, l.py + 6.0, 18.0, 18.0];

    // Separate Menu [O]: Camera Cenital, Zoom & Interface Settings!
    if mode == ScreenMode::SettingsMenu {
        draw_round_box(batch, [l.px, l.py, l.pw, l.ph], 10.0, COL_SURFACE, Some(COL_GOLD));
        draw_round_box(batch, [l.px + 8.0, l.py + 6.0, 74.0, 18.0], 5.5, COL_GOLD, Some(0xFFFF_F3B0));
        batch.text("⚙ AJUSTES", [l.px + 13.0, l.py + 11.0], 0xFF0A_101F, true);
        let hdr = fit_text(batch, "Cámara Cenital, Zoom e Interfaz  [O]", (l.pw - 120.0).max(80.0));
        batch.text(&hdr, [l.px + 88.0, l.py + 11.0], COL_TEXT, true);
        draw_round_btn(batch, close_r, "×", COL_CRIMSON, in_rect(mouse, close_r), true);
        render_tab_settings(batch, &l, by, bh, mouse, &cs);
        return;
    }

    // Separate Menu [J]: Recipes, Guide & Bestiary Compendium!
    if mode == ScreenMode::CompendiumMenu {
        draw_round_box(batch, [l.px, l.py, l.pw, l.ph], 10.0, COL_SURFACE, Some(COL_ORANGE));
        draw_round_box(batch, [l.px + 8.0, l.py + 6.0, 56.0, 18.0], 5.5, COL_ORANGE, Some(0xFFFF_D6A5));
        batch.text("📖 GUÍA", [l.px + 14.0, l.py + 11.0], 0xFF0A_101F, true);
        let crects = compendium_tab_rects(&l);
        let clabels = [
            ("RECETAS".to_owned(), COL_ORANGE),
            ("GUÍA".to_owned(), COL_VIOLET),
            (format!("BESTIARIO ({})", cs.caught.len()), COL_GOLD),
        ];
        for (i, (t, r)) in crects.iter().enumerate() {
            draw_round_tab(batch, *r, &clabels[i].0, clabels[i].1, cs.compendium_tab == *t, in_rect(mouse, *r));
        }
        draw_round_btn(batch, close_r, "×", COL_CRIMSON, in_rect(mouse, close_r), true);
        match cs.compendium_tab {
            CompendiumTab::Recipes => render_tab_recipes(batch, &l, by, bh, mouse, &cs),
            CompendiumTab::Guide => render_tab_guide(batch, &l, by, bh),
            CompendiumTab::Bestiary => render_tab_bestiary(batch, &l, by, bh, mouse, &cs),
        }
        return;
    }

    // Main Menu [R]: ONLY Team, PC Box & PokeBeast Info/Saddle!
    draw_round_box(batch, [l.px, l.py, l.pw, l.ph], 10.0, COL_SURFACE, Some(COL_CYAN));
    draw_round_box(batch, [l.px + 8.0, l.py + 6.0, 56.0, 18.0], 5.5, COL_CRIMSON, Some(0xFFFF_8FA0));
    batch.text("POKEBEAST", [l.px + 11.0, l.py + 11.0], 0xFFFF_FFFF, true);

    let trects = tab_rects(&l);
    let tab_labels = [
        (format!("EQUIPO ({})", cs.party.len()), COL_EMERALD),
        (format!("CAJA PC ({})", cs.pc.len()), COL_CYAN),
        ("✦ POKEBEAST".to_owned(), COL_GOLD),
    ];
    for (i, (t, r)) in trects.iter().enumerate() {
        draw_round_tab(batch, *r, &tab_labels[i].0, tab_labels[i].1, cs.tab == *t, in_rect(mouse, *r));
    }

    draw_round_btn(batch, close_r, "×", COL_CRIMSON, in_rect(mouse, close_r), true);

    match cs.tab {
        MainTab::Team => render_tab_team(batch, &l, by, bh, mouse, &cs),
        MainTab::PcBox => render_tab_pc(batch, &l, by, bh, mouse, &cs),
        MainTab::BeastInfo => render_tab_beast_info(batch, &l, by, bh, mouse, &cs),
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
    let card_w = (left_w - 6.0) * 0.5;
    let card_h = ((bh - 10.0) / 3.0).floor().max(54.0);

    for slot in 0..MAX_PARTY {
        let col = (slot % 2) as f32;
        let row = (slot / 2) as f32;
        let r = [l.px + 10.0 + col * (card_w + 6.0), by + 2.0 + row * (card_h + 4.0), card_w, card_h];
        let sel = slot == cs.selected_slot;
        let hov = in_rect(mouse, r);
        if let Some(b) = cs.party.get(slot) {
            let ac = if b.shiny { COL_GOLD } else { b.element().color() };
            draw_round_card(batch, r, sel, hov, ac);
            let sp_sc = find_species(&b.kind).map_or(17.0, |s| s.gui_scale) * (card_h / 128.0);
            let _ = batch.entity(
                &make_gui_entity(&b.kind, &b.variant),
                GuiEntityView::new(
                    [r[0] + 4.0, r[1] + 4.0, r[0] + 36.0, r[1] + card_h - 14.0],
                    sp_sc,
                    0.06,
                    GuiEntityLook::Turned {
                        yaw: ((cs.tick as f32) * 1.15 + (slot as f32) * 45.0) % 360.0,
                        pitch: 6.0,
                    },
                ),
            );
            let star = if b.shiny { "★" } else { "" };
            batch.text(&format!("{star}{}", trunc(&b.name, 8)), [r[0] + 38.0, r[1] + 6.0], if b.shiny { COL_GOLD } else { COL_TEXT }, true);
            batch.text(&format!("Nv.{} · {:.0}/{:.0}", b.level, b.hp, b.max_hp), [r[0] + 38.0, r[1] + 17.0], COL_CYAN, false);
            let (st_txt, st_col) = if b.is_fainted() {
                ("KO", COL_CRIMSON)
            } else if b.active {
                ("ACTIVO", COL_EMERALD)
            } else {
                ("LISTO", COL_MUTED)
            };
            batch.text(st_txt, [r[0] + 38.0, r[1] + 28.0], st_col, true);
            draw_round_bar(
                batch,
                [r[0] + 6.0, r[1] + card_h - 10.5, r[2] - 12.0, 6.0],
                b.hp / b.max_hp.max(1.0),
                if b.is_fainted() { COL_CRIMSON } else { COL_EMERALD },
            );
        } else {
            draw_round_card(batch, r, false, false, 0x5533_4155);
            let etw = batch.text_width("— Vacío —");
            batch.text("— Vacío —", [r[0] + (r[2] - etw) * 0.5, r[1] + card_h * 0.42], 0xFF47_5569, false);
        }
    }

    // Right Rounded Inspector & Fighter Controls
    let rx = l.px + left_w + 18.0;
    let rw = l.pw - left_w - 28.0;
    draw_round_box(batch, [rx, by + 2.0, rw, bh - 4.0], 8.0, COL_SURFACE, Some(COL_BORDER));

    if let Some(b) = cs.party.get(cs.selected_slot) {
        let el = b.element();
        let ac = if b.shiny { COL_GOLD } else { el.color() };
        let top_h = (bh * 0.44).clamp(78.0, 112.0);
        let vw = (rw * 0.36).clamp(70.0, 94.0);

        let view_r = [rx + 7.0, by + 8.0, vw, top_h - 4.0];
        draw_round_box(batch, view_r, 7.0, 0xEE07_0C18, Some(ac));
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

        let ix = rx + vw + 13.0;
        let iw = rw - vw - 20.0;
        let star = if b.shiny || b.evolved { "★ " } else { "" };
        let evo_tag = if b.evolved { " [EVO]" } else { "" };
        batch.text(&format!("{star}{}{evo_tag}", trunc(&b.name, 13)), [ix, by + 8.0], ac, true);
        batch.text(&format!("Nv.{} {} · {}", b.level, b.rank_badge(), el.label()), [ix, by + 17.5], COL_TEXT, true);
        batch.text(&format!("{} · {}", b.nature.label(), b.trait_kind.label()), [ix, by + 26.5], COL_GOLD, false);
        batch.text(
            &format!("IV {} ({}/{}/{}/{}) · {}", b.iv_grade(), b.iv_hp, b.iv_atk, b.iv_def, b.iv_spd, b.trait_kind.desc()),
            [ix, by + 35.5],
            COL_MUTED,
            false,
        );

        // Rounded capsule stat comparison bars!
        let bar_x = ix + 24.0;
        let bar_w = (iw - 26.0).max(40.0);
        batch.text("HP", [ix, by + 45.5], COL_EMERALD, true);
        draw_round_bar(batch, [bar_x, by + 46.5, bar_w, 5.0], (b.max_hp / 160.0).clamp(0.10, 1.0), COL_EMERALD);
        batch.text("ATQ", [ix, by + 53.5], COL_CRIMSON, true);
        draw_round_bar(batch, [bar_x, by + 54.5, bar_w, 5.0], (b.atk / 32.0).clamp(0.10, 1.0), COL_CRIMSON);
        let vel: f32 = match b.mount_kind() {
            MountKind::Flying => 1.38,
            MountKind::FastGround => 1.28,
            MountKind::Aquatic => 1.20,
            MountKind::Ground => 1.05,
        } * b.nature.speed_mult() * b.trait_kind.speed_mult();
        batch.text("VEL", [ix, by + 61.5], COL_CYAN, true);
        draw_round_bar(batch, [bar_x, by + 62.5, bar_w, 5.0], (vel / 1.65_f32).clamp(0.14, 1.0), COL_CYAN);

        // Lv.30 Evolution preview & 4-move hint!
        let evo_line = if b.evolved {
            "★ Forma Evolucionada Nv.30 Activa".to_owned()
        } else if let Some(sp) = find_species(&b.kind) {
            format!("Evo Nv.{EVOLUTION_LEVEL}: {}", trunc(&sp.evolved_name(), 18))
        } else {
            format!("✦ {}", b.ability().name())
        };
        batch.text(&evo_line, [ix, by + 70.5], COL_VIOLET, true);

        let nick_y = by + top_h + 7.0;
        let nick_r = [rx + 7.0, nick_y, rw - 60.0, 16.5];
        let up_r = [rx + rw - 49.0, nick_y, 20.0, 16.5];
        let dn_r = [rx + rw - 27.0, nick_y, 20.0, 16.5];
        if cs.editing_name {
            draw_round_box(batch, nick_r, 5.0, 0xFF0A_1224, Some(COL_GOLD));
            batch.text(&format!("{}_", cs.name_buf), [nick_r[0] + 6.0, nick_r[1] + 4.5], COL_GOLD, true);
        } else {
            draw_round_btn(batch, nick_r, "✎ Cambiar Apodo", COL_CYAN, in_rect(mouse, nick_r), true);
        }
        draw_round_btn(batch, up_r, "▲", COL_BORDER, in_rect(mouse, up_r), cs.selected_slot > 0);
        draw_round_btn(batch, dn_r, "▼", COL_BORDER, in_rect(mouse, dn_r), cs.selected_slot + 1 < cs.party.len());

        let rem_h = (bh - (top_h + 30.0)).max(72.0);
        let rh = ((rem_h - 14.0) / 4.0).clamp(15.5, 21.0);
        let r1 = nick_y + 20.0;
        let r2 = r1 + rh + 3.5;
        let r3 = r2 + rh + 3.5;
        let r4 = r3 + rh + 3.5;

        let btn_w = (rw - 18.0) * 0.5;
        let ow = (rw - 22.0) / 3.0;

        let b_dep = [rx + 7.0, r1, btn_w, rh];
        let b_mnt = [rx + 11.0 + btn_w, r1, btn_w, rh];
        draw_round_btn(
            batch,
            b_dep,
            if b.active { "Guardar [G]" } else { "Sacar [G]" },
            if b.active { COL_GOLD } else { COL_EMERALD },
            in_rect(mouse, b_dep),
            !b.is_fainted(),
        );
        draw_round_btn(
            batch,
            b_mnt,
            if b.saddled { "✦ Ficha (Silla ✓)" } else { "🐴 Ficha / Silla" },
            if b.saddled { COL_EMERALD } else { COL_GOLD },
            in_rect(mouse, b_mnt),
            true,
        );

        let b_atk = [rx + 7.0, r2, ow, rh];
        let b_def = [rx + 11.0 + ow, r2, ow, rh];
        let b_sty = [rx + 15.0 + ow * 2.0, r2, ow, rh];
        draw_round_btn(batch, b_atk, "⚔ Atq", COL_CRIMSON, b.order == BeastOrder::Attack || in_rect(mouse, b_atk), true);
        draw_round_btn(batch, b_def, "🛡 Def", COL_CYAN, b.order == BeastOrder::Defend || in_rect(mouse, b_def), true);
        draw_round_btn(batch, b_sty, "✋ Quieto", COL_GOLD, b.order == BeastOrder::Stay || in_rect(mouse, b_sty), true);

        let b_pc = [rx + 7.0, r3, btn_w, rh];
        let b_rel = [rx + 11.0 + btn_w, r3, btn_w, rh];
        draw_round_btn(batch, b_pc, "💻 A Caja PC", COL_CYAN, in_rect(mouse, b_pc), cs.pc.len() < MAX_PC);
        draw_round_btn(batch, b_rel, "✕ Liberar", COL_CRIMSON, in_rect(mouse, b_rel), true);

        let b_l = [rx + 7.0, r4, btn_w, rh];
        let b_r = [rx + 11.0 + btn_w, r4, btn_w, rh];
        if !cs.incoming_trade.is_empty() {
            draw_round_btn(batch, b_l, "✓ Aceptar Trade", COL_EMERALD, in_rect(mouse, b_l), true);
            draw_round_btn(batch, b_r, "✕ Rechazar", COL_CRIMSON, in_rect(mouse, b_r), true);
        } else if !cs.incoming_duel.is_empty() {
            draw_round_btn(batch, b_l, "⚔ Aceptar Duelo", COL_GOLD, in_rect(mouse, b_l), true);
            draw_round_btn(batch, b_r, "✕ Rechazar", COL_CRIMSON, in_rect(mouse, b_r), true);
        } else if let Some(peer) = cs.peers.first() {
            draw_round_btn(batch, b_l, &format!("⇄ {}", trunc(peer, 9)), COL_CYAN, in_rect(mouse, b_l), true);
            draw_round_btn(batch, b_r, &format!("⚔ {}", trunc(peer, 9)), COL_VIOLET, in_rect(mouse, b_r), true);
        } else {
            let b_sheet = [rx + 7.0, r4, rw - 14.0, rh];
            draw_round_btn(
                batch,
                b_sheet,
                "✦ Ver Características y Silla",
                COL_GOLD,
                in_rect(mouse, b_sheet),
                true,
            );
        }
    } else {
        batch.text("¡Lanza una Esfera a un animal o monstruo!", [rx + 14.0, by + 66.0], COL_CYAN, true);
        batch.text("Pulsa [J] para abrir Recetas y Guía.", [rx + 14.0, by + 82.0], COL_MUTED, false);
        batch.text("Pulsa [O] para Cámara Cenital y Temas.", [rx + 14.0, by + 94.0], COL_MUTED, false);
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
        &format!("CAJA PC · Pág {}/3 · Capturas >6 llegan aquí (clic para pasar al Equipo)", cs.pc_page + 1),
        [l.px + 12.0, by + 3.0],
        COL_CYAN,
        true,
    );

    let cw = (l.pw - 36.0) / 4.0;
    let ch = ((bh - 40.0) / 3.0).floor().max(48.0);
    for i in 0..per_page {
        let col = (i % 4) as f32;
        let row = (i / 4) as f32;
        let r = [l.px + 12.0 + col * (cw + 4.0), by + 16.0 + row * (ch + 4.0), cw, ch];
        let idx = start + i;
        if let Some(b) = cs.pc.get(idx) {
            let ac = if b.shiny { COL_GOLD } else { b.element().color() };
            draw_round_card(batch, r, in_rect(mouse, r), false, ac);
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
            batch.text(&format!("Nv.{}", b.level), [r[0] + 36.0, r[1] + 17.0], COL_CYAN, false);
            batch.text(&format!("HP {:.0}/{:.0}", b.hp, b.max_hp), [r[0] + 36.0, r[1] + 28.0], COL_MUTED, false);
            batch.text("→ Equipo", [r[0] + 36.0, r[1] + ch - 12.0], COL_EMERALD, true);
        } else {
            draw_round_card(batch, r, false, false, 0x442D_4066);
            batch.text("Vacío", [r[0] + (cw - 24.0) * 0.5, r[1] + ch * 0.42], 0xFF33_4155, false);
        }
    }

    let py = by + bh - 18.0;
    let prev_r = [l.px + 12.0, py, 78.0, 16.5];
    let next_r = [l.px + l.pw - 90.0, py, 78.0, 16.5];
    draw_round_btn(batch, prev_r, "◀ Ant", COL_CYAN, in_rect(mouse, prev_r), cs.pc_page > 0);
    draw_round_btn(batch, next_r, "Sig ▶", COL_CYAN, in_rect(mouse, next_r), cs.pc_page < 2);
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
        [l.px + 12.0, by + 3.0],
        COL_GOLD,
        true,
    );

    let cw = (l.pw - 36.0) / 4.0;
    let ch = ((bh - 40.0) / 3.0).floor().max(48.0);
    for i in 0..per_page {
        let Some(sp) = SPECIES.get(start + i) else { break };
        let col = (i % 4) as f32;
        let row = (i / 4) as f32;
        let r = [l.px + 12.0 + col * (cw + 4.0), by + 16.0 + row * (ch + 4.0), cw, ch];
        let caught = cs.caught.contains(sp.id);
        let ac = if caught { sp.element.color() } else { 0x6647_5569 };
        draw_round_card(batch, r, caught, in_rect(mouse, r), ac);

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
    let prev_r = [l.px + 12.0, py, 78.0, 16.5];
    let next_r = [l.px + l.pw - 90.0, py, 78.0, 16.5];
    draw_round_btn(batch, prev_r, "◀ Ant", COL_GOLD, in_rect(mouse, prev_r), page > 0);
    draw_round_btn(batch, next_r, "Sig ▶", COL_GOLD, in_rect(mouse, next_r), page + 1 < total_pages);
}

// === Tab 4: Visual 3x3 Recipe Book (ALL 20 SIMPLIFIED Recipes with REAL 3D Item Icons!) ===
struct RecipeSpec {
    title: &'static str,
    count: u8,
    desc1: &'static str,
    desc2: &'static str,
    ingredients: &'static str,
    grid: [char; 9],
    result_code: char,
}

// Grid item codes:
// I=iron, G=gold, D=diamond, R=red_dye, A=redstone, L=lapis, S=string, U=leather,
// Z=sugar, C=glass, W=red_wool, Q=blue_wool, Y=white_wool, V=cobblestone, X=coal, T=stick, H=wheat, P=paper, K=book
const RECIPES: &[RecipeSpec] = &[
    RecipeSpec {
        title: "Esfera de Captura",
        count: 4,
        desc1: "¡Súper fácil! Captura animales y monstruos.",
        desc2: "Debilítalos primero y lanza con clic der.",
        ingredients: "1 Tinte Rojo + 1 Hierro + 3 Adoquín",
        grid: [' ', 'R', ' ', 'V', 'I', 'V', ' ', 'V', ' '],
        result_code: '0',
    },
    RecipeSpec {
        title: "Super Esfera",
        count: 4,
        desc1: "x1.65 probabilidad de captura (rinde x4).",
        desc2: "Ideal para animales grandes y monstruos.",
        ingredients: "1 Carbón + 3 Hierro + 1 Esfera Captura",
        grid: [' ', 'X', ' ', 'I', '0', 'I', ' ', 'I', ' '],
        result_code: '1',
    },
    RecipeSpec {
        title: "Esfera Oscura",
        count: 4,
        desc1: "x2.2 probabilidad a monstruos y de noche.",
        desc2: "Súper económica para Jefes Alfa nocturnos.",
        ingredients: "4 Carbón + 1 Esfera de Captura",
        grid: [' ', 'X', ' ', 'X', '0', 'X', ' ', 'X', ' '],
        result_code: '2',
    },
    RecipeSpec {
        title: "Master Esfera",
        count: 2,
        desc1: "100% captura garantizada siempre.",
        desc2: "Sin amatista: solo Diamante + Oro + Super.",
        ingredients: "1 Diamante + 3 Oro + 1 Super Esfera",
        grid: [' ', 'D', ' ', 'G', '1', 'G', ' ', 'G', ' '],
        result_code: '3',
    },
    RecipeSpec {
        title: "Máquina de Curación",
        count: 1,
        desc1: "ÚNICO modo de curar al equipo (1-6).",
        desc2: "Colócala y clic derecho (PC no se cura).",
        ingredients: "6 Hierro + 1 Cristal + 1 Redstone",
        grid: ['I', 'C', 'I', 'I', 'A', 'I', 'I', 'I', 'I'],
        result_code: '4',
    },
    RecipeSpec {
        title: "Libro de Recetas",
        count: 1,
        desc1: "Abre esta guía visual con clic derecho.",
        desc2: "Todas las recetas están en tu Mesa verde.",
        ingredients: "1 Redstone + 3 Papel + 1 Libro",
        grid: [' ', 'A', ' ', 'P', 'K', 'P', ' ', 'P', ' '],
        result_code: '5',
    },
    RecipeSpec {
        title: "Silbato de Bestias",
        count: 1,
        desc1: "Abre el menú PokeBeasts sin usar teclado.",
        desc2: "También puedes pulsar [R] cuando quieras.",
        ingredients: "3 Hierro + 2 Hilo",
        grid: [' ', 'I', ' ', 'I', 'S', 'I', ' ', 'S', ' '],
        result_code: '6',
    },
    RecipeSpec {
        title: "Montura de Bestias",
        count: 1,
        desc1: "Clic derecho a tu compañero para montarlo.",
        desc2: "Control 100% manual (o tecla [M]).",
        ingredients: "3 Cuero + 2 Hilo + 1 Hierro",
        grid: ['U', 'U', 'U', 'S', 'I', 'S', ' ', ' ', ' '],
        result_code: '7',
    },
    RecipeSpec {
        title: "Caramelo de XP",
        count: 4,
        desc1: "Da +180 XP al instante a tu compañero.",
        desc2: "Sube a Nv.20 (Alfa) y Nv.40 (Legendario).",
        ingredients: "4 Azúcar + 1 Trigo",
        grid: [' ', 'Z', ' ', 'Z', 'H', 'Z', ' ', 'Z', ' '],
        result_code: '8',
    },
    RecipeSpec {
        title: "Látigo de Domador",
        count: 1,
        desc1: "¡Crafteo Día 1! Deja enemigos en 1 HP.",
        desc2: "Nunca mata: captura fácil sin accidentes.",
        ingredients: "2 Palos + 2 Hilo",
        grid: [' ', ' ', 'S', ' ', 'T', 'S', 'T', ' ', ' '],
        result_code: '9',
    },
    RecipeSpec {
        title: "Espada Alfa",
        count: 1,
        desc1: "Marca objetivos: tus bestias hacen +25% daño.",
        desc2: "Arma cuerpo a cuerpo potente y fácil.",
        ingredients: "1 Hierro + 1 Diamante + 1 Palo",
        grid: [' ', 'I', ' ', ' ', 'D', ' ', ' ', 'T', ' '],
        result_code: 'a',
    },
    RecipeSpec {
        title: "Báculo Astral",
        count: 1,
        desc1: "Dispara rayo arcano con clic derecho.",
        desc2: "Reduce 35% el cooldown de habilidades [H].",
        ingredients: "1 Oro + 1 Lapislázuli + 1 Palo",
        grid: [' ', 'G', ' ', ' ', 'L', ' ', ' ', 'T', ' '],
        result_code: 'b',
    },
    RecipeSpec {
        title: "Gorra Entrenador",
        count: 1,
        desc1: "+15% Captura y muestra % en barras.",
        desc2: "¡Solo Lana Roja! Crafteable al inicio.",
        ingredients: "5 Lana Roja",
        grid: ['W', 'W', 'W', 'W', ' ', 'W', ' ', ' ', ' '],
        result_code: 'c',
    },
    RecipeSpec {
        title: "Chaqueta Entrenador",
        count: 1,
        desc1: "+20% Vida Máxima a tus compañeros.",
        desc2: "¡Pura Lana! Estilo entrenador Pokémon.",
        ingredients: "7 Lana Azul + 1 Lana Blanca",
        grid: ['Q', ' ', 'Q', 'Q', 'Q', 'Q', 'Q', 'Y', 'Q'],
        result_code: 'd',
    },
    RecipeSpec {
        title: "Pantalón Entrenador",
        count: 1,
        desc1: "+20% Velocidad de compañeros y monturas.",
        desc2: "¡Pura Lana! Sin hierro ni cuero.",
        ingredients: "5 Lana Azul + 2 Lana Blanca",
        grid: ['Q', 'Q', 'Q', 'Q', ' ', 'Q', 'Y', ' ', 'Y'],
        result_code: 'e',
    },
    RecipeSpec {
        title: "Botas Entrenador",
        count: 1,
        desc1: "+20% Experiencia ganada en combate.",
        desc2: "¡Pura Lana! Completa tu set fácilmente.",
        ingredients: "2 Lana Roja + 2 Lana Blanca",
        grid: ['W', ' ', 'W', 'Y', ' ', 'Y', ' ', ' ', ' '],
        result_code: 'f',
    },
    RecipeSpec {
        title: "Corona Alfa",
        count: 1,
        desc1: "+35% ATQ Bestias, +20% Cap, +25% Hab.",
        desc2: "Set Campeón Alfa sin amatista.",
        ingredients: "2 Oro + 1 Diamante + 2 Hierro",
        grid: ['G', 'D', 'G', 'I', ' ', 'I', ' ', ' ', ' '],
        result_code: 'g',
    },
    RecipeSpec {
        title: "Peto Campeón Alfa",
        count: 1,
        desc1: "+35% HP Bestias y Aura de Resistencia.",
        desc2: "Set Campeón Alfa resistente y accesible.",
        ingredients: "5 Hierro + 2 Oro + 1 Diamante",
        grid: ['I', ' ', 'I', 'G', 'D', 'G', 'I', 'I', 'I'],
        result_code: 'h',
    },
    RecipeSpec {
        title: "Grebas Campeón Alfa",
        count: 1,
        desc1: "+35% Velocidad y -20% Cooldown [H].",
        desc2: "Set Campeón Alfa (solo Oro + Hierro).",
        ingredients: "3 Oro + 4 Hierro",
        grid: ['G', 'G', 'G', 'I', ' ', 'I', 'I', ' ', 'I'],
        result_code: 'i',
    },
    RecipeSpec {
        title: "Botas Campeón Alfa",
        count: 1,
        desc1: "+35% Experiencia para subir rápido a Nv.50.",
        desc2: "Set Campeón Alfa (solo Oro + Hierro).",
        ingredients: "2 Oro + 2 Hierro",
        grid: ['G', ' ', 'G', 'I', ' ', 'I', ' ', ' ', ' '],
        result_code: 'j',
    },
];

fn item_for_code(k: &ModKeys, code: char) -> Option<ItemKey> {
    match code {
        'I' => Some(k.v_iron),
        'G' => Some(k.v_gold),
        'D' => Some(k.v_diamond),
        'R' => Some(k.v_red_dye),
        'A' => Some(k.v_redstone),
        'L' => Some(k.v_lapis),
        'S' => Some(k.v_string),
        'U' => Some(k.v_leather),
        'Z' => Some(k.v_sugar),
        'C' => Some(k.v_glass),
        'W' => Some(k.v_red_wool),
        'Q' => Some(k.v_blue_wool),
        'Y' => Some(k.v_white_wool),
        'V' => Some(k.v_cobblestone),
        'X' => Some(k.v_coal),
        'T' => Some(k.v_stick),
        'H' => Some(k.v_wheat),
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
        let r = [l.px + 10.0, by + 2.0 + (i as f32) * (row_h + 1.0), left_w, row_h];
        let sel = idx == cs.recipe_idx;
        draw_round_btn(batch, r, "", COL_ORANGE, sel || in_rect(mouse, r), true);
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

    let py = by + bh - 17.5;
    let p1 = [l.px + 10.0, py, (left_w - 4.0) * 0.5, 16.0];
    let p2 = [l.px + 14.0 + (left_w - 4.0) * 0.5, py, (left_w - 4.0) * 0.5, 16.0];
    draw_round_btn(batch, p1, "1/2 Objetos", COL_ORANGE, page == 0 || in_rect(mouse, p1), true);
    draw_round_btn(batch, p2, "2/2 Ropa/Arm.", COL_GOLD, page == 1 || in_rect(mouse, p2), true);

    let rx = l.px + left_w + 18.0;
    let rw = l.pw - left_w - 28.0;
    draw_round_box(batch, [rx, by + 2.0, rw, bh - 4.0], 8.0, COL_SURFACE, Some(COL_ORANGE));

    let rec = &RECIPES[cs.recipe_idx.min(RECIPES.len() - 1)];
    batch.text(rec.title, [rx + 10.0, by + 10.0], COL_GOLD, true);
    batch.text(&format!("MESA DE CRAFTEO 3×3 (x{})", rec.count), [rx + 10.0, by + 22.0], COL_CYAN, false);

    let grid_sz = (bh * 0.46).clamp(76.0, 96.0);
    let gx = rx + 12.0;
    let gy = by + 35.0;
    if !batch.sprite("poke_beasts:gui/craft_grid", [0.0, 0.0, 96.0, 96.0], [gx, gy, grid_sz, grid_sz], None) {
        draw_round_box(batch, [gx, gy, grid_sz, grid_sz], 7.0, 0xEE10_1624, Some(COL_GOLD));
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

    let ax = gx + grid_sz + 9.0;
    let ay = gy + grid_sz * 0.5 - 4.0;
    batch.text("➜", [ax, ay], COL_GOLD, true);

    let out_sz = 38.0;
    let ox = ax + 16.0;
    let oy = gy + (grid_sz - out_sz) * 0.5;
    draw_round_card(batch, [ox, oy, out_sz, out_sz], true, false, COL_GOLD);
    if let Some(k) = keys
        && let Some(ok) = item_for_code(k, rec.result_code)
    {
        let _ = batch.item(ok, [ox + 7.0, oy + 7.0], 24.0);
    }
    if rec.count > 1 {
        batch.text(&format!("x{}", rec.count), [ox + out_sz - 14.0, oy + out_sz - 10.0], COL_GOLD, true);
    }

    let ty = gy + grid_sz + 8.0;
    batch.text("Materiales:", [rx + 10.0, ty], COL_ORANGE, true);
    batch.text(rec.ingredients, [rx + 10.0, ty + 11.0], COL_TEXT, false);
    batch.text(rec.desc1, [rx + 10.0, ty + 24.0], COL_EMERALD, true);
    batch.text(rec.desc2, [rx + 10.0, ty + 35.0], COL_MUTED, false);
}

fn render_tab_guide(batch: &mut dyn DrawContext, l: &Layout, by: f32, bh: f32) {
    let cw = (l.pw - 32.0) / 3.0;
    let ch = bh - 6.0;
    let step_y = ((ch - 26.0) / 9.5).clamp(13.0, 18.0);
    let cols = [
        (
            "CONTROLES Y MONTURAS",
            COL_CYAN,
            &[
                "[R] Menú PokeBeasts",
                "[G] Sacar / Guardar bestia",
                "[V] Atacar al objetivo",
                "[H] Rueda Rápida (4 Hab. + Órdenes)",
                "[M] Montar / Bajar",
                "[X] Cambio rápido Tag-Swap",
                "Volar/Nadar: WASD + mira",
                "arriba/abajo · [ESP] subir!",
                "[CTRL] Turbo · [SHIFT] bajar",
            ][..],
        ),
        (
            "CAPTURA, JEFES Y NOCHE",
            COL_EMERALD,
            &[
                "Debilita con Látigo (1 HP)",
                "Esfera: solo Adoquín+Hierro!",
                ">6 capturados → Caja PC auto",
                "CURACIÓN ÚNICA: Máquina de",
                "Curación (equipo 1-6, no PC)",
                "Jefes Alfa (aura morada): x1.5",
                "Radar arriba-der = Raros",
                "Noche: cinemática en grupo;",
                "sin bestia → espada o puños!",
            ][..],
        ),
        (
            "82 ESPECIES Y EQUIPO",
            COL_GOLD,
            &[
                "20 criaturas 3D mejoradas:",
                "Jirafa, León, Tigre, Oso,",
                "Tiburón, Orca, Gorila, Rino,",
                "Fénix, Zorro Ártico, Dragón...",
                "Sonidos únicos en cada uno!",
                "Efectividad: x1.5 / x0.75",
                "Ropa Entrenador: ¡solo Lana!",
                "Set Campeón Alfa: Hierro+Oro",
                "Ver RECETAS para craftearlos",
            ][..],
        ),
    ];

    for (i, (title, ac, lines)) in cols.iter().enumerate() {
        let rx = l.px + 10.0 + (i as f32) * (cw + 6.0);
        draw_round_box(batch, [rx, by + 3.0, cw, ch], 8.0, COL_SURFACE, Some(*ac));
        batch.text(title, [rx + 8.0, by + 10.0], *ac, true);
        for (li, line) in lines.iter().enumerate() {
            batch.text(line, [rx + 8.0, by + 24.0 + (li as f32) * step_y], COL_TEXT, false);
        }
    }
}

// === Dedicated Rounded PokéCenter Healing Machine 3D Screen ===
fn render_heal_machine_screen(
    batch: &mut dyn DrawContext,
    sw: f32,
    sh: f32,
    mouse: [f32; 2],
    cs: &ClientStateRender,
) {
    batch.fill_gradient([0.0, 0.0, sw, sh], 0xC403_0812, 0xDC07_1222);
    let pw = (sw - 24.0).clamp(364.0, 448.0);
    let ph = (sh - 20.0).clamp(200.0, 254.0);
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
    if !batch.sprite("poke_beasts:gui/heal_bg", [0.0, 0.0, 256.0, 144.0], [px, py, pw, ph], None) {
        draw_round_box(batch, [px, py, pw, ph], 10.0, COL_SURFACE, Some(accent));
    }

    batch.text("✚  MÁQUINA DE CURACIÓN POKÉCENTER", [px + 14.0, py + 9.0], COL_EMERALD, true);
    batch.text("Solo equipo principal (1-6) · Caja PC no incluida", [px + 14.0, py + 20.0], COL_MUTED, false);

    let close_r = [px + pw - 26.0, py + 7.0, 18.0, 17.0];
    draw_round_btn(batch, close_r, "×", COL_CRIMSON, in_rect(mouse, close_r), true);

    let cw = (pw - 40.0) / 3.0;
    let ch = ((ph - 78.0) / 2.0).floor().max(56.0);
    for slot in 0..MAX_PARTY {
        let col = (slot % 3) as f32;
        let row = (slot / 3) as f32;
        let r = [px + 12.0 + col * (cw + 8.0), py + 34.0 + row * (ch + 6.0), cw, ch];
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
            draw_round_card(batch, r, healing || cs.heal_progress >= 100, false, pod_col);
            let sp_sc = find_species(&b.kind).map_or(17.0, |s| s.gui_scale) * (ch / 128.0);
            let _ = batch.entity(
                &make_gui_entity(&b.kind, &b.variant),
                GuiEntityView::new(
                    [r[0] + 4.0, r[1] + 4.0, r[0] + 40.0, r[1] + ch - 13.0],
                    sp_sc,
                    0.08,
                    GuiEntityLook::Turned {
                        yaw: ((cs.tick as f32) * if healing { 6.0 } else { 1.3 }) % 360.0,
                        pitch: 6.0,
                    },
                ),
            );
            batch.text(trunc(&b.name, 9), [r[0] + 42.0, r[1] + 7.0], COL_TEXT, true);
            batch.text(&format!("Nv.{} · {:.0}/{:.0}", b.level, b.hp, b.max_hp), [r[0] + 42.0, r[1] + 18.0], COL_CYAN, false);

            let base_r = (b.hp / b.max_hp.max(1.0)).clamp(0.0, 1.0);
            let prog = f32::from(cs.heal_progress) / 100.0;
            let shown_r = base_r + (1.0 - base_r) * prog;
            draw_round_bar(batch, [r[0] + 7.0, r[1] + ch - 11.0, r[2] - 14.0, 6.0], shown_r, COL_EMERALD);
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
            draw_round_card(batch, r, false, false, 0x442D_4066);
            let etw = batch.text_width("Cápsula vacía");
            batch.text("Cápsula vacía", [r[0] + (cw - etw) * 0.5, r[1] + ch * 0.42], 0xFF3A_4B64, false);
        }
    }

    let by = py + ph - 30.0;
    if healing {
        draw_round_bar(batch, [px + 14.0, by, pw - 28.0, 20.0], f32::from(cs.heal_progress) / 100.0, COL_EMERALD);
        let msg = format!("✚ CURANDO EQUIPO PRINCIPAL... {}%", cs.heal_progress);
        let tw = batch.text_width(&msg);
        batch.text(&msg, [px + (pw - tw) * 0.5, by + 6.0], 0xFFFF_FFFF, true);
    } else {
        let start_r = [px + 60.0, by, pw - 120.0, 21.0];
        let lbl = if cs.heal_progress >= 100 {
            "✓ ¡EQUIPO CURADO AL 100%!"
        } else {
            "▶ INICIAR CURACIÓN DEL EQUIPO"
        };
        draw_round_btn(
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
        let pw = (sw - 24.0).clamp(364.0, 448.0);
        let ph = (sh - 20.0).clamp(200.0, 254.0);
        let px = (sw - pw) * 0.5;
        let py = (sh - ph) * 0.5;
        if in_rect(mouse, [px + pw - 26.0, py + 7.0, 18.0, 17.0]) {
            return 900;
        }
        if in_rect(mouse, [px + 60.0, py + ph - 30.0, pw - 120.0, 21.0]) {
            return 901;
        }
        return 0;
    }
    let l = main_layout(sw, sh);
    if in_rect(mouse, [l.px + l.pw - 26.0, l.py + 6.0, 18.0, 18.0]) {
        return 1;
    }
    let by = l.py + 30.0;
    let bh = l.ph - 36.0;
    if mode == ScreenMode::SettingsMenu {
        return 0;
    }
    if mode == ScreenMode::CompendiumMenu {
        for (i, (_, r)) in compendium_tab_rects(&l).iter().enumerate() {
            if in_rect(mouse, *r) {
                return 20 + i as u32;
            }
        }
        if cs.compendium_tab == CompendiumTab::Recipes {
            let left_w = (l.pw * 0.44).clamp(162.0, 212.0);
            let row_h = ((bh - 24.0) / 10.0).floor().clamp(15.0, 23.0);
            for i in 0..10 {
                let r = [l.px + 10.0, by + 2.0 + (i as f32) * (row_h + 1.0), left_w, row_h];
                if in_rect(mouse, r) {
                    return 400 + i as u32;
                }
            }
        }
        return 0;
    }
    for (i, (_, r)) in tab_rects(&l).iter().enumerate() {
        if in_rect(mouse, *r) {
            return 10 + i as u32;
        }
    }
    if cs.tab == MainTab::Team {
        let left_w = (l.pw * 0.43).clamp(164.0, 214.0);
        let card_w = (left_w - 6.0) * 0.5;
        let card_h = ((bh - 10.0) / 3.0).floor().max(54.0);
        for slot in 0..MAX_PARTY {
            let r = [l.px + 10.0 + ((slot % 2) as f32) * (card_w + 6.0), by + 2.0 + ((slot / 2) as f32) * (card_h + 4.0), card_w, card_h];
            if in_rect(mouse, r) && slot < cs.party.len() {
                return 100 + slot as u32;
            }
        }
    }
    0
}

// === Mouse & Keyboard Input on Custom Screens ===
pub fn on_screen_mouse_pressed(mouse: [f32; 2], button: i32) -> bool {
    if button != 0 && button != 1 {
        return false;
    }
    let mut cs = state().lock().unwrap();
    let [sw, sh] = cs.last_screen_size;

    if cs.screen_mode == ScreenMode::WorldMap {
        return handle_world_map_click(&mut cs, sw, sh, mouse, button);
    }
    if button != 0 {
        return false;
    }

    if cs.screen_mode == ScreenMode::HealingMachine {
        let pw = (sw - 24.0).clamp(364.0, 448.0);
        let ph = (sh - 20.0).clamp(200.0, 254.0);
        let px = (sw - pw) * 0.5;
        let py = (sh - ph) * 0.5;
        let close_r = [px + pw - 26.0, py + 7.0, 18.0, 17.0];
        let start_r = [px + 60.0, py + ph - 30.0, pw - 120.0, 21.0];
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

    if cs.screen_mode == ScreenMode::RadialWheel {
        let cx = sw * 0.5;
        let cy = sh * 0.5;
        let dx = mouse[0] - cx;
        let dy = mouse[1] - cy;
        let dist = (dx * dx + dy * dy).sqrt();
        if (34.0..=165.0).contains(&dist) {
            let slice = radial_slice_at(dx, dy);
            trigger_radial_slice(&mut cs, slice);
        } else {
            cs.queue_sound("poke_beasts:ui.close", 0.45, 1.0);
            cs.close_screen_queued = true;
        }
        return true;
    }

    if cs.screen_mode == ScreenMode::Shop {
        let pw = (sw - 24.0).clamp(380.0, 460.0);
        let ph = (sh - 20.0).clamp(210.0, 260.0);
        let px = (sw - pw) * 0.5;
        let py = (sh - ph) * 0.5;
        let close_r = [px + pw - 26.0, py + 7.0, 18.0, 17.0];
        if in_rect(mouse, close_r) {
            cs.queue_sound("poke_beasts:ui.close", 0.50, 1.0);
            cs.close_screen_queued = true;
            return true;
        }
        let col_w = (pw - 26.0) * 0.5;
        let row_h = 28.0;
        for idx in 0..SHOP_OFFERS.len() {
            let col = idx % 2;
            let row = idx / 2;
            let rx = px + 10.0 + (col as f32) * (col_w + 6.0);
            let ry = py + 34.0 + (row as f32) * (row_h + 4.0);
            if in_rect(mouse, [rx, ry, col_w, row_h]) {
                cs.queue_sound("poke_beasts:ui.click", 0.6, 1.1);
                cs.queued_c2s.push(vec![OP_SHOP_BUY, idx as u8]);
                return true;
            }
        }
        return true;
    }

    let l = main_layout(sw, sh);
    let close_r = [l.px + l.pw - 26.0, l.py + 6.0, 18.0, 18.0];
    if in_rect(mouse, close_r) {
        cs.editing_name = false;
        cs.queue_sound("poke_beasts:ui.close", 0.50, 1.0);
        cs.close_screen_queued = true;
        return true;
    }
    let by = l.py + 30.0;
    let bh = l.ph - 36.0;

    if cs.screen_mode == ScreenMode::SettingsMenu {
        handle_settings_click(&mut cs, &l, by, bh, mouse);
        return true;
    }

    if cs.screen_mode == ScreenMode::CompendiumMenu {
        for (t, tr) in compendium_tab_rects(&l) {
            if in_rect(mouse, tr) {
                if cs.compendium_tab != t {
                    cs.compendium_tab = t;
                    cs.queue_sound("poke_beasts:ui.tab", 0.55, 1.0);
                }
                return true;
            }
        }
        match cs.compendium_tab {
            CompendiumTab::Bestiary => {
                let total_pages = SPECIES.len().div_ceil(12);
                let py = by + bh - 18.0;
                let prev_r = [l.px + 12.0, py, 78.0, 16.5];
                let next_r = [l.px + l.pw - 90.0, py, 78.0, 16.5];
                if in_rect(mouse, prev_r) && cs.bestiary_page > 0 {
                    cs.bestiary_page -= 1;
                    cs.queue_sound("poke_beasts:ui.tab", 0.50, 0.95);
                } else if in_rect(mouse, next_r) && cs.bestiary_page + 1 < total_pages {
                    cs.bestiary_page += 1;
                    cs.queue_sound("poke_beasts:ui.tab", 0.50, 1.05);
                }
            }
            CompendiumTab::Recipes => {
                let left_w = (l.pw * 0.44).clamp(162.0, 212.0);
                let row_h = ((bh - 24.0) / 10.0).floor().clamp(15.0, 23.0);
                let start = cs.recipe_page.min(1) * 10;
                for i in 0..10 {
                    let r = [l.px + 10.0, by + 2.0 + (i as f32) * (row_h + 1.0), left_w, row_h];
                    if in_rect(mouse, r) && start + i < RECIPES.len() {
                        cs.recipe_idx = start + i;
                        cs.queue_sound("poke_beasts:ui.click", 0.50, 1.05);
                        return true;
                    }
                }
                let py = by + bh - 17.5;
                let p1 = [l.px + 10.0, py, (left_w - 4.0) * 0.5, 16.0];
                let p2 = [l.px + 14.0 + (left_w - 4.0) * 0.5, py, (left_w - 4.0) * 0.5, 16.0];
                if in_rect(mouse, p1) {
                    cs.recipe_page = 0;
                    cs.recipe_idx = 0;
                    cs.queue_sound("poke_beasts:ui.tab", 0.50, 0.95);
                } else if in_rect(mouse, p2) {
                    cs.recipe_page = 1;
                    cs.recipe_idx = 10;
                    cs.queue_sound("poke_beasts:ui.tab", 0.50, 1.05);
                }
            }
            CompendiumTab::Guide => {}
        }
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

    match cs.tab {
        MainTab::Team => {
            let left_w = (l.pw * 0.43).clamp(164.0, 214.0);
            let card_w = (left_w - 6.0) * 0.5;
            let card_h = ((bh - 10.0) / 3.0).floor().max(54.0);
            for slot in 0..MAX_PARTY {
                let col = (slot % 2) as f32;
                let row = (slot / 2) as f32;
                let r = [l.px + 10.0 + col * (card_w + 6.0), by + 2.0 + row * (card_h + 4.0), card_w, card_h];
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
            let rx = l.px + left_w + 18.0;
            let rw = l.pw - left_w - 28.0;
            let top_h = (bh * 0.44).clamp(78.0, 112.0);
            let nick_y = by + top_h + 7.0;
            let nick_r = [rx + 7.0, nick_y, rw - 60.0, 16.5];
            let up_r = [rx + rw - 49.0, nick_y, 20.0, 16.5];
            let dn_r = [rx + rw - 27.0, nick_y, 20.0, 16.5];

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

            let rem_h = (bh - (top_h + 30.0)).max(72.0);
            let rh = ((rem_h - 14.0) / 4.0).clamp(15.5, 21.0);
            let r1 = nick_y + 20.0;
            let r2 = r1 + rh + 3.5;
            let r3 = r2 + rh + 3.5;
            let r4 = r3 + rh + 3.5;
            let btn_w = (rw - 18.0) * 0.5;
            let ow = (rw - 22.0) / 3.0;

            let b_dep = [rx + 7.0, r1, btn_w, rh];
            let b_mnt = [rx + 11.0 + btn_w, r1, btn_w, rh];
            if in_rect(mouse, b_dep) {
                cs.queued_c2s.push(vec![OP_TOGGLE_DEPLOY, sel_u8]);
                cs.queue_sound("poke_beasts:ui.click", 0.60, 1.0);
                return true;
            }
            if in_rect(mouse, b_mnt) {
                cs.tab = MainTab::BeastInfo;
                cs.queue_sound("poke_beasts:ui.tab", 0.55, 1.08);
                return true;
            }
            let b_atk = [rx + 7.0, r2, ow, rh];
            let b_def = [rx + 11.0 + ow, r2, ow, rh];
            let b_sty = [rx + 15.0 + ow * 2.0, r2, ow, rh];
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
            let b_pc = [rx + 7.0, r3, btn_w, rh];
            let b_rel = [rx + 11.0 + btn_w, r3, btn_w, rh];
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
            let b_l = [rx + 7.0, r4, btn_w, rh];
            let b_r = [rx + 11.0 + btn_w, r4, btn_w, rh];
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
            } else {
                let b_sheet = [rx + 7.0, r4, rw - 14.0, rh];
                if in_rect(mouse, b_sheet) {
                    cs.tab = MainTab::BeastInfo;
                    cs.queue_sound("poke_beasts:ui.tab", 0.55, 1.08);
                    return true;
                }
            }
        }
        MainTab::PcBox => {
            let cw = (l.pw - 36.0) / 4.0;
            let ch = ((bh - 40.0) / 3.0).floor().max(48.0);
            let start = cs.pc_page * 12;
            for i in 0..12 {
                let col = (i % 4) as f32;
                let row = (i / 4) as f32;
                let r = [l.px + 12.0 + col * (cw + 4.0), by + 16.0 + row * (ch + 4.0), cw, ch];
                if in_rect(mouse, r) && start + i < cs.pc.len() {
                    cs.queued_c2s.push(vec![OP_MOVE_FROM_PC, (start + i) as u8]);
                    cs.queue_sound("poke_beasts:ui.click", 0.60, 1.12);
                    return true;
                }
            }
            let py = by + bh - 18.0;
            let prev_r = [l.px + 12.0, py, 78.0, 16.5];
            let next_r = [l.px + l.pw - 90.0, py, 78.0, 16.5];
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
        MainTab::BeastInfo => {
            handle_beast_info_click(&mut cs, &l, by, bh, mouse);
        }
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
    if cs.screen_mode == ScreenMode::RadialWheel {
        if key == "key.keyboard.h" {
            cs.queue_sound("poke_beasts:ui.close", 0.45, 1.0);
            cs.close_screen_queued = true;
            return true;
        }
        let ab_idx = match key {
            "key.keyboard.1" => Some(0),
            "key.keyboard.2" => Some(1),
            "key.keyboard.3" => Some(2),
            "key.keyboard.4" => Some(3),
            _ => None,
        };
        if let Some(idx) = ab_idx {
            trigger_radial_slice(&mut cs, idx);
            return true;
        }
        return true;
    }
    if cs.screen_mode == ScreenMode::WorldMap && key == "key.keyboard.n" {
        cs.queue_sound("poke_beasts:ui.close", 0.45, 1.0);
        cs.close_screen_queued = true;
        return true;
    }
    if cs.screen_mode == ScreenMode::SettingsMenu && key == "key.keyboard.o" {
        cs.queue_sound("poke_beasts:ui.close", 0.45, 1.0);
        cs.close_screen_queued = true;
        return true;
    }
    if cs.screen_mode == ScreenMode::CompendiumMenu && key == "key.keyboard.j" {
        cs.queue_sound("poke_beasts:ui.close", 0.45, 1.0);
        cs.close_screen_queued = true;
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
    compendium_tab: CompendiumTab,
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
    ui_skin: u8,
    ui_scale_pct: u8,
    world_map: Option<WorldMapPacket>,
    map_zoom: u8,
    map_filter_mask: u8,
    marker_kind_sel: u8,
    markers: Vec<MapMarker>,
    beast_sheet_slot: usize,
    dungeons_cam: bool,
    dungeons_rotate: bool,
    dungeons_cutaway: bool,
    dungeons_zoom: u8,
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
            compendium_tab: self.compendium_tab,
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
            ui_skin: self.ui_skin,
            ui_scale_pct: self.ui_scale_pct,
            world_map: self.world_map.clone(),
            map_zoom: self.map_zoom,
            map_filter_mask: self.map_filter_mask,
            marker_kind_sel: self.marker_kind_sel,
            markers: self.markers.clone(),
            beast_sheet_slot: self.beast_sheet_slot,
            dungeons_cam: self.dungeons_cam,
            dungeons_rotate: self.dungeons_rotate,
            dungeons_cutaway: self.dungeons_cutaway,
            dungeons_zoom: self.dungeons_zoom,
        }
    }
}

// === v3.3.0: Quick Order Radial Wheel ([B]) & Camp Merchant Shop ===

fn radial_slice_at(dx: f32, dy: f32) -> usize {
    // 8 slices starting from top (-PI/2), clockwise:
    // 0..3 = Abilities 1..4 (top-right hemisphere), 4..7 = Orders (Atacar, Defender, Quieto, Sacar/Montar)
    let mut ang = dy.atan2(dx) + std::f32::consts::FRAC_PI_2;
    if ang < 0.0 {
        ang += std::f32::consts::TAU;
    }
    let slice = ((ang / std::f32::consts::TAU) * 8.0 + 0.5).floor() as usize;
    slice % 8
}

fn trigger_radial_slice(cs: &mut ClientState, slice: usize) {
    let sel = cs.selected_slot as u8;
    match slice {
        0..=3 => {
            cs.queued_c2s.push(vec![OP_USE_SPECIAL, sel, slice as u8]);
            cs.queue_sound("poke_beasts:ui.click", 0.65, 1.15);
        }
        4 => {
            cs.queued_c2s.push(vec![OP_SET_ORDER, sel, BeastOrder::Attack as u8]);
            cs.queue_sound("poke_beasts:ui.click", 0.6, 1.05);
        }
        5 => {
            cs.queued_c2s.push(vec![OP_SET_ORDER, sel, BeastOrder::Defend as u8]);
            cs.queue_sound("poke_beasts:ui.click", 0.6, 1.05);
        }
        6 => {
            cs.queued_c2s.push(vec![OP_SET_ORDER, sel, BeastOrder::Stay as u8]);
            cs.queue_sound("poke_beasts:ui.click", 0.6, 1.05);
        }
        _ => {
            let active = cs.party.get(cs.selected_slot).is_some_and(|b| b.active);
            if active {
                cs.queued_c2s.push(vec![OP_TOGGLE_MOUNT, sel]);
            } else {
                cs.queued_c2s.push(vec![OP_TOGGLE_DEPLOY, sel]);
            }
            cs.queue_sound("poke_beasts:ui.click", 0.6, 1.12);
        }
    }
    cs.close_screen_queued = true;
}

fn render_radial_wheel_screen(
    batch: &mut dyn DrawContext,
    sw: f32,
    sh: f32,
    mouse: [f32; 2],
    cs: &ClientStateRender,
) {
    batch.fill_gradient([0.0, 0.0, sw, sh], 0x8C04_0814, 0xA809_1022);
    let cx = sw * 0.5;
    let cy = sh * 0.5;

    let dx = mouse[0] - cx;
    let dy = mouse[1] - cy;
    let dist = (dx * dx + dy * dy).sqrt();
    let hov_slice = if (34.0..=165.0).contains(&dist) {
        Some(radial_slice_at(dx, dy))
    } else {
        None
    };

    let beast_opt = cs.party.get(cs.selected_slot);
    let moves = beast_opt
        .and_then(|b| find_species(&b.kind))
        .map(|sp| sp.moveset());

    // Subtle concentric guide dots around the command wheel
    let ring_r = 96.0f32;
    for d in 0..32 {
        let a = (d as f32) * (std::f32::consts::TAU / 32.0);
        draw_capsule_shape(
            batch,
            [cx + a.cos() * ring_r - 1.5, cy + a.sin() * ring_r - 1.5, 3.0, 3.0],
            0x4438_BDF8,
        );
    }

    // 8 radial cards arranged cleanly on a wider wheel (radius 96px) with spoke connectors!
    let card_w = 104.0f32;
    let card_h = 28.0f32;

    for i in 0..8usize {
        let ang = (i as f32) * (std::f32::consts::TAU / 8.0) - std::f32::consts::FRAC_PI_2;
        let hovered = hov_slice == Some(i);
        let r_eff = ring_r + if hovered { 5.0 } else { 0.0 };
        let px_c = cx + ang.cos() * r_eff;
        let py_c = cy + ang.sin() * r_eff;
        let sx = px_c - card_w * 0.5;
        let sy = py_c - card_h * 0.5;

        let (title, sub, accent, active_badge, cd_ratio) = match i {
            0..=3 => {
                if let Some(ms) = moves {
                    let ab = ms[i];
                    let cd_r = 1.0 - f32::from(cs.special_cd_pct) / 100.0;
                    let cd = if cs.special_cd_pct > 0 {
                        format!("Recargando {}%", 100 - cs.special_cd_pct)
                    } else {
                        "✓ Listo para lanzar".to_owned()
                    };
                    (format!("[{}] {}", i + 1, ab.name()), cd, ab.color(), false, Some(cd_r))
                } else {
                    (format!("[{}] Habilidad {}", i + 1, i + 1), "Sin compañero".to_owned(), COL_MUTED, false, None)
                }
            }
            4 => (
                "⚔ Atacar".to_owned(),
                "Modo agresivo".to_owned(),
                COL_CRIMSON,
                beast_opt.is_some_and(|b| b.order == BeastOrder::Attack),
                None,
            ),
            5 => (
                "🛡 Defender".to_owned(),
                "Proteger al dueño".to_owned(),
                COL_CYAN,
                beast_opt.is_some_and(|b| b.order == BeastOrder::Defend),
                None,
            ),
            6 => (
                "✋ Quieto".to_owned(),
                "Mantener posición".to_owned(),
                COL_GOLD,
                beast_opt.is_some_and(|b| b.order == BeastOrder::Stay),
                None,
            ),
            _ => {
                let is_out = beast_opt.is_some_and(|b| b.active);
                if is_out {
                    ("🐎 Montar [M]".to_owned(), "Subir a tu bestia".to_owned(), COL_EMERALD, false, None)
                } else {
                    ("✦ Sacar [G]".to_owned(), "Desplegar bestia".to_owned(), COL_EMERALD, false, None)
                }
            }
        };

        // Glowing radial spoke connecting hub to card
        let spoke_col = if hovered || active_badge {
            (accent & 0x00FF_FFFF) | 0xBB00_0000
        } else {
            0x3364_748B
        };
        for step in [0.46_f32, 0.56, 0.66, 0.76] {
            let dot = if hovered { 3.5 } else { 2.2 };
            draw_capsule_shape(
                batch,
                [cx + ang.cos() * (r_eff * step) - dot * 0.5, cy + ang.sin() * (r_eff * step) - dot * 0.5, dot, dot],
                spoke_col,
            );
        }

        if hovered {
            let glow = [sx - 1.5, sy - 1.5, card_w + 3.0, card_h + 3.0];
            let _ = draw_nine_slice_48(batch, "poke_beasts:gui/rbox_ring", glow, 8.0, (accent & 0x00FF_FFFF) | 0x6600_0000);
        }

        let bg = if hovered {
            COL_CARD_SEL
        } else if active_badge {
            COL_CARD_HOV
        } else {
            COL_SURFACE
        };
        let border = if hovered || active_badge { accent } else { COL_BORDER };
        draw_round_box(batch, [sx, sy, card_w, card_h], 7.0, bg, Some(border));
        draw_capsule_shape(batch, [sx + 4.0, sy + 5.0, 3.0, card_h - 10.0], accent);

        let t_fit = fit_text(batch, &title, card_w - 15.0);
        let s_fit = fit_text(batch, &sub, card_w - 15.0);
        batch.text(&t_fit, [sx + 10.0, sy + 3.5], if hovered || active_badge { COL_TEXT } else { accent }, true);
        batch.text(&s_fit, [sx + 10.0, sy + 13.5], COL_MUTED, false);

        if let Some(ratio) = cd_ratio {
            draw_round_bar(batch, [sx + 10.0, sy + card_h - 5.5, card_w - 16.0, 3.2], ratio, accent);
        }
    }

    // Center Hub with 3D PokeBeast Portrait, Name, HP bar & Shortcut Hint!
    let hub_w = 96.0f32;
    let hub_h = 66.0f32;
    let hx = cx - hub_w * 0.5;
    let hy = cy - hub_h * 0.5;
    let hub_ac = beast_opt.map_or(COL_CYAN, |b| if b.shiny { COL_GOLD } else { b.element().color() });
    draw_round_box(batch, [hx, hy, hub_w, hub_h], 14.0, COL_SURFACE_HI, Some(hub_ac));

    if let Some(b) = beast_opt {
        let sp_sc = find_species(&b.kind).map_or(18.0, |s| s.gui_scale) * 0.48;
        let yaw = ((cs.tick as f32) * 1.6) % 360.0;
        let _ = batch.entity(
            &make_gui_entity(&b.kind, &b.variant),
            GuiEntityView::new(
                [cx - 18.0, hy + 2.0, cx + 18.0, hy + 34.0],
                sp_sc,
                0.08,
                GuiEntityLook::Turned { yaw, pitch: 8.0 },
            ),
        );
        let h_name = fit_text(batch, &b.name, hub_w - 12.0);
        let tw = batch.text_width(&h_name);
        batch.text(&h_name, [cx - tw * 0.5, hy + 34.0], COL_GOLD, true);

        let hp_ratio = (b.hp / b.max_hp.max(1.0)).clamp(0.0, 1.0);
        draw_round_bar(batch, [hx + 10.0, hy + 45.0, hub_w - 20.0, 4.5], hp_ratio, if b.is_fainted() { COL_CRIMSON } else { COL_EMERALD });
    } else {
        let h_name = "Sin equipo";
        let tw = batch.text_width(h_name);
        batch.text(h_name, [cx - tw * 0.5, cy - 10.0], COL_MUTED, true);
    }
    let tip = "[1-4] · [H] Cerrar";
    let tip_w = batch.text_width(tip);
    batch.text(tip, [cx - tip_w * 0.5, hy + hub_h - 13.0], COL_MUTED, false);
}

fn render_shop_screen(
    batch: &mut dyn DrawContext,
    sw: f32,
    sh: f32,
    mouse: [f32; 2],
    _cs: &ClientStateRender,
) {
    batch.fill_gradient([0.0, 0.0, sw, sh], 0xC004_0710, 0xD60A_0F20);
    let pw = (sw - 24.0).clamp(380.0, 460.0);
    let ph = (sh - 20.0).clamp(210.0, 260.0);
    let px = (sw - pw) * 0.5;
    let py = (sh - ph) * 0.5;

    draw_round_box(batch, [px, py, pw, ph], 10.0, COL_SURFACE, Some(COL_GOLD));
    batch.text("✦ VENDEDOR POKEBEASTS — TIENDA DE CAMPAMENTO", [px + 12.0, py + 10.0], COL_GOLD, true);
    batch.text("Haz clic en un objeto para comprar o vender al instante", [px + 12.0, py + 21.0], COL_MUTED, false);

    let close_r = [px + pw - 26.0, py + 7.0, 18.0, 17.0];
    let close_hov = in_rect(mouse, close_r);
    draw_round_box(batch, close_r, 5.0, if close_hov { COL_CRIMSON } else { COL_CARD }, Some(COL_BORDER));
    batch.text("X", [close_r[0] + 6.0, close_r[1] + 4.5], COL_TEXT, true);

    let col_w = (pw - 26.0) * 0.5;
    let row_h = 28.0;
    for (idx, offer) in SHOP_OFFERS.iter().enumerate() {
        let col = idx % 2;
        let row = idx / 2;
        let rx = px + 10.0 + (col as f32) * (col_w + 6.0);
        let ry = py + 34.0 + (row as f32) * (row_h + 4.0);
        let rect = [rx, ry, col_w, row_h];
        let hov = in_rect(mouse, rect);
        let accent = if offer.is_sell { COL_CYAN } else { COL_EMERALD };
        draw_round_box(
            batch,
            rect,
            6.0,
            if hov { COL_CARD_HOV } else { COL_CARD },
            Some(if hov { accent } else { COL_BORDER }),
        );
        batch.text(offer.name, [rx + 8.0, ry + 5.0], COL_TEXT, true);
        batch.text(offer.cost_label, [rx + 8.0, ry + 16.0], accent, false);
        let btn_lbl = if offer.is_sell { "VENDER" } else { "COMPRAR" };
        let bw = batch.text_width(btn_lbl) + 10.0;
        draw_round_box(
            batch,
            [rx + col_w - bw - 6.0, ry + 6.0, bw, 16.0],
            4.5,
            if hov { accent } else { 0xCC1E_293B },
            Some(accent),
        );
        batch.text(
            btn_lbl,
            [rx + col_w - bw - 1.0, ry + 10.0],
            if hov { 0xFF0A_101F } else { COL_TEXT },
            true,
        );
    }
}

// =========================================================================
// v3.4.0: Client Prefs Persistence (UI Skin, UI Scale & Map Markers)
// =========================================================================

fn load_client_prefs(host: &dyn ClientHost) {
    let mut skin = 0u8;
    let mut scale_pct = 100u8;
    let mut dungeons_cam = false;
    let mut dungeons_rotate = false;
    let mut dungeons_cutaway = true;
    let mut dungeons_zoom = 1u8;
    let mut markers = Vec::new();
    if let Ok(p) = ConfigPath::new("poke_beasts_ui_prefs.txt")
        && let Ok(bytes) = host.data_files().read(&p)
    {
        for line in String::from_utf8_lossy(&bytes).lines() {
            if let Some(v) = line.strip_prefix("skin=") {
                skin = v.trim().parse::<u8>().unwrap_or(0).min(3);
            } else if let Some(v) = line.strip_prefix("scale=") {
                scale_pct = v.trim().parse::<u8>().unwrap_or(100).clamp(75, 130);
            } else if let Some(v) = line.strip_prefix("dungeons_cam=") {
                dungeons_cam = v.trim() == "1";
            } else if let Some(v) = line.strip_prefix("dungeons_rotate=") {
                dungeons_rotate = v.trim() == "1";
            } else if let Some(v) = line.strip_prefix("dungeons_cutaway=") {
                dungeons_cutaway = v.trim() != "0";
            } else if let Some(v) = line.strip_prefix("dungeons_zoom=") {
                dungeons_zoom = v.trim().parse::<u8>().unwrap_or(1).min(2);
            } else if let Some(rest) = line.strip_prefix("marker=") {
                let parts: Vec<&str> = rest.split('|').collect();
                if parts.len() >= 5
                    && let (Ok(x), Ok(y), Ok(z), Ok(k)) = (
                        parts[0].parse::<i32>(),
                        parts[1].parse::<i16>(),
                        parts[2].parse::<i32>(),
                        parts[3].parse::<u8>(),
                    )
                {
                    markers.push(MapMarker {
                        x,
                        y,
                        z,
                        icon_kind: k.min(5),
                        label: parts[4].to_owned(),
                    });
                }
            }
        }
    }
    ACTIVE_SKIN.store(skin, Ordering::Relaxed);
    ACTIVE_SCALE_PCT.store(scale_pct, Ordering::Relaxed);
    DUNGEONS_CAM_ENABLED.store(dungeons_cam, Ordering::Relaxed);
    DUNGEONS_CAM_ROTATE.store(dungeons_rotate, Ordering::Relaxed);
    DUNGEONS_CUTAWAY_ENABLED.store(dungeons_cutaway, Ordering::Relaxed);
    DUNGEONS_CAM_ZOOM.store(dungeons_zoom, Ordering::Relaxed);
    let mut cs = state().lock().unwrap();
    cs.ui_skin = skin;
    cs.ui_scale_pct = scale_pct;
    cs.dungeons_cam = dungeons_cam;
    cs.dungeons_rotate = dungeons_rotate;
    cs.dungeons_cutaway = dungeons_cutaway;
    cs.dungeons_zoom = dungeons_zoom;
    cs.markers = markers;
}

fn save_client_prefs(
    host: &dyn ClientHost,
    skin: u8,
    scale_pct: u8,
    dungeons_cam: bool,
    dungeons_rotate: bool,
    dungeons_cutaway: bool,
    dungeons_zoom: u8,
    markers: &[MapMarker],
) {
    if let Ok(p) = ConfigPath::new("poke_beasts_ui_prefs.txt") {
        let mut out = format!(
            "skin={skin}\nscale={scale_pct}\ndungeons_cam={}\ndungeons_rotate={}\ndungeons_cutaway={}\ndungeons_zoom={dungeons_zoom}\n",
            u8::from(dungeons_cam),
            u8::from(dungeons_rotate),
            u8::from(dungeons_cutaway),
        );
        for m in markers.iter().take(32) {
            let clean = m.label.replace(['|', '\n', '\r'], " ");
            out.push_str(&format!("marker={}|{}|{}|{}|{clean}\n", m.x, m.y, m.z, m.icon_kind));
        }
        let _ = host.data_files().write(&p, out.as_bytes());
    }
}

// =========================================================================
// v3.4.0: Settings Tab (4 Distinct UI Skins, UI Scale & World Map Shortcut)
// =========================================================================

fn render_tab_settings(
    batch: &mut dyn DrawContext,
    l: &Layout,
    by: f32,
    bh: f32,
    mouse: [f32; 2],
    cs: &ClientStateRender,
) {
    let px = l.px + 10.0;
    let pw = l.pw - 20.0;

    // 1) Minecraft Dungeons Isometric Top-Down Camera & Zoom
    let cam_hdr = fit_text(
        batch,
        "✦ CÁMARA CENITAL DUNGEONS [K] · Techos/Pisos requieren shader PokeSky Lite",
        pw,
    );
    batch.text(&cam_hdr, [px, by + 2.0], COL_GOLD, true);

    let cw3 = (pw - 12.0) / 3.0;
    let r_cam = [px, by + 13.0, cw3, 19.0];
    let r_rot = [px + cw3 + 6.0, by + 13.0, cw3, 19.0];
    let r_cut = [px + (cw3 + 6.0) * 2.0, by + 13.0, cw3, 19.0];
    draw_round_btn(
        batch,
        r_cam,
        if cs.dungeons_cam { "Cenital: ON" } else { "Cenital: OFF" },
        if cs.dungeons_cam { COL_EMERALD } else { COL_CYAN },
        cs.dungeons_cam || in_rect(mouse, r_cam),
        true,
    );
    draw_round_btn(
        batch,
        r_rot,
        if cs.dungeons_rotate { "Rotación H: LIBRE" } else { "Rotación H: FIJA" },
        if cs.dungeons_rotate { COL_GOLD } else { COL_VIOLET },
        in_rect(mouse, r_rot),
        true,
    );
    draw_round_btn(
        batch,
        r_cut,
        if cs.dungeons_cutaway { "Corte Pisos: ON" } else { "Corte Pisos: OFF" },
        if cs.dungeons_cutaway { COL_EMERALD } else { COL_MUTED },
        cs.dungeons_cutaway || in_rect(mouse, r_cut),
        true,
    );

    // Zoom row for Top-Down Camera
    let zy = by + 37.0;
    batch.text("Zoom Cenital:", [px, zy + 4.5], COL_CYAN, true);
    let zx = px + 76.0;
    let zw = (pw - 76.0 - 12.0) / 3.0;
    for (zi, lbl) in ["Cerca (9.5m)", "Normal (13.5m)", "Lejos (18m)"].iter().enumerate() {
        let zr = [zx + (zi as f32) * (zw + 6.0), zy, zw, 18.0];
        let sel = cs.dungeons_zoom as usize == zi;
        draw_round_btn(batch, zr, lbl, if sel { COL_GOLD } else { COL_CYAN }, sel || in_rect(mouse, zr), true);
    }

    // 2) UI Skin Selector (4 Distinct Skins)
    let skin_y = zy + 24.0;
    batch.text("✦ ESTILO / SKIN DE INTERFAZ (4 diseños + packs HUD Vanilla)", [px, skin_y], COL_GOLD, true);
    let card_w = (pw - 18.0) * 0.25;
    let card_h = 50.0;
    for (idx, &(name, desc, pack, accent)) in UI_SKINS.iter().enumerate() {
        let r = [px + (idx as f32) * (card_w + 6.0), skin_y + 11.0, card_w, card_h];
        let sel = cs.ui_skin as usize == idx;
        let hov = in_rect(mouse, r);
        draw_round_card(batch, r, sel, hov, accent);
        draw_capsule_shape(batch, [r[0] + 6.0, r[1] + 5.0, card_w - 12.0, 4.0], accent);
        let n_fit = fit_text(batch, name, card_w - 12.0);
        let d_fit = fit_text(batch, desc, card_w - 12.0);
        let p_fit = fit_text(batch, pack, card_w - 12.0);
        batch.text(&n_fit, [r[0] + 6.0, r[1] + 12.0], if sel { COL_GOLD } else { COL_TEXT }, true);
        batch.text(&d_fit, [r[0] + 6.0, r[1] + 22.0], COL_MUTED, false);
        batch.text(&p_fit, [r[0] + 6.0, r[1] + 32.0], accent, false);
        if sel {
            batch.text("✓ ACTIVO", [r[0] + 6.0, r[1] + 40.5], COL_EMERALD, true);
        }
    }

    // 3) UI Size / Scale Selector
    let sy = skin_y + 66.0;
    batch.text(&format!("✦ TAMAÑO DE INTERFACES: {}%", cs.ui_scale_pct), [px, sy], COL_CYAN, true);
    let bw = (pw - 24.0) / 5.0;
    for (idx, &pct) in UI_SCALE_PRESETS.iter().enumerate() {
        let r = [px + (idx as f32) * (bw + 6.0), sy + 11.0, bw, 18.0];
        let sel = cs.ui_scale_pct == pct;
        let hov = in_rect(mouse, r);
        draw_round_btn(batch, r, &format!("{pct}%"), if sel { COL_GOLD } else { COL_CYAN }, sel || hov, true);
    }

    // 4) Global World Map Shortcut + Vanilla Resource Pack Info
    let my = sy + 34.0;
    let rem = (bh - (my - by) - 4.0).max(20.0);
    let map_btn = [px, my, pw * 0.48, rem.min(24.0)];
    draw_round_btn(batch, map_btn, "🗺 ABRIR MAPA GLOBAL [N]", COL_EMERALD, in_rect(mouse, map_btn), true);

    let info_r = [px + pw * 0.50, my, pw * 0.50, rem.min(24.0)];
    draw_round_box(batch, info_r, 6.0, COL_CARD, Some(COL_BORDER));
    let pack_name = UI_SKINS[usize::from(cs.ui_skin.min(3))].2;
    let info_txt = fit_text(batch, &format!("HUD Vanilla: {pack_name}"), info_r[2] - 12.0);
    batch.text(&info_txt, [info_r[0] + 6.0, info_r[1] + (info_r[3] - 8.0) * 0.5], COL_CYAN, true);
}

fn handle_settings_click(cs: &mut ClientState, l: &Layout, by: f32, bh: f32, mouse: [f32; 2]) {
    let px = l.px + 10.0;
    let pw = l.pw - 20.0;
    let cw3 = (pw - 12.0) / 3.0;
    let r_cam = [px, by + 13.0, cw3, 19.0];
    let r_rot = [px + cw3 + 6.0, by + 13.0, cw3, 19.0];
    let r_cut = [px + (cw3 + 6.0) * 2.0, by + 13.0, cw3, 19.0];
    if in_rect(mouse, r_cam) {
        cs.dungeons_cam = !cs.dungeons_cam;
        DUNGEONS_CAM_ENABLED.store(cs.dungeons_cam, Ordering::Relaxed);
        cs.prefs_dirty = true;
        cs.queue_sound("poke_beasts:ui.click", 0.65, if cs.dungeons_cam { 1.15 } else { 0.90 });
        return;
    }
    if in_rect(mouse, r_rot) {
        cs.dungeons_rotate = !cs.dungeons_rotate;
        DUNGEONS_CAM_ROTATE.store(cs.dungeons_rotate, Ordering::Relaxed);
        cs.prefs_dirty = true;
        cs.queue_sound("poke_beasts:ui.click", 0.60, 1.05);
        return;
    }
    if in_rect(mouse, r_cut) {
        cs.dungeons_cutaway = !cs.dungeons_cutaway;
        DUNGEONS_CUTAWAY_ENABLED.store(cs.dungeons_cutaway, Ordering::Relaxed);
        cs.prefs_dirty = true;
        cs.queue_sound("poke_beasts:ui.click", 0.60, 1.05);
        return;
    }

    let zy = by + 37.0;
    let zx = px + 76.0;
    let zw = (pw - 76.0 - 12.0) / 3.0;
    for zi in 0..3u8 {
        let zr = [zx + f32::from(zi) * (zw + 6.0), zy, zw, 18.0];
        if in_rect(mouse, zr) {
            cs.dungeons_zoom = zi;
            DUNGEONS_CAM_ZOOM.store(zi, Ordering::Relaxed);
            cs.prefs_dirty = true;
            cs.queue_sound("poke_beasts:ui.click", 0.60, 1.08);
            return;
        }
    }

    let skin_y = zy + 24.0;
    let card_w = (pw - 18.0) * 0.25;
    let card_h = 50.0;
    for idx in 0..UI_SKINS.len() {
        let r = [px + (idx as f32) * (card_w + 6.0), skin_y + 11.0, card_w, card_h];
        if in_rect(mouse, r) {
            cs.ui_skin = idx as u8;
            ACTIVE_SKIN.store(cs.ui_skin, Ordering::Relaxed);
            cs.prefs_dirty = true;
            cs.queue_sound("poke_beasts:ui.click", 0.65, 1.12);
            return;
        }
    }

    let sy = skin_y + 66.0;
    let bw = (pw - 24.0) / 5.0;
    for (idx, &pct) in UI_SCALE_PRESETS.iter().enumerate() {
        let r = [px + (idx as f32) * (bw + 6.0), sy + 11.0, bw, 18.0];
        if in_rect(mouse, r) {
            cs.ui_scale_pct = pct;
            ACTIVE_SCALE_PCT.store(pct, Ordering::Relaxed);
            cs.prefs_dirty = true;
            cs.queue_sound("poke_beasts:ui.click", 0.60, 1.05);
            return;
        }
    }

    let my = sy + 34.0;
    let rem = (bh - (my - by) - 4.0).max(20.0);
    let map_btn = [px, my, pw * 0.48, rem.min(24.0)];
    if in_rect(mouse, map_btn) {
        cs.open_map_queued = true;
        cs.queue_sound("poke_beasts:ui.open", 0.60, 1.05);
    }
}

// =========================================================================
// v3.4.0: Global World Map Screen (Animals, Monsters, Altitude Layers & Markers)
// =========================================================================

fn map_panel_rect(sw: f32, sh: f32) -> [f32; 4] {
    let sc = ui_scale();
    let pw = ((450.0 * sc).min(sw - 14.0)).clamp(350.0, sw - 14.0);
    let ph = ((254.0 * sc).min(sh - 14.0)).clamp(198.0, sh - 14.0);
    [(sw - pw) * 0.5, (sh - ph) * 0.5, pw, ph]
}

fn map_range_blocks(zoom: u8) -> f32 {
    match zoom {
        0 => 128.0,
        1 => 64.0,
        _ => 32.0,
    }
}

fn render_world_map_screen(
    batch: &mut dyn DrawContext,
    sw: f32,
    sh: f32,
    mouse: [f32; 2],
    cs: &ClientStateRender,
) {
    batch.fill_gradient([0.0, 0.0, sw, sh], 0xC004_0710, 0xD80A_1020);
    let p = map_panel_rect(sw, sh);
    draw_round_box(batch, p, 10.0, COL_SURFACE, Some(COL_EMERALD));

    let (px_w, py_w, pz_w, pyaw) = cs
        .world_map
        .as_ref()
        .map_or((0, 64, 0, 0.0), |m| (m.player_x, m.player_y, m.player_z, m.player_yaw));

    batch.text(
        &format!("🗺 MAPA GLOBAL  ·  Pos X:{px_w}  Capa Y:{py_w}  Z:{pz_w}"),
        [p[0] + 10.0, p[1] + 9.0],
        COL_GOLD,
        true,
    );
    let close_r = [p[0] + p[2] - 25.0, p[1] + 6.0, 18.0, 17.0];
    draw_round_btn(batch, close_r, "×", COL_CRIMSON, in_rect(mouse, close_r), true);

    // Left square radar canvas
    let map_sz = (p[3] - 36.0).min(p[2] * 0.56).max(140.0);
    let mr = [p[0] + 10.0, p[1] + 27.0, map_sz, map_sz];
    draw_round_box(batch, mr, 8.0, 0xEE06_0D18, Some(COL_CYAN));
    let mcx = mr[0] + mr[2] * 0.5;
    let mcy = mr[1] + mr[3] * 0.5;
    let half = mr[2] * 0.46;
    let range = map_range_blocks(cs.map_zoom);

    // Subtle radar crosshair & range ring lines
    batch.fill([mr[0] + 6.0, mcy, mr[2] - 12.0, 0.8], 0x3338_BDF8);
    batch.fill([mcx, mr[1] + 6.0, 0.8, mr[3] - 12.0], 0x3338_BDF8);
    batch.text("N", [mcx - 3.0, mr[1] + 3.0], COL_CYAN, true);
    batch.text("S", [mcx - 3.0, mr[1] + mr[3] - 11.0], COL_MUTED, true);
    batch.text("O", [mr[0] + 4.0, mcy - 4.0], COL_MUTED, true);
    batch.text("E", [mr[0] + mr[2] - 10.0, mcy - 4.0], COL_MUTED, true);

    let mut hovered_tip: Option<String> = None;

    // Draw live server blips (Animals, Monsters, Rare/Bosses, Camps, Own Beasts)
    if let Some(ref wm) = cs.world_map {
        for b in &wm.blips {
            let filter_bit = match b.kind {
                0 => 1u8 << 0,
                1 => 1u8 << 1,
                2 => 1u8 << 2,
                3 => 1u8 << 3,
                _ => 1u8 << 0,
            };
            if (cs.map_filter_mask & filter_bit) == 0 {
                continue;
            }
            let dx = (b.x - px_w) as f32;
            let dz = (b.z - pz_w) as f32;
            let sx = mcx + (dx / range) * half;
            let sy = mcy + (dz / range) * half;
            if sx < mr[0] + 4.0 || sx > mr[0] + mr[2] - 4.0 || sy < mr[1] + 4.0 || sy > mr[1] + mr[3] - 4.0 {
                continue;
            }
            let (col, sz) = match b.kind {
                0 => (COL_EMERALD, 3.5),
                1 => (COL_CRIMSON, 4.0),
                2 => (COL_VIOLET, 5.2),
                3 => (COL_CYAN, 5.8),
                _ => (COL_GOLD, 4.5),
            };
            draw_capsule_shape(batch, [sx - sz * 0.5, sy - sz * 0.5, sz, sz], col);

            let dy = b.y - py_w;
            if (mouse[0] - sx).abs() <= 5.5 && (mouse[1] - sy).abs() <= 5.5 {
                let dist = (dx * dx + dz * dz).sqrt().round() as i32;
                let dir_y = if dy > 3 { format!("▲+{dy}") } else if dy < -3 { format!("▼{dy}") } else { "●".to_owned() };
                hovered_tip = Some(format!("{} · Capa Y:{} ({}) · {}m", b.name, b.y, dir_y, dist));
            }
        }
    }

    // Draw saved Specialized Markers
    if (cs.map_filter_mask & (1 << 4)) != 0 {
        for m in &cs.markers {
            let dx = (m.x - px_w) as f32;
            let dz = (m.z - pz_w) as f32;
            let sx = (mcx + (dx / range) * half).clamp(mr[0] + 6.0, mr[0] + mr[2] - 6.0);
            let sy = (mcy + (dz / range) * half).clamp(mr[1] + 6.0, mr[1] + mr[3] - 6.0);
            let (ico, _, col) = MARKER_KINDS[usize::from(m.icon_kind.min(5))];
            draw_capsule_shape(batch, [sx - 3.5, sy - 3.5, 7.0, 7.0], col);
            batch.text(ico, [sx - 3.5, sy - 4.5], 0xFFFF_FFFF, true);
            if (mouse[0] - sx).abs() <= 6.5 && (mouse[1] - sy).abs() <= 6.5 {
                let dist = (dx * dx + dz * dz).sqrt().round() as i32;
                hovered_tip = Some(format!("{ico} {} · Capa Y:{} · {}m (X:{} Z:{})", m.label, m.y, dist, m.x, m.z));
            }
        }
    }

    // Player center arrow
    let rad_yaw = pyaw.to_radians();
    let fx = -rad_yaw.sin() * 6.0;
    let fz = rad_yaw.cos() * 6.0;
    draw_capsule_shape(batch, [mcx - 3.0, mcy - 3.0, 6.0, 6.0], 0xFFFF_FFFF);
    draw_capsule_shape(batch, [mcx + fx - 1.5, mcy + fz - 1.5, 3.0, 3.0], COL_GOLD);

    // Right sidebar: Zoom, Filters, Specialized Marker Creator & Marker List
    let rx = mr[0] + mr[2] + 8.0;
    let rw = p[0] + p[2] - rx - 10.0;
    let ry = mr[1];

    // Zoom buttons
    let zw = (rw - 8.0) / 3.0;
    for (zi, lbl) in ["1x 128m", "2x 64m", "3x 32m"].iter().enumerate() {
        let r = [rx + (zi as f32) * (zw + 4.0), ry, zw, 16.0];
        draw_round_btn(batch, r, lbl, COL_CYAN, cs.map_zoom as usize == zi || in_rect(mouse, r), true);
    }

    // Filter toggles (5 pills)
    let fy = ry + 20.0;
    let filters = [("Anim.", COL_EMERALD), ("Monst.", COL_CRIMSON), ("Raros", COL_VIOLET), ("Camp.", COL_CYAN), ("Marc.", COL_GOLD)];
    let fw = (rw - 12.0) / 5.0;
    for (fi, &(lbl, col)) in filters.iter().enumerate() {
        let r = [rx + (fi as f32) * (fw + 3.0), fy, fw, 15.0];
        let on = (cs.map_filter_mask & (1 << fi)) != 0;
        draw_round_btn(batch, r, lbl, col, on || in_rect(mouse, r), true);
    }

    // Specialized Marker Type Selector
    let my = fy + 21.0;
    batch.text("Marcador (Clic der. en mapa o botón):", [rx, my], COL_MUTED, false);
    let kw = (rw - 15.0) / 6.0;
    for (ki, &(ico, _, col)) in MARKER_KINDS.iter().enumerate() {
        let r = [rx + (ki as f32) * (kw + 3.0), my + 11.0, kw, 16.0];
        let sel = cs.marker_kind_sel as usize == ki;
        draw_round_btn(batch, r, ico, col, sel || in_rect(mouse, r), true);
    }

    let add_r = [rx, my + 31.0, rw, 18.0];
    let (_, kname, kcol) = MARKER_KINDS[usize::from(cs.marker_kind_sel.min(5))];
    draw_round_btn(batch, add_r, &format!("＋ Marcar aquí ({kname})"), kcol, in_rect(mouse, add_r), true);

    // Saved Markers list (click [×] to remove)
    let ly = my + 54.0;
    batch.text(&format!("Marcadores ({}):", cs.markers.len()), [rx, ly], COL_GOLD, true);
    let max_rows = (((mr[1] + mr[3]) - (ly + 12.0)) / 14.0).floor().max(1.0) as usize;
    for (mi, m) in cs.markers.iter().take(max_rows).enumerate() {
        let row_y = ly + 12.0 + (mi as f32) * 14.0;
        let (ico, _, col) = MARKER_KINDS[usize::from(m.icon_kind.min(5))];
        let del_r = [rx + rw - 14.0, row_y, 13.0, 12.0];
        batch.text(
            &format!("{ico} {} Y:{} ({},{})", trunc(&m.label, 8), m.y, m.x, m.z),
            [rx, row_y + 1.5],
            col,
            false,
        );
        draw_round_btn(batch, del_r, "×", COL_CRIMSON, in_rect(mouse, del_r), true);
    }

    // Hover Tooltip over map blip
    if let Some(tip) = hovered_tip {
        let tw = batch.text_width(&tip) + 12.0;
        let tx = (mouse[0] + 8.0).min(sw - tw - 6.0);
        let ty = (mouse[1] - 18.0).max(6.0);
        draw_round_box(batch, [tx, ty, tw, 15.0], 4.5, 0xF208_0E1C, Some(COL_GOLD));
        batch.text(&tip, [tx + 6.0, ty + 3.5], COL_TEXT, true);
    }
}

fn handle_world_map_click(cs: &mut ClientState, sw: f32, sh: f32, mouse: [f32; 2], button: i32) -> bool {
    let p = map_panel_rect(sw, sh);
    let close_r = [p[0] + p[2] - 25.0, p[1] + 6.0, 18.0, 17.0];
    if button == 0 && in_rect(mouse, close_r) {
        cs.queue_sound("poke_beasts:ui.close", 0.50, 1.0);
        cs.close_screen_queued = true;
        return true;
    }

    let map_sz = (p[3] - 36.0).min(p[2] * 0.56).max(140.0);
    let mr = [p[0] + 10.0, p[1] + 27.0, map_sz, map_sz];

    // Right-click anywhere inside the map drops a specialized marker at that exact world location!
    if button == 1 && in_rect(mouse, mr) {
        let (px_w, py_w, pz_w) = cs
            .world_map
            .as_ref()
            .map_or((0, 64, 0), |m| (m.player_x, m.player_y, m.player_z));
        let mcx = mr[0] + mr[2] * 0.5;
        let mcy = mr[1] + mr[3] * 0.5;
        let half = mr[2] * 0.46;
        let range = map_range_blocks(cs.map_zoom);
        let wx = px_w + (((mouse[0] - mcx) / half) * range).round() as i32;
        let wz = pz_w + (((mouse[1] - mcy) / half) * range).round() as i32;
        let (_, kname, _) = MARKER_KINDS[usize::from(cs.marker_kind_sel.min(5))];
        cs.markers.push(MapMarker {
            x: wx,
            y: py_w,
            z: wz,
            icon_kind: cs.marker_kind_sel.min(5),
            label: format!("{kname} #{}", cs.markers.len() + 1),
        });
        cs.prefs_dirty = true;
        cs.queue_sound("poke_beasts:ui.click", 0.65, 1.20);
        return true;
    }

    if button != 0 {
        return true;
    }

    let rx = mr[0] + mr[2] + 8.0;
    let rw = p[0] + p[2] - rx - 10.0;
    let ry = mr[1];
    let zw = (rw - 8.0) / 3.0;
    for zi in 0..3usize {
        if in_rect(mouse, [rx + (zi as f32) * (zw + 4.0), ry, zw, 16.0]) {
            cs.map_zoom = zi as u8;
            cs.queue_sound("poke_beasts:ui.tab", 0.5, 1.1);
            return true;
        }
    }

    let fy = ry + 20.0;
    let fw = (rw - 12.0) / 5.0;
    for fi in 0..5usize {
        if in_rect(mouse, [rx + (fi as f32) * (fw + 3.0), fy, fw, 15.0]) {
            cs.map_filter_mask ^= 1u8 << fi;
            cs.queue_sound("poke_beasts:ui.click", 0.5, 1.05);
            return true;
        }
    }

    let my = fy + 21.0;
    let kw = (rw - 15.0) / 6.0;
    for ki in 0..6usize {
        if in_rect(mouse, [rx + (ki as f32) * (kw + 3.0), my + 11.0, kw, 16.0]) {
            cs.marker_kind_sel = ki as u8;
            cs.queue_sound("poke_beasts:ui.click", 0.5, 1.12);
            return true;
        }
    }

    let add_r = [rx, my + 31.0, rw, 18.0];
    if in_rect(mouse, add_r) {
        let (px_w, py_w, pz_w) = cs
            .world_map
            .as_ref()
            .map_or((0, 64, 0), |m| (m.player_x, m.player_y, m.player_z));
        let (_, kname, _) = MARKER_KINDS[usize::from(cs.marker_kind_sel.min(5))];
        cs.markers.push(MapMarker {
            x: px_w,
            y: py_w,
            z: pz_w,
            icon_kind: cs.marker_kind_sel.min(5),
            label: format!("{kname} #{}", cs.markers.len() + 1),
        });
        cs.prefs_dirty = true;
        cs.queue_sound("poke_beasts:ui.click", 0.65, 1.2);
        return true;
    }

    let ly = my + 54.0;
    let max_rows = (((mr[1] + mr[3]) - (ly + 12.0)) / 14.0).floor().max(1.0) as usize;
    for mi in 0..cs.markers.len().min(max_rows) {
        let row_y = ly + 12.0 + (mi as f32) * 14.0;
        let del_r = [rx + rw - 14.0, row_y, 13.0, 12.0];
        if in_rect(mouse, del_r) {
            cs.markers.remove(mi);
            cs.prefs_dirty = true;
            cs.queue_sound("poke_beasts:ui.close", 0.5, 1.0);
            return true;
        }
    }
    true
}

// =========================================================================
// v3.6.0: PokeBeast Tab inside [R] (Saddle Slot + Overflow-Proof Info, NO Mount Button)
// =========================================================================

fn render_tab_beast_info(
    batch: &mut dyn DrawContext,
    l: &Layout,
    by: f32,
    bh: f32,
    mouse: [f32; 2],
    cs: &ClientStateRender,
) {
    let px = l.px + 10.0;
    let pw = l.pw - 20.0;

    if cs.party.is_empty() {
        draw_round_box(batch, [px, by + 4.0, pw, bh - 8.0], 8.0, COL_CARD, Some(COL_BORDER));
        batch.text("No tienes PokeBeasts en tu Equipo todavía.", [px + 14.0, by + 28.0], COL_GOLD, true);
        batch.text("Captura uno con una Esfera para ver sus características y ponerle Silla.", [px + 14.0, by + 44.0], COL_MUTED, false);
        return;
    }

    let slot = cs.selected_slot.min(cs.party.len() - 1);
    let b = &cs.party[slot];
    let el = b.element();
    let ac = if b.shiny || b.evolved { COL_GOLD } else { el.color() };

    // Compact party selector pills along the top of the tab (slots 1..=6)
    let pill_w = (pw - 20.0) / 6.0;
    for i in 0..MAX_PARTY {
        let pr = [px + (i as f32) * (pill_w + 4.0), by + 2.0, pill_w, 16.0];
        if let Some(pb) = cs.party.get(i) {
            let lbl = fit_text(batch, &format!("{}. {}", i + 1, pb.name), pill_w - 8.0);
            let sel = i == slot;
            draw_round_btn(batch, pr, &lbl, if sel { COL_GOLD } else { pb.element().color() }, sel || in_rect(mouse, pr), true);
        } else {
            draw_round_btn(batch, pr, &format!("{}. —", i + 1), COL_BORDER, false, false);
        }
    }

    let cy = by + 22.0;
    let ch = (bh - 26.0).max(120.0);

    // Left 3D Showcase + HP & XP bars
    let lw = (pw * 0.34).clamp(112.0, 148.0);
    let view_h = (ch - 34.0).max(74.0);
    let view_r = [px, cy, lw, view_h];
    draw_round_box(batch, view_r, 8.0, 0xEE06_0C18, Some(ac));
    let sp_sc = find_species(&b.kind).map_or(22.0, |s| s.gui_scale) * (view_h / 108.0);
    let _ = batch.entity(
        &make_gui_entity(&b.kind, &b.variant),
        GuiEntityView::new(
            [view_r[0], view_r[1], view_r[0] + view_r[2], view_r[1] + view_r[3]],
            sp_sc,
            0.08,
            GuiEntityLook::At(mouse),
        ),
    );
    let el_fit = fit_text(batch, el.label(), lw - 12.0);
    let mk_fit = fit_text(batch, b.mount_kind().label(), lw - 12.0);
    batch.text(&el_fit, [view_r[0] + 6.0, view_r[1] + 5.0], el.color(), true);
    batch.text(&mk_fit, [view_r[0] + 6.0, view_r[1] + view_r[3] - 11.0], COL_MUTED, false);

    let hy = view_r[1] + view_r[3] + 5.0;
    let hp_r = (b.hp / b.max_hp.max(1.0)).clamp(0.0, 1.0);
    draw_round_bar(batch, [px, hy, lw, 9.5], hp_r, if b.is_fainted() { COL_CRIMSON } else { COL_EMERALD });
    let hp_lbl = fit_text(batch, &format!("HP {:.0}/{:.0}", b.hp, b.max_hp), lw - 6.0);
    let hlw = batch.text_width(&hp_lbl);
    batch.text(&hp_lbl, [px + (lw - hlw) * 0.5, hy + 0.8], 0xFFFF_FFFF, true);

    let xp_r = (b.xp as f32 / b.xp_to_next().max(1) as f32).clamp(0.0, 1.0);
    draw_round_bar(batch, [px, hy + 13.0, lw, 5.5], xp_r, COL_CYAN);
    let xp_lbl = fit_text(batch, &format!("XP {}/{}", b.xp, b.xp_to_next()), lw - 4.0);
    batch.text(&xp_lbl, [px + 2.0, hy + 21.0], COL_MUTED, false);

    // Right Column: Saddle Equipment Slot (ONLY saddle, NO mount button) + Overflow-Proof Characteristics
    let rx = px + lw + 8.0;
    let rw = (pw - lw - 8.0).max(160.0);
    let text_max = (rw - 16.0).max(80.0);

    // 1) Saddle Equipment Card
    let eq_h = 48.0;
    let eq_r = [rx, cy, rw, eq_h];
    draw_round_box(batch, eq_r, 8.0, COL_CARD, Some(if b.saddled { COL_EMERALD } else { COL_GOLD }));
    let slot_r = [rx + 8.0, cy + 8.0, 32.0, 32.0];
    draw_round_box(
        batch,
        slot_r,
        6.0,
        if b.saddled { 0xEE0F_2A22 } else { 0xEE09_0E1C },
        Some(if b.saddled { COL_EMERALD } else { COL_BORDER }),
    );
    if b.saddled {
        if let Some(keys) = KEYS.get().copied() {
            let _ = batch.item(keys.saddle, [slot_r[0] + 4.0, slot_r[1] + 4.0], 24.0);
        }
    } else {
        batch.text("SILLA", [slot_r[0] + 4.0, slot_r[1] + 12.0], COL_MUTED, false);
    }

    let sx = rx + 48.0;
    let sw_btn = (rw - 56.0).max(80.0);
    let st_lbl = fit_text(
        batch,
        if b.saddled { "✓ Silla de Montura Equipada" } else { "Sin Silla — Equipa para montar con [M]" },
        sw_btn,
    );
    batch.text(&st_lbl, [sx, cy + 7.0], if b.saddled { COL_EMERALD } else { COL_MUTED }, true);
    let saddle_btn = [sx, cy + 20.0, sw_btn, 20.0];
    draw_round_btn(
        batch,
        saddle_btn,
        if b.saddled { "↩ Quitar Silla" } else { "🐴 Equipar Silla" },
        if b.saddled { COL_ORANGE } else { COL_GOLD },
        in_rect(mouse, saddle_btn),
        true,
    );

    // 2) Full Characteristics, IVs, Evolution & 4 Abilities Card (strictly fitted with `fit_text`!)
    let info_y = cy + eq_h + 6.0;
    let info_h = (ch - eq_h - 6.0).max(74.0);
    draw_round_box(batch, [rx, info_y, rw, info_h], 8.0, COL_CARD, Some(COL_BORDER));

    let star = if b.shiny || b.evolved { "★ " } else { "" };
    let evo_tag = if b.evolved { " · EVO" } else { "" };
    let l1 = fit_text(
        batch,
        &format!("{star}{}  Nv.{} {} · {}{evo_tag}", b.name, b.level, b.rank_badge(), el.label()),
        text_max,
    );
    batch.text(&l1, [rx + 8.0, info_y + 6.0], ac, true);

    let l2 = fit_text(
        batch,
        &format!("Naturaleza: {} · Rasgo: {}", b.nature.label(), b.trait_kind.label()),
        text_max,
    );
    batch.text(&l2, [rx + 8.0, info_y + 17.0], COL_TEXT, false);

    let l3 = fit_text(
        batch,
        &format!("Efecto: {} · ATQ {:.1}", b.trait_kind.desc(), b.atk),
        text_max,
    );
    batch.text(&l3, [rx + 8.0, info_y + 27.0], COL_GOLD, false);

    let l4 = fit_text(
        batch,
        &format!("IVs [{}]  HP:{}  ATQ:{}  DEF:{}  VEL:{}", b.iv_grade(), b.iv_hp, b.iv_atk, b.iv_def, b.iv_spd),
        text_max,
    );
    batch.text(&l4, [rx + 8.0, info_y + 38.0], COL_CYAN, true);

    if let Some(sp) = find_species(&b.kind) {
        let evo_raw = if b.evolved {
            format!("★ Evolución Nv.{EVOLUTION_LEVEL}: {} (Activa)", sp.evolved_name())
        } else {
            format!("Evolución Nv.{EVOLUTION_LEVEL}: {}", sp.evolved_name())
        };
        let l5 = fit_text(batch, &evo_raw, text_max);
        batch.text(&l5, [rx + 8.0, info_y + 49.0], COL_VIOLET, false);

        let ms = sp.moveset();
        let mw = (rw - 22.0) * 0.5;
        for (mi, ab) in ms.iter().enumerate() {
            let col_i = (mi % 2) as f32;
            let row_i = (mi / 2) as f32;
            let mx = rx + 8.0 + col_i * (mw + 6.0);
            let my = info_y + 61.0 + row_i * 14.0;
            if my + 11.0 <= info_y + info_h - 3.0 {
                draw_capsule_shape(batch, [mx, my + 2.0, 3.0, 8.5], ab.color());
                let ab_fit = fit_text(batch, &format!("[{}] {}", mi + 1, ab.name()), (mw - 8.0).max(30.0));
                batch.text(&ab_fit, [mx + 6.0, my + 2.0], ab.color(), true);
            }
        }
    }
}

fn handle_beast_info_click(cs: &mut ClientState, l: &Layout, by: f32, _bh: f32, mouse: [f32; 2]) {
    if cs.party.is_empty() {
        return;
    }
    let px = l.px + 10.0;
    let pw = l.pw - 20.0;
    let pill_w = (pw - 20.0) / 6.0;
    for i in 0..MAX_PARTY {
        let pr = [px + (i as f32) * (pill_w + 4.0), by + 2.0, pill_w, 16.0];
        if in_rect(mouse, pr) && i < cs.party.len() {
            cs.selected_slot = i;
            cs.queue_sound("poke_beasts:ui.click", 0.55, 1.05);
            return;
        }
    }

    let slot = cs.selected_slot.min(cs.party.len() - 1);
    let cy = by + 22.0;
    let lw = (pw * 0.34).clamp(112.0, 148.0);
    let rx = px + lw + 8.0;
    let rw = (pw - lw - 8.0).max(160.0);
    let slot_r = [rx + 8.0, cy + 8.0, 32.0, 32.0];
    let sx = rx + 48.0;
    let sw_btn = (rw - 56.0).max(80.0);
    let saddle_btn = [sx, cy + 20.0, sw_btn, 20.0];
    if in_rect(mouse, saddle_btn) || in_rect(mouse, slot_r) {
        cs.queued_c2s.push(vec![OP_TOGGLE_SADDLE, slot as u8]);
        cs.queue_sound("poke_beasts:ui.click", 0.65, 1.12);
    }
}
