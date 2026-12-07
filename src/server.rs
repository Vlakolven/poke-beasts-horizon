//! Authoritative server engine for PokeBeasts v2.0:
//! - Throwable capture balls + HP-based capture math + 3-shake animation
//! - 76+ species AI, 12 special abilities, elemental chart, Alpha/Legendary ascension
//! - Hostile mobs actively target beasts + dynamic wild level scaling + wild monster abilities
//! - Ground / Aquatic / Flying mount steering
//! - Custom Healing Machine block (ONLY heals main party 1..6, never PC box)
//! - Nightfall multiplayer cinematic trigger
//! - Custom weapons, Trainer & Alpha armor buffs, Trade, Friendly 1v1 Duels, Wildlife Spawner
//! - Auto-recall on disconnect (NO automatic lava rescue, per user request).

use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, OnceLock};

use mod_api::{
    ActiveEffect, BlockKey, BlockUpdateFlags, Compound, ConfigPath, EffectKey, EntityRef,
    EquipmentSlot, Hand, Host, ItemKey, ItemStack, LevelRef, LivingRef, MobRef, ParticleKey,
    ParticleOptions, PayloadBytes, PayloadId, PlayerRef, Registrar, ServerHost, SoundSource,
    SpawnReason, Tag, Text,
};

use crate::model::{
    parse_bestiary, serialize_bestiary, BeastEntry, BeastOrder, ServerConfig, TrainerBuffs,
    MAX_LEVEL, MAX_PARTY, MAX_PC,
};
use crate::net::{
    decode_mount_input, encode_attack_anim, encode_capture_cinematic, encode_nearby_bars,
    encode_nightfall, encode_sound_hint, encode_sync_full, encode_toast, encode_vs_banner,
    encode_world_map, get_str, AttackAnimPacket, BarRelation, CaptureCinematicPacket, MapBlip,
    NearbyBarInfo, NightfallPacket, PeerSummary, SyncFullPacket, VsBannerPacket, WorldMapPacket,
    MFLAG_BACK, MFLAG_FWD, MFLAG_JUMP, MFLAG_LEFT, MFLAG_RIGHT, MFLAG_SPRINT, OP_ACCEPT_DUEL,
    OP_ACCEPT_TRADE, OP_ATTACK_LOOK, OP_CHALLENGE_DUEL, OP_DECLINE_DUEL, OP_DECLINE_TRADE,
    OP_HEAL_MACHINE_START, OP_MOUNT_INPUT, OP_MOVE_FROM_PC, OP_MOVE_TO_PC, OP_PROPOSE_TRADE,
    OP_RELEASE, OP_RENAME_BEAST, OP_REQUEST_MAP, OP_REQUEST_SYNC, OP_SET_ORDER, OP_SHOP_BUY,
    OP_SWAP_PARTY, OP_TAG_SWAP, OP_TOGGLE_DEPLOY, OP_TOGGLE_MOUNT, OP_TOGGLE_SADDLE,
    OP_USE_SPECIAL, PAYLOAD_S2C, S2C_HEAL_PROGRESS, S2C_OPEN_BEAST_UI, S2C_OPEN_HEAL_MACHINE,
    S2C_OPEN_SHOP,
};
use crate::species::{
    compute_catch_chance, element_of, find_species, is_hostile_mob, BeastTrait, MountKind, Nature,
    SpecialAbility, StatusKind,
};

#[derive(Clone, Copy)]
pub struct ModKeys {
    pub capture_ball: ItemKey,
    pub great_ball: ItemKey,
    pub master_ball: ItemKey,
    pub dark_ball: ItemKey,
    pub whistle: ItemKey,
    pub recipe_book: ItemKey,
    pub saddle: ItemKey,
    pub xp_candy: ItemKey,
    pub healing_machine_item: ItemKey,
    pub healing_machine_block: BlockKey,
    pub beast_blade: ItemKey,
    pub tamer_whip: ItemKey,
    pub astral_staff: ItemKey,
    pub trainer_cap: ItemKey,
    pub trainer_jacket: ItemKey,
    pub trainer_pants: ItemKey,
    pub trainer_boots: ItemKey,
    pub alpha_crown: ItemKey,
    pub alpha_chestplate: ItemKey,
    pub alpha_leggings: ItemKey,
    pub alpha_boots: ItemKey,
    // Vanilla recipe & affinity-treat item keys (also used to render real 3D icons in visual Recipe Book!)
    pub v_iron: ItemKey,
    pub v_gold: ItemKey,
    pub v_diamond: ItemKey,
    pub v_amethyst: ItemKey,
    pub v_red_dye: ItemKey,
    pub v_redstone: ItemKey,
    pub v_redstone_block: ItemKey,
    pub v_lapis: ItemKey,
    pub v_obsidian: ItemKey,
    pub v_ender_pearl: ItemKey,
    pub v_string: ItemKey,
    pub v_leather: ItemKey,
    pub v_sugar: ItemKey,
    pub v_glass: ItemKey,
    pub v_blaze_rod: ItemKey,
    pub v_red_wool: ItemKey,
    pub v_blue_wool: ItemKey,
    pub v_white_wool: ItemKey,
    pub v_cobblestone: ItemKey,
    pub v_coal: ItemKey,
    pub v_stick: ItemKey,
    pub v_wheat: ItemKey,
    pub v_paper: ItemKey,
    pub v_book: ItemKey,
    pub v_emerald: ItemKey,
    pub v_rotten_flesh: ItemKey,
    pub v_bone: ItemKey,
    pub v_saddle: ItemKey,
    // Camp blocks
    pub b_oak_planks: BlockKey,
    pub b_cobblestone: BlockKey,
    pub b_oak_log: BlockKey,
    pub b_oak_fence: BlockKey,
    pub b_campfire: BlockKey,
    pub b_lantern: BlockKey,
    pub b_red_wool: BlockKey,
    pub b_blue_wool: BlockKey,
    pub b_white_wool: BlockKey,
    pub b_air: BlockKey,
    pub treat_beef: ItemKey,
    pub treat_pork: ItemKey,
    pub treat_chicken: ItemKey,
    pub treat_salmon: ItemKey,
    pub treat_cod: ItemKey,
    pub treat_berries: ItemKey,
    pub treat_apple: ItemKey,
    // Particles & Effects
    pub p_heart: ParticleKey,
    pub p_crit: ParticleKey,
    pub p_happy: ParticleKey,
    pub p_end_rod: ParticleKey,
    pub p_flame: ParticleKey,
    pub p_snow: ParticleKey,
    pub p_witch: ParticleKey,
    pub p_cloud: ParticleKey,
    pub e_speed: Option<EffectKey>,
    pub e_strength: Option<EffectKey>,
    pub e_resistance: Option<EffectKey>,
    pub e_slowness: Option<EffectKey>,
    pub e_poison: Option<EffectKey>,
    pub e_blindness: Option<EffectKey>,
    pub e_fire_res: Option<EffectKey>,
}

pub static KEYS: OnceLock<ModKeys> = OnceLock::new();

pub fn init_keys_from_registrar(r: &mut dyn Registrar) {
    let _ = KEYS.set(ModKeys {
        capture_ball: r.item_key("poke_beasts:capture_ball"),
        great_ball: r.item_key("poke_beasts:great_ball"),
        master_ball: r.item_key("poke_beasts:master_ball"),
        dark_ball: r.item_key("poke_beasts:dark_ball"),
        whistle: r.item_key("poke_beasts:beast_whistle"),
        recipe_book: r.item_key("poke_beasts:recipe_book"),
        saddle: r.item_key("poke_beasts:beast_saddle"),
        xp_candy: r.item_key("poke_beasts:xp_candy"),
        healing_machine_item: r.item_key("poke_beasts:healing_machine"),
        healing_machine_block: r.block_key("poke_beasts:healing_machine"),
        beast_blade: r.item_key("poke_beasts:beast_blade"),
        tamer_whip: r.item_key("poke_beasts:tamer_whip"),
        astral_staff: r.item_key("poke_beasts:astral_staff"),
        trainer_cap: r.item_key("poke_beasts:trainer_cap"),
        trainer_jacket: r.item_key("poke_beasts:trainer_jacket"),
        trainer_pants: r.item_key("poke_beasts:trainer_pants"),
        trainer_boots: r.item_key("poke_beasts:trainer_boots"),
        alpha_crown: r.item_key("poke_beasts:alpha_crown"),
        alpha_chestplate: r.item_key("poke_beasts:alpha_chestplate"),
        alpha_leggings: r.item_key("poke_beasts:alpha_leggings"),
        alpha_boots: r.item_key("poke_beasts:alpha_boots"),
        v_iron: r.item_key("minecraft:iron_ingot"),
        v_gold: r.item_key("minecraft:gold_ingot"),
        v_diamond: r.item_key("minecraft:diamond"),
        v_amethyst: r.item_key("minecraft:amethyst_shard"),
        v_red_dye: r.item_key("minecraft:red_dye"),
        v_redstone: r.item_key("minecraft:redstone"),
        v_redstone_block: r.item_key("minecraft:redstone_block"),
        v_lapis: r.item_key("minecraft:lapis_lazuli"),
        v_obsidian: r.item_key("minecraft:obsidian"),
        v_ender_pearl: r.item_key("minecraft:ender_pearl"),
        v_string: r.item_key("minecraft:string"),
        v_leather: r.item_key("minecraft:leather"),
        v_sugar: r.item_key("minecraft:sugar"),
        v_glass: r.item_key("minecraft:glass"),
        v_blaze_rod: r.item_key("minecraft:blaze_rod"),
        v_red_wool: r.item_key("minecraft:red_wool"),
        v_blue_wool: r.item_key("minecraft:blue_wool"),
        v_white_wool: r.item_key("minecraft:white_wool"),
        v_cobblestone: r.item_key("minecraft:cobblestone"),
        v_coal: r.item_key("minecraft:coal"),
        v_stick: r.item_key("minecraft:stick"),
        v_wheat: r.item_key("minecraft:wheat"),
        v_paper: r.item_key("minecraft:paper"),
        v_book: r.item_key("minecraft:book"),
        v_emerald: r.item_key("minecraft:emerald"),
        v_rotten_flesh: r.item_key("minecraft:rotten_flesh"),
        v_bone: r.item_key("minecraft:bone"),
        v_saddle: r.item_key("minecraft:saddle"),
        b_oak_planks: r.block_key("minecraft:oak_planks"),
        b_cobblestone: r.block_key("minecraft:cobblestone"),
        b_oak_log: r.block_key("minecraft:oak_log"),
        b_oak_fence: r.block_key("minecraft:oak_fence"),
        b_campfire: r.block_key("minecraft:campfire"),
        b_lantern: r.block_key("minecraft:lantern"),
        b_red_wool: r.block_key("minecraft:red_wool"),
        b_blue_wool: r.block_key("minecraft:blue_wool"),
        b_white_wool: r.block_key("minecraft:white_wool"),
        b_air: r.block_key("minecraft:air"),
        treat_beef: r.item_key("minecraft:cooked_beef"),
        treat_pork: r.item_key("minecraft:cooked_porkchop"),
        treat_chicken: r.item_key("minecraft:cooked_chicken"),
        treat_salmon: r.item_key("minecraft:cooked_salmon"),
        treat_cod: r.item_key("minecraft:cooked_cod"),
        treat_berries: r.item_key("minecraft:sweet_berries"),
        treat_apple: r.item_key("minecraft:apple"),
        p_heart: r.particle_key("minecraft:heart"),
        p_crit: r.particle_key("minecraft:crit"),
        p_happy: r.particle_key("minecraft:happy_villager"),
        p_end_rod: r.particle_key("minecraft:end_rod"),
        p_flame: r.particle_key("minecraft:flame"),
        p_snow: r.particle_key("minecraft:snowflake"),
        p_witch: r.particle_key("minecraft:witch"),
        p_cloud: r.particle_key("minecraft:cloud"),
        e_speed: Some(r.effect_key("minecraft:speed")),
        e_strength: Some(r.effect_key("minecraft:strength")),
        e_resistance: Some(r.effect_key("minecraft:resistance")),
        e_slowness: Some(r.effect_key("minecraft:slowness")),
        e_poison: Some(r.effect_key("minecraft:poison")),
        e_blindness: Some(r.effect_key("minecraft:blindness")),
        e_fire_res: Some(r.effect_key("minecraft:fire_resistance")),
    });
}

pub fn ball_kind_of(keys: &ModKeys, item: ItemKey) -> Option<u8> {
    if item == keys.capture_ball {
        Some(0)
    } else if item == keys.great_ball {
        Some(1)
    } else if item == keys.master_ball {
        Some(2)
    } else if item == keys.dark_ball {
        Some(3)
    } else {
        None
    }
}

pub fn ball_kind_of_thrown(kind: &str) -> Option<u8> {
    match kind {
        "poke_beasts:thrown_capture_ball" => Some(0),
        "poke_beasts:thrown_great_ball" => Some(1),
        "poke_beasts:thrown_master_ball" => Some(2),
        "poke_beasts:thrown_dark_ball" => Some(3),
        _ => None,
    }
}

#[derive(Clone)]
pub struct ActiveBeast {
    pub owner: u128,
    pub slot: usize,
    pub entity: EntityRef,
    pub forced_target: Option<EntityRef>,
    pub attack_cd: u8,
    pub special_ready_tick: u64,
    pub mounted: bool,
}

#[derive(Clone)]
struct PendingCapture {
    player: u128,
    target_id: u32,
    target: EntityRef,
    ball_kind: u8,
    chance: f32,
    shakes_done: u8,
    next_shake_tick: u64,
}

#[derive(Clone)]
struct FlyingBall {
    entity_id: u32,
    entity: EntityRef,
    player: u128,
    ball_kind: u8,
    expires_tick: u64,
}

#[derive(Clone)]
struct WildMobMeta {
    level: u16,
    next_ability_tick: u64,
    alert_text: String,
    alert_until: u64,
    marked_until: u64, // Marked by Beast Blade (+25% beast damage)
    is_boss: bool,     // Wandering Wild Alpha Boss!
}

#[derive(Clone)]
struct HealingSession {
    block_pos: [i32; 3],
    dimension: String,
    start_tick: u64,
    duration: u64,
}

#[derive(Clone)]
struct TradeOffer {
    from: u128,
    from_name: String,
    from_slot: usize,
    beast_name: String,
    beast_level: u16,
}

#[derive(Clone)]
struct ActiveDuel {
    p1: u128,
    p2: u128,
    p1_name: String,
    p2_name: String,
}

#[derive(Clone, Default)]
struct ActiveStatus {
    burn_until: u64,
    freeze_until: u64,
    paralyze_until: u64,
    bleed_until: u64,
}

impl ActiveStatus {
    fn mask(&self, now: u64) -> u8 {
        let mut m = 0u8;
        if now < self.burn_until {
            m |= StatusKind::Burn.bit();
        }
        if now < self.freeze_until {
            m |= StatusKind::Freeze.bit();
        }
        if now < self.paralyze_until {
            m |= StatusKind::Paralyze.bit();
        }
        if now < self.bleed_until {
            m |= StatusKind::Bleed.bit();
        }
        m
    }
}

#[derive(Default)]
pub struct ServerState {
    pub parties: HashMap<u128, Vec<BeastEntry>>,
    pub pcs: HashMap<u128, Vec<BeastEntry>>,
    pub bestiaries: HashMap<u128, HashSet<String>>,
    pub active: HashMap<u32, ActiveBeast>,
    pub starters_given: HashSet<u128>,
    pub starters_loaded: bool,
    pub v3_gifts_given: HashSet<u128>,
    pub v3_gifts_loaded: bool,
    pub config: ServerConfig,
    pub config_loaded: bool,
    pub tick: u64,
    pub rng_state: u64,
    pending_captures: Vec<PendingCapture>,
    flying_balls: Vec<FlyingBall>,
    wild_mobs: HashMap<u32, WildMobMeta>,
    healing_sessions: HashMap<u128, HealingSession>,
    pending_trades: HashMap<u128, TradeOffer>,   // key = recipient
    pending_duels: HashMap<u128, (u128, String)>, // key = challenged -> (challenger, name)
    active_duels: Vec<ActiveDuel>,
    last_night_day: i64,
    last_spawner_tick: u64,
    statuses: HashMap<u32, ActiveStatus>,
    camp_centers: Vec<[i32; 3]>,
    camps_loaded: bool,
    camp_nurses: HashSet<u32>,
    camp_merchants: HashSet<u32>,
}

static SERVER_STATE: OnceLock<Mutex<ServerState>> = OnceLock::new();

pub fn state() -> &'static Mutex<ServerState> {
    SERVER_STATE.get_or_init(|| {
        let mut s = ServerState::default();
        s.rng_state = 0x9E37_79B9_7F4A_7C15;
        s.last_night_day = -1;
        Mutex::new(s)
    })
}

fn next_rand(st: &mut ServerState) -> u64 {
    let mut x = st.rng_state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    st.rng_state = x;
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

fn rand_f32(st: &mut ServerState) -> f32 {
    ((next_rand(st) >> 40) as f32) / ((1u32 << 24) as f32)
}

// === Disk Persistence ===
fn ensure_config_loaded(host: &dyn ServerHost) -> ServerConfig {
    let mut st = state().lock().unwrap();
    if st.config_loaded {
        return st.config.clone();
    }
    st.config_loaded = true;
    let path = ConfigPath::new("poke_beasts_config.toml").unwrap();
    let cfg = match host.data_files().read(&path) {
        Ok(bytes) => ServerConfig::parse_toml(&String::from_utf8_lossy(&bytes)),
        _ => {
            let def = ServerConfig::default();
            let _ = host.data_files().write(&path, def.to_toml().as_bytes());
            def
        }
    };
    st.config = cfg.clone();
    cfg
}

fn party_path(uuid: u128) -> Option<ConfigPath> {
    ConfigPath::new(&format!("party_{uuid:032x}.txt")).ok()
}

fn pc_path(uuid: u128) -> Option<ConfigPath> {
    ConfigPath::new(&format!("pc_{uuid:032x}.txt")).ok()
}

fn bestiary_path(uuid: u128) -> Option<ConfigPath> {
    ConfigPath::new(&format!("bestiary_{uuid:032x}.txt")).ok()
}

fn load_list_disk(host: &dyn ServerHost, path: Option<ConfigPath>, limit: usize) -> Vec<BeastEntry> {
    let Some(p) = path else { return Vec::new() };
    let Ok(bytes) = host.data_files().read(&p) else {
        return Vec::new();
    };
    String::from_utf8_lossy(&bytes)
        .lines()
        .filter_map(BeastEntry::parse_line)
        .take(limit)
        .collect()
}

fn save_list_disk(host: &dyn ServerHost, path: Option<ConfigPath>, list: &[BeastEntry]) {
    let Some(p) = path else { return };
    let body = list
        .iter()
        .map(BeastEntry::serialize_line)
        .collect::<Vec<_>>()
        .join("\n");
    let _ = host.data_files().write(&p, body.as_bytes());
}

fn load_bestiary_disk(host: &dyn ServerHost, uuid: u128) -> HashSet<String> {
    let Some(p) = bestiary_path(uuid) else {
        return HashSet::new();
    };
    let Ok(bytes) = host.data_files().read(&p) else {
        return HashSet::new();
    };
    parse_bestiary(&String::from_utf8_lossy(&bytes))
}

fn save_bestiary_disk(host: &dyn ServerHost, uuid: u128, set: &HashSet<String>) {
    let Some(p) = bestiary_path(uuid) else { return };
    let _ = host.data_files().write(&p, serialize_bestiary(set).as_bytes());
}

fn ensure_player_loaded(host: &dyn ServerHost, st: &mut ServerState, uuid: u128) {
    if !st.parties.contains_key(&uuid) {
        let p = load_list_disk(host, party_path(uuid), MAX_PARTY);
        st.parties.insert(uuid, p);
    }
    if !st.pcs.contains_key(&uuid) {
        let pc = load_list_disk(host, pc_path(uuid), MAX_PC);
        st.pcs.insert(uuid, pc);
    }
    if !st.bestiaries.contains_key(&uuid) {
        let mut b = load_bestiary_disk(host, uuid);
        if let Some(party) = st.parties.get(&uuid) {
            for e in party {
                b.insert(e.kind.clone());
            }
        }
        if let Some(pc) = st.pcs.get(&uuid) {
            for e in pc {
                b.insert(e.kind.clone());
            }
        }
        st.bestiaries.insert(uuid, b);
    }
}

pub fn compute_trainer_buffs(host: &dyn Host, player: PlayerRef) -> TrainerBuffs {
    let mut b = TrainerBuffs::base();
    let Some(keys) = KEYS.get() else { return b };
    let liv = LivingRef::new(player.entity());

    if let Some(head) = liv.equipment(host, EquipmentSlot::Head) {
        let it = head.item();
        if it == keys.trainer_cap {
            b.catch_bonus += 0.15;
            b.show_catch_pct = true;
        } else if it == keys.alpha_crown {
            b.catch_bonus += 0.10;
            b.ability_mult += 0.25;
            b.cd_mult *= 0.80;
            b.show_catch_pct = true;
        }
    }
    if let Some(chest) = liv.equipment(host, EquipmentSlot::Chest) {
        let it = chest.item();
        if it == keys.trainer_jacket {
            b.hp_mult += 0.20;
        } else if it == keys.alpha_chestplate {
            b.hp_mult += 0.35;
            b.dmg_mult += 0.35;
        }
    }
    if let Some(legs) = liv.equipment(host, EquipmentSlot::Legs) {
        let it = legs.item();
        if it == keys.trainer_pants {
            b.speed_mult += 0.20;
        } else if it == keys.alpha_leggings {
            b.speed_mult += 0.35;
        }
    }
    if let Some(feet) = liv.equipment(host, EquipmentSlot::Feet) {
        let it = feet.item();
        if it == keys.trainer_boots {
            b.xp_mult += 0.20;
        } else if it == keys.alpha_boots {
            b.xp_mult += 0.35;
            b.resistance_aura = true;
        }
    }
    b
}

pub fn look_direction(yaw_deg: f32, pitch_deg: f32) -> [f64; 3] {
    let yaw = f64::from(yaw_deg).to_radians();
    let pitch = f64::from(pitch_deg).to_radians();
    let cos_p = pitch.cos();
    [-yaw.sin() * cos_p, -pitch.sin(), yaw.cos() * cos_p]
}

pub fn dist_sq(a: [f64; 3], b: [f64; 3]) -> f64 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    let dz = a[2] - b[2];
    dx * dx + dy * dy + dz * dz
}

fn send_toast(host: &mut dyn ServerHost, player: PlayerRef, color: u32, title: &str, subtitle: &str) {
    let _ = player.send_payload(
        host,
        &PayloadId(PAYLOAD_S2C.into()),
        PayloadBytes(encode_toast(color, title, subtitle)),
    );
}

pub fn sync_player(host: &mut dyn ServerHost, player: PlayerRef) {
    let uuid = player.uuid();
    let buffs = compute_trainer_buffs(host, player);
    let peers: Vec<String> = host
        .players()
        .server_players()
        .into_iter()
        .filter(|p| p.uuid() != uuid)
        .filter_map(|p| p.name(host))
        .collect();

    let pkt = {
        let mut st = state().lock().unwrap();
        ensure_player_loaded(host, &mut st, uuid);
        let now = st.tick;
        let party = st.parties.get(&uuid).cloned().unwrap_or_default();
        let pc = st.pcs.get(&uuid).cloned().unwrap_or_default();
        let bestiary = st.bestiaries.get(&uuid).cloned().unwrap_or_default();
        let mut caught_ids: Vec<String> = bestiary.into_iter().collect();
        caught_ids.sort();
        let bestiary_count = caught_ids.len() as u16;

        let mut special_cd_pct = 0u8;
        let mut riding_slot = None;
        for act in st.active.values() {
            if act.owner == uuid {
                if act.mounted {
                    riding_slot = Some(act.slot as u8);
                }
                if act.special_ready_tick > now
                    && let Some(b) = party.get(act.slot)
                {
                    let total = ((b.ability().cooldown_ticks() as f32) * buffs.cd_mult).max(20.0);
                    let rem = (act.special_ready_tick - now) as f32;
                    special_cd_pct = ((rem / total) * 100.0).clamp(1.0, 100.0) as u8;
                }
            }
        }
        let incoming_trade = st
            .pending_trades
            .get(&uuid)
            .map(|t| format!("{}|{}|{}", t.from_name, t.beast_name, t.beast_level))
            .unwrap_or_default();
        let incoming_duel = st
            .pending_duels
            .get(&uuid)
            .map(|(_, n)| n.clone())
            .unwrap_or_default();
        let duel_status = st
            .active_duels
            .iter()
            .find(|d| d.p1 == uuid || d.p2 == uuid)
            .map(|d| format!("DUELO: {} vs {}", d.p1_name, d.p2_name))
            .unwrap_or_default();

        SyncFullPacket {
            party,
            pc,
            bestiary_count,
            caught_ids,
            buffs,
            special_cd_pct,
            riding_slot,
            peers,
            incoming_trade,
            incoming_duel,
            duel_status,
        }
    };
    let _ = player.send_payload(
        host,
        &PayloadId(PAYLOAD_S2C.into()),
        PayloadBytes(encode_sync_full(&pkt)),
    );
}

fn give_stack(host: &mut dyn ServerHost, player: PlayerRef, key: ItemKey, count: u32) {
    if let Some(stack) = ItemStack::new(key, count) {
        let _ = player.give_stack(host, stack);
    }
}

fn consume_one_item(host: &mut dyn ServerHost, player: PlayerRef, target_key: ItemKey) {
    if let Some(slots) = player.inventory_slots(host) {
        for (slot_idx, stack) in slots {
            if stack.item() == target_key {
                let next = stack.shrink(1);
                let _ = player.set_inventory_slot(host, slot_idx, next);
                return;
            }
        }
    }
}

// === Variant NBT preservation ===
fn extract_variant_string(nbt: &Compound) -> String {
    let mut parts = Vec::new();
    let mut has_variant_int = false;
    let mut variant_str: Option<String> = None;
    for (k, v) in nbt {
        match (k.to_string_lossy().as_str(), v) {
            ("Color", Tag::Byte(c)) => parts.push(format!("Color={c}")),
            ("Variant", Tag::Int(iv)) => {
                has_variant_int = true;
                parts.push(format!("VariantInt={iv}"));
            }
            ("variant", Tag::String(s)) => {
                variant_str = Some(format!("variant={}", s.to_string_lossy()));
            }
            ("Age", Tag::Int(age)) if *age < 0 => parts.push("Baby=1".to_owned()),
            _ => {}
        }
    }
    if !has_variant_int
        && let Some(vs) = variant_str
    {
        parts.push(vs);
    }
    parts.join(";")
}

pub fn build_variant_nbt(variant: &str) -> Compound {
    let mut nbt = Compound::new();
    for pair in variant.split(';') {
        if let Some((k, v)) = pair.split_once('=') {
            match k {
                "Color" => {
                    if let Ok(c) = v.parse::<i8>() {
                        nbt.insert("Color".into(), Tag::Byte(c));
                    }
                }
                "VariantInt" => {
                    if let Ok(iv) = v.parse::<i32>() {
                        nbt.insert("Variant".into(), Tag::Int(iv));
                    }
                }
                "variant" => {
                    nbt.insert("variant".into(), Tag::String(v.into()));
                }
                "Baby" => {
                    nbt.insert("Age".into(), Tag::Int(-24000));
                }
                _ => {}
            }
        }
    }
    nbt
}

fn send_sound_hint(host: &mut dyn ServerHost, player: PlayerRef, sound: &str, vol: f32, pitch: f32) {
    let _ = player.send_payload(
        host,
        &PayloadId(PAYLOAD_S2C.into()),
        PayloadBytes(encode_sound_hint(sound, vol, pitch)),
    );
}

pub fn is_affinity_treat(keys: &ModKeys, item: ItemKey) -> bool {
    item == keys.treat_beef
        || item == keys.treat_pork
        || item == keys.treat_chicken
        || item == keys.treat_salmon
        || item == keys.treat_cod
        || item == keys.treat_berries
        || item == keys.treat_apple
}

const ALL_RECIPE_IDS: &[&str] = &[
    "poke_beasts:capture_ball",
    "poke_beasts:great_ball",
    "poke_beasts:dark_ball",
    "poke_beasts:master_ball",
    "poke_beasts:beast_whistle",
    "poke_beasts:recipe_book",
    "poke_beasts:beast_saddle",
    "poke_beasts:xp_candy",
    "poke_beasts:healing_machine",
    "poke_beasts:beast_blade",
    "poke_beasts:tamer_whip",
    "poke_beasts:astral_staff",
    "poke_beasts:trainer_cap",
    "poke_beasts:trainer_jacket",
    "poke_beasts:trainer_pants",
    "poke_beasts:trainer_boots",
    "poke_beasts:alpha_crown",
    "poke_beasts:alpha_chestplate",
    "poke_beasts:alpha_leggings",
    "poke_beasts:alpha_boots",
];

fn load_uuid_set_disk(host: &dyn ServerHost, filename: &str) -> HashSet<u128> {
    let mut set = HashSet::new();
    if let Ok(p) = ConfigPath::new(filename)
        && let Ok(bytes) = host.data_files().read(&p)
    {
        for line in String::from_utf8_lossy(&bytes).lines() {
            if let Ok(u) = u128::from_str_radix(line.trim(), 16) {
                set.insert(u);
            }
        }
    }
    set
}

fn save_uuid_set_disk(host: &dyn ServerHost, filename: &str, set: &HashSet<u128>) {
    if let Ok(p) = ConfigPath::new(filename) {
        let mut body = String::new();
        for u in set {
            body.push_str(&format!("{u:032x}\n"));
        }
        let _ = host.data_files().write(&p, body.as_bytes());
    }
}

// === Lifecycle Hooks ===
pub fn on_player_logged_in(host: &mut dyn ServerHost, uuid: u128) {
    let _ = ensure_config_loaded(host);
    let Some(keys) = KEYS.get().copied() else { return };
    let Some(player) = host.player(uuid) else { return };

    // Always unlock all 20 mod recipes in Minecraft's green crafting-table Recipe Book!
    let _ = player.award_recipes(host, ALL_RECIPE_IDS);

    let (need_starter, need_v3_gift) = {
        let mut st = state().lock().unwrap();
        if !st.starters_loaded {
            st.starters_given = load_uuid_set_disk(host, "starters.txt");
            st.starters_loaded = true;
        }
        if !st.v3_gifts_loaded {
            st.v3_gifts_given = load_uuid_set_disk(host, "v3_gifts.txt");
            st.v3_gifts_loaded = true;
        }
        ensure_player_loaded(host, &mut st, uuid);
        let starter = if st.starters_given.insert(uuid) {
            save_uuid_set_disk(host, "starters.txt", &st.starters_given);
            true
        } else {
            false
        };
        let gift = if st.v3_gifts_given.insert(uuid) {
            save_uuid_set_disk(host, "v3_gifts.txt", &st.v3_gifts_given);
            true
        } else {
            false
        };
        (starter, gift)
    };

    if need_starter {
        give_stack(host, player, keys.capture_ball, 8);
        give_stack(host, player, keys.great_ball, 2);
        give_stack(host, player, keys.dark_ball, 2);
        give_stack(host, player, keys.master_ball, 1);
        give_stack(host, player, keys.whistle, 1);
        give_stack(host, player, keys.saddle, 1);
    }
    if need_v3_gift {
        give_stack(host, player, keys.recipe_book, 1);
        give_stack(host, player, keys.healing_machine_item, 1);
        let _ = player.tell(
            host,
            Text::literal(
                "§b[PokeBeasts v3.0] §f¡Recibiste tu §eLibro de Recetas§f y una §aMáquina de Curación§f para tu casa! Todas las recetas se desbloquearon también en tu mesa de crafteo. Pulsa §e[R]§f para el menú Smash Ultimate.",
            ),
        );
    }
    sync_player(host, player);
}

pub fn on_player_logged_out(host: &mut dyn ServerHost, uuid: u128) {
    // Auto-recall any active beast when disconnecting so it's never lost in unloaded chunks!
    let to_recall: Vec<(usize, EntityRef)> = {
        let mut st = state().lock().unwrap();
        let keys_remove: Vec<u32> = st
            .active
            .iter()
            .filter(|(_, a)| a.owner == uuid)
            .map(|(&id, _)| id)
            .collect();
        let mut list = Vec::new();
        for eid in keys_remove {
            if let Some(a) = st.active.remove(&eid) {
                if let Some(party) = st.parties.get_mut(&uuid)
                    && let Some(b) = party.get_mut(a.slot)
                {
                    b.active = false;
                }
                list.push((a.slot, a.entity));
            }
        }
        st.healing_sessions.remove(&uuid);
        st.pending_trades.remove(&uuid);
        st.pending_duels.remove(&uuid);
        st.active_duels.retain(|d| d.p1 != uuid && d.p2 != uuid);
        list
    };

    for (slot, ent) in to_recall {
        let hp_now = LivingRef::new(ent).health(host);
        let _ = ent.discard(host);
        let snap = {
            let mut st = state().lock().unwrap();
            if let Some(party) = st.parties.get_mut(&uuid) {
                if let Some(b) = party.get_mut(slot)
                    && let Some(h) = hp_now
                {
                    b.hp = h.clamp(1.0, b.max_hp);
                }
                Some(party.clone())
            } else {
                None
            }
        };
        if let Some(s) = snap {
            save_list_disk(host, party_path(uuid), &s);
        }
    }
}

/// Visual 3D body hit envelope for custom creatures whose models are larger than their vanilla template hitbox.
pub fn custom_body_hit(ball_pos: [f64; 3], mob_pos: [f64; 3], kind_id: &str) -> bool {
    let (radius, height) = match kind_id {
        "poke_beasts:giraffe"
        | "poke_beasts:elephant"
        | "poke_beasts:frost_golem"
        | "poke_beasts:crystal_dragon"
        | "poke_beasts:magma_drake" => (1.55_f64, 3.1_f64),
        "poke_beasts:gorilla"
        | "poke_beasts:rhino"
        | "poke_beasts:forest_bear"
        | "poke_beasts:lion"
        | "poke_beasts:tiger"
        | "poke_beasts:orca"
        | "poke_beasts:shark"
        | "poke_beasts:storm_griffin"
        | "poke_beasts:phoenix"
        | "poke_beasts:shadow_stalker" => (1.35_f64, 2.35_f64),
        _ => (1.10_f64, 1.55_f64),
    };
    let dx = ball_pos[0] - mob_pos[0];
    let dz = ball_pos[2] - mob_pos[2];
    let dy = ball_pos[1] - mob_pos[1];
    (dx * dx + dz * dz) <= radius * radius && (-0.25..=height).contains(&dy)
}

pub fn on_projectile_launch(
    host: &mut dyn ServerHost,
    player_uuid: Option<u128>,
    entity_id: u32,
    kind: &str,
) {
    let Some(ball_kind) = ball_kind_of_thrown(kind) else {
        return;
    };
    let Some(player) = player_uuid else {
        return;
    };
    let Some(entity) = host.entity(entity_id) else {
        return;
    };
    let mut st = state().lock().unwrap();
    let exp = st.tick.wrapping_add(80);
    st.flying_balls.push(FlyingBall {
        entity_id,
        entity,
        player,
        ball_kind,
        expires_tick: exp,
    });
}

pub fn on_projectile_impact(
    host: &mut dyn ServerHost,
    dimension: &str,
    projectile_id: u32,
    kind: &str,
    owner_id: u32,
    direct_entity: Option<u32>,
    at: [f64; 3],
) -> bool {
    let Some(ball_kind) = ball_kind_of_thrown(kind) else {
        return false;
    };
    let tracked_player = {
        let mut st = state().lock().unwrap();
        let found = st
            .flying_balls
            .iter()
            .find(|b| b.entity_id == projectile_id)
            .map(|b| b.player);
        st.flying_balls.retain(|b| b.entity_id != projectile_id);
        found
    };

    let player_opt = host
        .entity(owner_id)
        .and_then(|e| e.uuid(host))
        .and_then(|u| host.player(u))
        .or_else(|| tracked_player.and_then(|u| host.player(u)));
    let Some(player) = player_opt else {
        return false;
    };

    // 1) Direct entity hit on template hitbox
    if let Some(tid) = direct_entity
        && let Some(target) = host.entity(tid)
        && begin_capture_attempt(host, player, target, ball_kind)
    {
        return true;
    }

    // 2) Splash-assist when a ball clips the ground/wall right beside a catchable creature
    let Some(level) = host.level(dimension) else {
        return false;
    };
    let min = [at[0] - 2.1, at[1] - 2.2, at[2] - 2.1];
    let max = [at[0] + 2.1, at[1] + 1.4, at[2] + 2.1];
    let Some(nearby) = level.entities_in(host, min, max) else {
        return false;
    };
    let (active_ids, pending_ids): (HashSet<u32>, HashSet<u32>) = {
        let st = state().lock().unwrap();
        (
            st.active.keys().copied().collect(),
            st.pending_captures.iter().map(|c| c.target_id).collect(),
        )
    };
    let best = nearby
        .into_iter()
        .filter_map(|e| {
            let eid = e.id();
            if eid == owner_id || eid == projectile_id || active_ids.contains(&eid) || pending_ids.contains(&eid) {
                return None;
            }
            if !LivingRef::new(e).alive(host).unwrap_or(false) {
                return None;
            }
            let kind_str = e.kind(host)?.id(host);
            let sp = find_species(&kind_str)?;
            let epos = e.position(host)?;
            let d2 = dist_sq(at, [epos[0], epos[1] + if sp.is_custom { 0.9 } else { 0.5 }, epos[2]]);
            let max_r2 = if sp.is_custom { 4.8 } else { 2.6 };
            (d2 <= max_r2).then_some((d2, e))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, e)| e);

    if let Some(target) = best {
        return begin_capture_attempt(host, player, target, ball_kind);
    }
    false
}

/// Checks active flying Capture Balls against the full 3D visual body of custom creatures
/// so shots aimed at a Gorilla's chest or a Giraffe's head never pass over their wolf template hitbox.
fn process_flying_balls(host: &mut dyn ServerHost, level: LevelRef) {
    let (now, balls, active_ids, pending_ids): (u64, Vec<FlyingBall>, HashSet<u32>, HashSet<u32>) = {
        let mut st = state().lock().unwrap();
        let now = st.tick;
        st.flying_balls.retain(|b| now <= b.expires_tick);
        if st.flying_balls.is_empty() {
            return;
        }
        (
            now,
            st.flying_balls.clone(),
            st.active.keys().copied().collect(),
            st.pending_captures.iter().map(|c| c.target_id).collect(),
        )
    };
    let _ = now;
    let mut consumed = Vec::new();
    for b in balls {
        if b.entity.level(host) != Some(level) {
            continue;
        }
        let Some(bpos) = b.entity.position(host) else {
            consumed.push(b.entity_id);
            continue;
        };
        let min = [bpos[0] - 2.0, bpos[1] - 3.2, bpos[2] - 2.0];
        let max = [bpos[0] + 2.0, bpos[1] + 0.8, bpos[2] + 2.0];
        let Some(nearby) = level.entities_in(host, min, max) else {
            continue;
        };
        let mut hit_target = None;
        for e in nearby {
            let eid = e.id();
            if eid == b.entity_id || active_ids.contains(&eid) || pending_ids.contains(&eid) {
                continue;
            }
            if !LivingRef::new(e).alive(host).unwrap_or(false) {
                continue;
            }
            let Some(kind_str) = e.kind(host).map(|k| k.id(host)) else {
                continue;
            };
            let Some(sp) = find_species(&kind_str) else {
                continue;
            };
            if !sp.is_custom {
                continue;
            }
            if let Some(epos) = e.position(host)
                && custom_body_hit(bpos, epos, sp.id)
            {
                hit_target = Some(e);
                break;
            }
        }
        if let Some(target) = hit_target
            && let Some(player) = host.player(b.player)
            && begin_capture_attempt(host, player, target, b.ball_kind)
        {
            let _ = b.entity.discard(host);
            consumed.push(b.entity_id);
        }
    }
    if !consumed.is_empty() {
        let mut st = state().lock().unwrap();
        st.flying_balls.retain(|b| !consumed.contains(&b.entity_id));
    }
}

// === Capture Initiation (3-shake animated capture!) ===
pub fn begin_capture_attempt(
    host: &mut dyn ServerHost,
    player: PlayerRef,
    target: EntityRef,
    ball_kind: u8,
) -> bool {
    let Some(keys) = KEYS.get().copied() else {
        return false;
    };
    let cfg = ensure_config_loaded(host);

    {
        let st = state().lock().unwrap();
        if st.active.contains_key(&target.id()) {
            let _ = player.action_bar(host, Text::literal("§cEste compañero ya pertenece a un entrenador."));
            return false;
        }
        if st.pending_captures.iter().any(|c| c.target_id == target.id()) {
            return false;
        }
    }

    let Some(kind_key) = target.kind(host) else {
        return false;
    };
    let kind_str = kind_key.id(host);
    let Some(info) = find_species(&kind_str) else {
        let _ = player.action_bar(host, Text::literal("§eEsa criatura no es capturable."));
        return false;
    };
    if info.is_monster && !cfg.allow_hostile_capture {
        let _ = player.action_bar(host, Text::literal("§cLa captura de monstruos está desactivada en este servidor."));
        return false;
    }

    let living = LivingRef::new(target);
    let hp = living.health(host).unwrap_or(info.base_hp);
    let max_hp = living.max_health(host).unwrap_or(info.base_hp);
    let is_night = target
        .level(host)
        .and_then(|l| l.day_time(host))
        .is_some_and(|t| (t % 24000) >= 13000 && (t % 24000) <= 23000);
    let buffs = compute_trainer_buffs(host, player);
    let chance = compute_catch_chance(info, hp, max_hp, ball_kind, is_night, buffs.catch_bonus);

    let pos = target.position(host).unwrap_or([0.0; 3]);
    let ball_particle = match ball_kind {
        1 => keys.p_snow,
        2 => keys.p_happy,
        3 => keys.p_witch,
        _ => keys.p_flame,
    };
    if let Some(level) = target.level(host) {
        let _ = level.send_particles(
            host,
            &ParticleOptions::simple(ball_particle),
            None,
            [pos[0], pos[1] + 0.85, pos[2]],
            [0.5, 0.5, 0.5],
            0.08,
            18,
        );
    }
    send_sound_hint(host, player, "poke_beasts:fx.capture_shake", 0.9, 1.0);
    let _ = player.send_payload(
        host,
        &PayloadId(PAYLOAD_S2C.into()),
        PayloadBytes(encode_capture_cinematic(&CaptureCinematicPacket {
            entity_id: target.id(),
            pos,
            target_kind: info.id.to_owned(),
            target_name: info.name.to_owned(),
            ball_kind,
            stage: 0,
            shakes: 0,
            slot_or_pc: 0,
            shiny: false,
        })),
    );
    let _ = player.action_bar(
        host,
        Text::literal(format!(
            "§b● Capturando {}... ({}%)",
            info.name,
            (chance * 100.0).round() as u32
        )),
    );

    // Pause mob during cinematic 3-shake sequence!
    let _ = MobRef::new(target).set_no_ai(host, true);

    let mut st = state().lock().unwrap();
    let now = st.tick;
    st.pending_captures.push(PendingCapture {
        player: player.uuid(),
        target_id: target.id(),
        target,
        ball_kind,
        chance,
        shakes_done: 0,
        next_shake_tick: now + 11,
    });
    true
}

fn process_pending_captures(host: &mut dyn ServerHost) {
    let Some(keys) = KEYS.get().copied() else { return };
    let now = state().lock().unwrap().tick;
    let ready_indices: Vec<PendingCapture> = {
        let mut st = state().lock().unwrap();
        let mut due = Vec::new();
        let mut keep = Vec::new();
        for c in st.pending_captures.drain(..) {
            if now >= c.next_shake_tick {
                due.push(c);
            } else {
                keep.push(c);
            }
        }
        st.pending_captures = keep;
        due
    };

    for mut cap in ready_indices {
        let Some(player) = host.player(cap.player) else {
            let _ = MobRef::new(cap.target).set_no_ai(host, false);
            continue;
        };
        if !LivingRef::new(cap.target).alive(host).unwrap_or(false) {
            continue;
        }
        let pos = cap.target.position(host).unwrap_or([0.0; 3]);
        let level_opt = cap.target.level(host);
        let kind_str_peek = cap.target.kind(host).map(|k| k.id(host)).unwrap_or_default();
        let sp_name_peek = find_species(&kind_str_peek).map_or("Criatura", |s| s.name);

        let ball_particle = match cap.ball_kind {
            1 => keys.p_snow,
            2 => keys.p_happy,
            3 => keys.p_witch,
            _ => keys.p_flame,
        };

        if cap.shakes_done < 3 {
            // Shake tick with colored pulse & cinematic sync!
            cap.shakes_done += 1;
            let pitch = 0.90 + f32::from(cap.shakes_done) * 0.16;
            send_sound_hint(host, player, "poke_beasts:fx.capture_shake", 0.9, pitch);
            if let Some(level) = level_opt {
                let _ = level.send_particles(
                    host,
                    &ParticleOptions::simple(ball_particle),
                    None,
                    [pos[0], pos[1] + 0.9, pos[2]],
                    [0.42, 0.35, 0.42],
                    0.06,
                    12,
                );
            }
            let _ = player.send_payload(
                host,
                &PayloadId(PAYLOAD_S2C.into()),
                PayloadBytes(encode_capture_cinematic(&CaptureCinematicPacket {
                    entity_id: cap.target_id,
                    pos,
                    target_kind: kind_str_peek,
                    target_name: sp_name_peek.to_owned(),
                    ball_kind: cap.ball_kind,
                    stage: 0,
                    shakes: cap.shakes_done,
                    slot_or_pc: 0,
                    shiny: false,
                })),
            );
            cap.next_shake_tick = now + 11;
            state().lock().unwrap().pending_captures.push(cap);
            continue;
        }

        // Final resolution after 3 shakes!
        let (roll, shiny_roll, nat_roll, wild_lv, was_boss, shiny_cfg) = {
            let mut st = state().lock().unwrap();
            let (wlv, boss) = st
                .wild_mobs
                .get(&cap.target_id)
                .map_or((1, false), |m| (m.level, m.is_boss));
            let r = rand_f32(&mut st);
            let sr = rand_f32(&mut st);
            let nr = (next_rand(&mut st) % 6) as u8;
            let sc = st.config.shiny_chance;
            (r, sr, nr, wlv, boss, sc)
        };

        let success = cap.ball_kind == 2 || roll <= cap.chance;
        if !success {
            let _ = MobRef::new(cap.target).set_no_ai(host, false);
            if let Some(level) = level_opt {
                let _ = level.send_particles(
                    host,
                    &ParticleOptions::simple(keys.p_cloud),
                    None,
                    [pos[0], pos[1] + 0.8, pos[2]],
                    [0.5, 0.5, 0.5],
                    0.09,
                    18,
                );
            }
            let _ = player.play_sound(host, "minecraft:entity.item.break", SoundSource::Players, 0.85, 0.8);
            let _ = player.send_payload(
                host,
                &PayloadId(PAYLOAD_S2C.into()),
                PayloadBytes(encode_capture_cinematic(&CaptureCinematicPacket {
                    entity_id: cap.target_id,
                    pos,
                    target_kind: kind_str_peek,
                    target_name: sp_name_peek.to_owned(),
                    ball_kind: cap.ball_kind,
                    stage: 3,
                    shakes: 3,
                    slot_or_pc: 0,
                    shiny: false,
                })),
            );
            let _ = player.action_bar(
                host,
                Text::literal("§c¡Se escapó! Debilítalo más con el Látigo de Domador o usa Super/Oscura."),
            );
            continue;
        }

        // CAPTURED!
        let Some(kind_key) = cap.target.kind(host) else {
            let _ = MobRef::new(cap.target).set_no_ai(host, false);
            continue;
        };
        let kind_str = kind_key.id(host);
        let Some(info) = find_species(&kind_str) else {
            let _ = MobRef::new(cap.target).set_no_ai(host, false);
            continue;
        };
        let variant = cap
            .target
            .nbt(host)
            .map(|n| extract_variant_string(&n))
            .unwrap_or_default();
        let cur_hp = LivingRef::new(cap.target).health(host).unwrap_or(info.base_hp);
        // Roll random Nature, random Passive Trait & random Individual Values (IVs 0..=15)!
        let (trait_roll, ivs) = {
            let mut st = state().lock().unwrap();
            let tr = (next_rand(&mut st) % 8) as u8;
            let iv0 = (next_rand(&mut st) % 16) as u8;
            let iv1 = (next_rand(&mut st) % 16) as u8;
            let iv2 = (next_rand(&mut st) % 16) as u8;
            let iv3 = (next_rand(&mut st) % 16) as u8;
            (tr, [iv0, iv1, iv2, iv3])
        };
        let shiny = shiny_roll < if was_boss { 0.35 } else { shiny_cfg };
        let nature = Nature::from_u8(nat_roll);
        let mut entry = BeastEntry::from_species_rolled(
            info,
            cur_hp,
            wild_lv.min(35),
            shiny,
            nature,
            variant,
            BeastTrait::from_u8(trait_roll),
            ivs,
        );
        if cap.ball_kind == 1 || cap.ball_kind == 2 {
            entry.hp = entry.max_hp;
        }

        let (stored_where, slot_num, party_snap, pc_snap, best_snap) = {
            let mut st = state().lock().unwrap();
            ensure_player_loaded(host, &mut st, cap.player);
            st.wild_mobs.remove(&cap.target_id);
            let best = st.bestiaries.entry(cap.player).or_default();
            best.insert(entry.kind.clone());
            let best_s = best.clone();

            let party = st.parties.entry(cap.player).or_default();
            if party.len() < MAX_PARTY {
                party.push(entry.clone());
                let idx = party.len() as u8;
                (1u8, idx, Some(party.clone()), None, best_s)
            } else {
                let pc = st.pcs.entry(cap.player).or_default();
                if pc.len() < MAX_PC {
                    pc.push(entry.clone());
                    let idx = pc.len() as u8;
                    (2u8, idx, None, Some(pc.clone()), best_s)
                } else {
                    (0u8, 0u8, None, None, best_s)
                }
            }
        };

        if stored_where == 0 {
            let _ = MobRef::new(cap.target).set_no_ai(host, false);
            let _ = player.action_bar(host, Text::literal("§cEquipo (6/6) y Caja PC (36/36) llenos."));
            continue;
        }

        let _ = cap.target.discard(host);
        if let Some(p) = party_snap {
            save_list_disk(host, party_path(cap.player), &p);
        }
        if let Some(pc) = pc_snap {
            save_list_disk(host, pc_path(cap.player), &pc);
        }
        save_bestiary_disk(host, cap.player, &best_snap);

        if let Some(level) = level_opt {
            let _ = level.send_particles(
                host,
                &ParticleOptions::simple(keys.p_heart),
                None,
                [pos[0], pos[1] + 0.9, pos[2]],
                [0.65, 0.65, 0.65],
                0.08,
                22,
            );
            let _ = level.send_particles(
                host,
                &ParticleOptions::simple(if shiny { keys.p_happy } else { keys.p_end_rod }),
                None,
                [pos[0], pos[1] + 1.0, pos[2]],
                [0.85, 0.85, 0.85],
                0.12,
                30,
            );
        }
        send_sound_hint(
            host,
            player,
            if stored_where == 2 {
                "poke_beasts:fx.capture_pc"
            } else {
                "poke_beasts:fx.capture_success"
            },
            1.0,
            if shiny { 1.12 } else { 1.0 },
        );
        let _ = player.send_payload(
            host,
            &PayloadId(PAYLOAD_S2C.into()),
            PayloadBytes(encode_capture_cinematic(&CaptureCinematicPacket {
                entity_id: cap.target_id,
                pos,
                target_kind: entry.kind.clone(),
                target_name: entry.name.clone(),
                ball_kind: cap.ball_kind,
                stage: stored_where,
                shakes: 3,
                slot_or_pc: slot_num,
                shiny,
            })),
        );
        let shiny_tag = if shiny { "★ SHINY " } else { "" };
        let dest = if stored_where == 1 {
            format!("Equipo #{slot_num}")
        } else {
            format!("CAJA PC #{slot_num} (Equipo 6/6 lleno)")
        };
        send_toast(
            host,
            player,
            if shiny {
                0xFFFF_D700
            } else if stored_where == 2 {
                0xFF38_BDF8
            } else {
                0xFF4A_DE80
            },
            &format!("¡{shiny_tag}{} CAPTURADO!", entry.name),
            &format!("Nv.{} · {} · -> {}", entry.level, entry.nature.label(), dest),
        );
        sync_player(host, player);
    }
}

// === Deploy / Recall ===
pub fn deploy_or_recall(host: &mut dyn ServerHost, player: PlayerRef, slot: usize, force_deploy: bool) -> Option<EntityRef> {
    let Some(keys) = KEYS.get().copied() else { return None };
    let uuid = player.uuid();

    let existing = {
        let mut st = state().lock().unwrap();
        let found = st
            .active
            .iter()
            .find(|(_, a)| a.owner == uuid && a.slot == slot)
            .map(|(&eid, a)| (eid, a.entity));
        if let Some((eid, ent)) = found {
            if force_deploy {
                return Some(ent);
            }
            st.active.remove(&eid);
            if let Some(party) = st.parties.get_mut(&uuid)
                && let Some(b) = party.get_mut(slot)
            {
                b.active = false;
            }
            Some(ent)
        } else {
            None
        }
    };

    if let Some(ent) = existing {
        let hp_now = LivingRef::new(ent).health(host);
        if let Some(pos) = ent.position(host)
            && let Some(level) = ent.level(host)
        {
            let _ = level.send_particles(
                host,
                &ParticleOptions::simple(keys.p_end_rod),
                None,
                [pos[0], pos[1] + 0.7, pos[2]],
                [0.45, 0.45, 0.45],
                0.06,
                16,
            );
        }
        let _ = player.entity().stop_riding(host);
        let _ = ent.discard(host);
        let snap = {
            let mut st = state().lock().unwrap();
            if let Some(party) = st.parties.get_mut(&uuid) {
                if let Some(b) = party.get_mut(slot)
                    && let Some(h) = hp_now
                {
                    b.hp = h.clamp(1.0, b.max_hp);
                }
                Some(party.clone())
            } else {
                None
            }
        };
        if let Some(s) = snap {
            save_list_disk(host, party_path(uuid), &s);
        }
        let _ = player.play_sound(host, "minecraft:entity.enderman.teleport", SoundSource::Players, 0.7, 1.45);
        let _ = player.action_bar(host, Text::literal("§bCompañero guardado en su Esfera."));
        sync_player(host, player);
        return None;
    }

    // Recall any OTHER currently deployed beast by this owner (1 active at a time per trainer)
    let other_active: Option<(usize, EntityRef)> = {
        let mut st = state().lock().unwrap();
        let found = st
            .active
            .iter()
            .find(|(_, a)| a.owner == uuid)
            .map(|(&eid, a)| (eid, a.slot, a.entity));
        if let Some((eid, oslot, oent)) = found {
            st.active.remove(&eid);
            if let Some(party) = st.parties.get_mut(&uuid)
                && let Some(b) = party.get_mut(oslot)
            {
                b.active = false;
            }
            Some((oslot, oent))
        } else {
            None
        }
    };
    if let Some((oslot, oent)) = other_active {
        let hp_now = LivingRef::new(oent).health(host);
        let _ = player.entity().stop_riding(host);
        let _ = oent.discard(host);
        let mut st = state().lock().unwrap();
        if let Some(party) = st.parties.get_mut(&uuid)
            && let Some(b) = party.get_mut(oslot)
            && let Some(h) = hp_now
        {
            b.hp = h.clamp(1.0, b.max_hp);
        }
    }

    let beast = {
        let mut st = state().lock().unwrap();
        ensure_player_loaded(host, &mut st, uuid);
        st.parties.get(&uuid).and_then(|p| p.get(slot).cloned())
    };
    let Some(beast) = beast else { return None };

    if beast.is_fainted() {
        let _ = player.action_bar(
            host,
            Text::literal("§c¡Debilitado! Cúralo en una Máquina de Curación."),
        );
        return None;
    }

    let p_ent = player.entity();
    let Some(level) = p_ent.level(host) else { return None };
    let p_pos = p_ent.position(host).unwrap_or([0.0; 3]);
    let rot = p_ent.rotation(host).unwrap_or([0.0; 2]);
    let dir = look_direction(rot[0], 0.0);
    let tall = is_tall_species(&beast.kind);
    let spawn_pos = find_safe_deploy_pos(host, level, p_pos, dir, tall);

    if !host.entity_type_exists(&beast.kind) {
        let _ = player.action_bar(host, Text::literal("§cEspecie no disponible en este mundo."));
        return None;
    }
    let Some(spawned) = level.spawn_mob(host, &beast.kind, spawn_pos, SpawnReason::Command) else {
        return None;
    };

    // Preserve visual variant NBT!
    if !beast.variant.is_empty() {
        let nbt = build_variant_nbt(&beast.variant);
        if !nbt.is_empty() {
            let _ = spawned.merge_nbt(host, nbt);
        }
    }

    let buffs = compute_trainer_buffs(host, player);
    let mob = MobRef::new(spawned);
    let living = LivingRef::new(spawned);
    let _ = mob.set_persistence_required(host);
    // CRITICAL: Pause vanilla hostile/neutral AI on ALL captured beasts (dragons, monsters & vanilla animals!)
    // so they NEVER target or attack their owner or allied players — our custom AI steers them 100% safely!
    let _ = mob.set_target(host, None);
    let _ = mob.set_brain_target(host, None);
    let _ = mob.set_ai_paused(host, true);
    let _ = mob.set_no_ai(host, false);

    // Apply real level-scaled max health & Alpha/Evolved/Legendary physical scale!
    let eff_max_hp = (beast.max_hp * buffs.hp_mult).clamp(8.0, 600.0);
    let _ = living.set_attribute_base(host, "minecraft:max_health", f64::from(eff_max_hp));
    let mut scale_val: f64 = match beast.rank() {
        2 => 1.30,
        1 => 1.15,
        _ => 1.0,
    };
    if beast.evolved {
        scale_val = (scale_val * 1.15).min(1.48);
    }
    let _ = living.set_attribute_base(host, "minecraft:scale", scale_val);
    let scaled_hp = (beast.hp * buffs.hp_mult).clamp(1.0, eff_max_hp);
    let _ = living.set_health(host, scaled_hp);

    // Custom nameplate (kept concise since our 3D floating health bar shows full details!)
    let star = if beast.shiny { "§6★ " } else { "" };
    let rk = beast.rank_badge();
    let label = if rk.is_empty() {
        format!("{star}§b{} §7Nv.{}", beast.name, beast.level)
    } else {
        format!("{star}§d[{rk}] §b{} §7Nv.{}", beast.name, beast.level)
    };
    let _ = spawned.set_custom_name(host, Some(Text::literal(label)));
    let _ = spawned.set_custom_name_visible(host, false);
    if beast.shiny {
        let _ = spawned.set_glowing(host, true);
    }

    // Fire resistance on our custom fire/monster beasts so zombies don't burn in sunlight!
    if let Some(fr) = keys.e_fire_res
        && find_species(&beast.kind).is_some_and(|s| s.is_monster)
    {
        let _ = living.add_effect(host, &ActiveEffect::new(fr, 200000, 0, true, false, false));
    }

    let _ = level.send_particles(
        host,
        &ParticleOptions::simple(if beast.shiny { keys.p_happy } else { keys.p_end_rod }),
        None,
        [spawn_pos[0], spawn_pos[1] + 0.9, spawn_pos[2]],
        [0.55, 0.55, 0.55],
        0.09,
        22,
    );
    let _ = player.play_sound(
        host,
        "minecraft:entity.experience_orb.pickup",
        SoundSource::Players,
        0.9,
        1.35,
    );

    {
        let mut st = state().lock().unwrap();
        if let Some(party) = st.parties.get_mut(&uuid)
            && let Some(b) = party.get_mut(slot)
        {
            b.active = true;
        }
        st.active.insert(
            spawned.id(),
            ActiveBeast {
                owner: uuid,
                slot,
                entity: spawned,
                forced_target: None,
                attack_cd: 0,
                special_ready_tick: 0,
                mounted: false,
            },
        );
    }
    sync_player(host, player);
    Some(spawned)
}

// === Special Abilities (20 unique abilities — 4-move kits per species!) ===
fn trigger_special_ability(
    host: &mut dyn ServerHost,
    player: PlayerRef,
    slot: usize,
    ability_idx: usize,
) {
    let Some(keys) = KEYS.get().copied() else { return };
    let uuid = player.uuid();
    let buffs = compute_trainer_buffs(host, player);

    let (ent_id, ent, beast, now, ready) = {
        let st = state().lock().unwrap();
        let now = st.tick;
        let found = st
            .active
            .iter()
            .find(|(_, a)| a.owner == uuid && a.slot == slot)
            .map(|(&id, a)| (id, a.entity, a.special_ready_tick));
        let Some((id, ent, ready_t)) = found else {
            let _ = player.action_bar(host, Text::literal("§eSaca a tu compañero primero con [G]."));
            return;
        };
        let Some(b) = st.parties.get(&uuid).and_then(|p| p.get(slot).cloned()) else {
            return;
        };
        (id, ent, b, now, now >= ready_t)
    };

    if !ready {
        let _ = player.action_bar(host, Text::literal("§eHabilidad especial en enfriamiento..."));
        return;
    }

    let Some(level) = ent.level(host) else { return };
    let b_pos = ent.position(host).unwrap_or([0.0; 3]);
    let ability = find_species(&beast.kind)
        .map(|sp| sp.moveset()[ability_idx.min(3)])
        .unwrap_or_else(|| beast.ability());
    let cd_ticks = ((ability.cooldown_ticks() as f32) * buffs.cd_mult).max(40.0) as u64;
    let power = beast.atk * 1.85 * buffs.dmg_mult * buffs.ability_mult * beast.trait_kind.ability_mult()
        * if beast.nature == Nature::Fierce { 1.10 } else { 1.0 };

    // Broadcast high-visibility 3D attack animation (18 ticks!) + dramatic elemental shockwave ring!
    broadcast_attack_anim(host, b_pos, ent_id, ability.anim_kind(), 18);
    let ring_p = match ability.anim_kind() {
        0 => keys.p_crit,
        1 => keys.p_end_rod,
        2 => keys.p_cloud,
        _ => match beast.element() {
            crate::species::Element::Fire => keys.p_flame,
            crate::species::Element::Ice => keys.p_snow,
            crate::species::Element::Shadow => keys.p_witch,
            _ => keys.p_end_rod,
        },
    };
    for step in 0..12 {
        let ang = (step as f64) * (std::f64::consts::TAU / 12.0);
        let rx = b_pos[0] + ang.cos() * 2.4;
        let rz = b_pos[2] + ang.sin() * 2.4;
        let _ = level.send_particles(host, &ParticleOptions::simple(ring_p), None, [rx, b_pos[1] + 0.9, rz], [0.15, 0.45, 0.15], 0.08, 4);
    }

    // Set cooldown immediately
    {
        let mut st = state().lock().unwrap();
        if let Some(a) = st.active.get_mut(&ent_id) {
            a.special_ready_tick = now + cd_ticks;
        }
    }

    // Collect hostile / duel targets in 9-block AoE
    let duel_opp = {
        let st = state().lock().unwrap();
        st.active_duels
            .iter()
            .find(|d| d.p1 == uuid || d.p2 == uuid)
            .map(|d| if d.p1 == uuid { d.p2 } else { d.p1 })
    };
    let active_owners: HashMap<u32, u128> = {
        let st = state().lock().unwrap();
        st.active.iter().map(|(&id, a)| (id, a.owner)).collect()
    };

    let min = [b_pos[0] - 9.0, b_pos[1] - 4.0, b_pos[2] - 9.0];
    let max = [b_pos[0] + 9.0, b_pos[1] + 5.0, b_pos[2] + 9.0];
    let mut foes = Vec::new();
    if let Some(nearby) = level.entities_in(host, min, max) {
        for e in nearby {
            if e.id() == ent.id() || e.id() == player.entity().id() {
                continue;
            }
            if !LivingRef::new(e).alive(host).unwrap_or(false) {
                continue;
            }
            if let Some(&own) = active_owners.get(&e.id()) {
                if duel_opp == Some(own) {
                    foes.push(e);
                }
                continue;
            }
            if let Some(k) = e.kind(host)
                && is_hostile_mob(&k.id(host))
            {
                foes.push(e);
            }
        }
    }

    let p_ent = player.entity();
    let owner_liv = LivingRef::new(p_ent);
    let beast_liv = LivingRef::new(ent);
    let elem = beast.element();

    match ability {
        SpecialAbility::ZenHeal => {
            // Heals owner, nearby co-op allies, and the beast itself!
            let heal_amt = 6.0 + f32::from(beast.level) * 0.25;
            let _ = owner_liv.heal(host, heal_amt);
            let _ = beast_liv.heal(host, heal_amt);
            for ally in host.players().server_players() {
                if ally.uuid() != uuid
                    && let Some(ap) = ally.entity().position(host)
                    && dist_sq(ap, b_pos) <= 100.0
                {
                    let _ = LivingRef::new(ally.entity()).heal(host, heal_amt);
                }
            }
            let _ = level.send_particles(host, &ParticleOptions::simple(keys.p_heart), None, [b_pos[0], b_pos[1] + 1.0, b_pos[2]], [2.2, 0.8, 2.2], 0.08, 30);
            let _ = level.play_sound(host, "minecraft:block.beacon.power_select", b_pos, SoundSource::Players, 0.9, 1.4);
        }
        SpecialAbility::AegisShell => {
            if let Some(res) = keys.e_resistance {
                let eff = ActiveEffect::new(res, 160, 1, false, true, true);
                let _ = owner_liv.add_effect(host, &eff);
                let _ = beast_liv.add_effect(host, &eff);
            }
            let _ = level.send_particles(host, &ParticleOptions::simple(keys.p_end_rod), None, [b_pos[0], b_pos[1] + 1.0, b_pos[2]], [1.5, 1.0, 1.5], 0.1, 28);
            let _ = level.play_sound(host, "minecraft:item.shield.block", b_pos, SoundSource::Players, 1.0, 1.1);
        }
        SpecialAbility::RoyalRoar => {
            if let Some(str_eff) = keys.e_strength {
                let eff = ActiveEffect::new(str_eff, 160, 0, false, true, true);
                let _ = owner_liv.add_effect(host, &eff);
                let _ = beast_liv.add_effect(host, &eff);
            }
            for f in &foes {
                let mult = elem.multiplier_against(f.kind(host).map_or(crate::species::Element::Shadow, |k| element_of(&k.id(host))));
                let _ = f.hurt(host, "minecraft:mob_attack", power * 0.85 * mult, Some(ent), Some(p_ent));
                if let Some(fp) = f.position(host) {
                    let dx = fp[0] - b_pos[0];
                    let dz = fp[2] - b_pos[2];
                    let len = (dx * dx + dz * dz).sqrt().max(0.1);
                    let _ = f.set_velocity(host, [dx / len * 1.1, 0.45, dz / len * 1.1]);
                }
            }
            let _ = level.send_particles(host, &ParticleOptions::simple(keys.p_cloud), None, [b_pos[0], b_pos[1] + 1.0, b_pos[2]], [2.5, 0.8, 2.5], 0.15, 32);
            let _ = level.play_sound(host, "minecraft:entity.ravager.roar", b_pos, SoundSource::Players, 0.9, 1.2);
        }
        _ => {
            let (particle, sound, debuff) = match ability {
                SpecialAbility::FeralBite => (keys.p_crit, "minecraft:entity.wolf.growl", keys.e_slowness),
                SpecialAbility::SeismicSlam => (keys.p_cloud, "minecraft:entity.generic.explode", keys.e_slowness),
                SpecialAbility::VenomSwarm => (keys.p_witch, "minecraft:entity.bee.sting", keys.e_poison),
                SpecialAbility::FrostNova => (keys.p_snow, "minecraft:block.glass.break", keys.e_slowness),
                SpecialAbility::TidalSurge => (keys.p_end_rod, "minecraft:entity.dolphin.splash", keys.e_slowness),
                SpecialAbility::SkyDive => (keys.p_cloud, "minecraft:entity.phantom.swoop", None),
                SpecialAbility::ShadowBlink => (keys.p_witch, "minecraft:entity.enderman.teleport", keys.e_blindness),
                SpecialAbility::MagmaBreath => (keys.p_flame, "minecraft:entity.blaze.shoot", None),
                SpecialAbility::StormBolt => (keys.p_end_rod, "minecraft:entity.lightning_bolt.thunder", keys.e_slowness),
                _ => (keys.p_crit, "minecraft:entity.player.attack.strong", None),
            };
            let _ = level.play_sound(host, sound, b_pos, SoundSource::Players, 0.95, 1.15);
            let _ = level.send_particles(host, &ParticleOptions::simple(particle), None, [b_pos[0], b_pos[1] + 1.0, b_pos[2]], [2.8, 1.0, 2.8], 0.14, 34);

            let mut any_super = false;
            for f in &foes {
                let def_el = f
                    .kind(host)
                    .map_or(crate::species::Element::Shadow, |k| element_of(&k.id(host)));
                let mult = elem.multiplier_against(def_el);
                if mult > 1.2 {
                    any_super = true;
                }
                let _ = f.hurt(host, "minecraft:mob_attack", power * mult, Some(ent), Some(p_ent));
                if let Some(d_key) = debuff {
                    let _ = LivingRef::new(*f).add_effect(host, &ActiveEffect::new(d_key, 100, 1, false, true, true));
                }
                if ability == SpecialAbility::SeismicSlam
                    && let Some(fp) = f.position(host)
                {
                    let dx = fp[0] - b_pos[0];
                    let dz = fp[2] - b_pos[2];
                    let len = (dx * dx + dz * dz).sqrt().max(0.1);
                    let _ = f.set_velocity(host, [dx / len * 0.9, 0.55, dz / len * 0.9]);
                }
            }
            if any_super {
                send_toast(host, player, 0xFFFF_D93D, "¡SÚPER EFECTIVO! (×1.5)", ability.name());
            }
            // Inflict combat status effect on hit foes
            if let Some((status_kind, chance)) = ability.status_effect() {
                for &f in &foes {
                    let roll = {
                        let mut st = state().lock().unwrap();
                        rand_f32(&mut st)
                    };
                    if roll <= chance {
                        apply_combat_status(host, f, status_kind, 100);
                    }
                }
            }
        }
    }

    send_toast(
        host,
        player,
        elem.color(),
        &format!("✦ {} usó {}!", beast.name, ability.name()),
        elem.label(),
    );
    sync_player(host, player);
}

// === Mounting & Flight Steering (100% Player Control: No AI wandering, always faces aim!) ===
fn toggle_mount(host: &mut dyn ServerHost, player: PlayerRef, slot: usize) {
    let uuid = player.uuid();
    let p_ent = player.entity();

    // If currently riding one of our beasts, dismount cleanly and restore AI!
    if let Some(veh) = p_ent.vehicle(host) {
        let was_ours = {
            let mut st = state().lock().unwrap();
            if let Some(a) = st.active.get_mut(&veh.id()) {
                a.mounted = false;
                true
            } else {
                false
            }
        };
        let _ = p_ent.stop_riding(host);
        if was_ours {
            let m = MobRef::new(veh);
            // Keep vanilla AI paused after dismount so dragons/monsters never attack owner!
            let _ = m.set_target(host, None);
            let _ = m.set_brain_target(host, None);
            let _ = m.set_ai_paused(host, true);
            let _ = m.set_no_ai(host, false);
            let _ = veh.set_no_gravity(host, false);
            let _ = player.action_bar(host, Text::literal("§bTe bajaste de tu compañero."));
            sync_player(host, player);
            return;
        }
    }

    // Require an equipped Mount Saddle to ride — if unsaddled, open the PokeBeast Interface directly!
    let is_saddled = {
        let mut st = state().lock().unwrap();
        ensure_player_loaded(host, &mut st, uuid);
        st.parties
            .get(&uuid)
            .and_then(|p| p.get(slot))
            .is_some_and(|b| b.saddled)
    };
    if !is_saddled {
        send_toast(
            host,
            player,
            0xFFFA_CC15,
            "🐴 Sin Silla de Montura",
            "Equipa una Silla en la Interfaz del PokeBeast para montarlo",
        );
        sync_player(host, player);
        let _ = player.send_payload(
            host,
            &PayloadId(PAYLOAD_S2C.into()),
            PayloadBytes(vec![S2C_OPEN_BEAST_UI, slot as u8]),
        );
        return;
    }

    // Ensure beast is deployed first
    let active_ent = {
        let st = state().lock().unwrap();
        st.active
            .values()
            .find(|a| a.owner == uuid && a.slot == slot)
            .map(|a| a.entity)
    };
    let ent = match active_ent {
        Some(e) => e,
        None => match deploy_or_recall(host, player, slot, true) {
            Some(e) => e,
            None => return,
        },
    };

    if p_ent.start_riding(host, ent, true) {
        // Pause AI brain/goals while keeping full physics running (`set_ai_paused`, NEVER `set_no_ai` which freezes velocity!)
        let mob = MobRef::new(ent);
        let _ = mob.stop(host);
        let _ = mob.set_target(host, None);
        let _ = mob.set_brain_target(host, None);
        let _ = mob.set_no_ai(host, false);
        let _ = mob.set_ai_paused(host, true);
        if let Some(rot) = p_ent.rotation(host) {
            let _ = ent.set_rotation(host, rot[0], rot[1].clamp(-40.0, 40.0));
            let _ = ent.set_head_yaw(host, rot[0]);
        }

        let mount_kind = {
            let mut st = state().lock().unwrap();
            if let Some(a) = st.active.get_mut(&ent.id()) {
                a.mounted = true;
            }
            st.parties
                .get(&uuid)
                .and_then(|p| p.get(slot))
                .map_or(MountKind::Ground, BeastEntry::mount_kind)
        };
        send_sound_hint(host, player, "poke_beasts:fx.smash_deploy", 0.75, 1.15);
        if mount_kind == MountKind::Flying {
            let _ = ent.set_no_gravity(host, true);
            let _ = player.action_bar(
                host,
                Text::literal("§b✈ Vuelo Total: WASD + mira arriba/abajo · [ESPACIO] subir · [CTRL] turbo · [M/SHIFT] bajar"),
            );
        } else if mount_kind == MountKind::Aquatic {
            let _ = player.action_bar(
                host,
                Text::literal("§3🌊 Montura Acuática: WASD + mira para bucear · [ESPACIO] subir · [CTRL] turbo · [M/SHIFT] bajar"),
            );
        } else {
            let _ = player.action_bar(
                host,
                Text::literal("§a⚡ Montura Terrestre: WASD dirigir · [ESPACIO] saltar · [CTRL] turbo · [M/SHIFT] bajar"),
            );
        }
        sync_player(host, player);
    }
}

fn handle_mount_input(host: &mut dyn ServerHost, player: PlayerRef, flags: u8, yaw: f32, pitch: f32) {
    let uuid = player.uuid();
    let p_ent = player.entity();
    let Some(veh) = p_ent.vehicle(host) else {
        return;
    };

    let (mount_kind, nat_spd, beast_kind) = {
        let st = state().lock().unwrap();
        let Some(a) = st.active.get(&veh.id()) else { return };
        if a.owner != uuid {
            return;
        }
        let b = st.parties.get(&uuid).and_then(|p| p.get(a.slot));
        (
            b.map_or(MountKind::Ground, BeastEntry::mount_kind),
            b.map_or(1.0, |x| x.nature.speed_mult() * x.trait_kind.speed_mult()),
            b.map_or_else(String::new, |x| x.kind.clone()),
        )
    };

    // Keep AI brain paused while physics runs, forcing body & head to ALWAYS match rider aim!
    let mob = MobRef::new(veh);
    let _ = mob.set_no_ai(host, false);
    let _ = mob.set_ai_paused(host, true);
    let clamped_pitch = pitch.clamp(-48.0, 48.0);
    let _ = veh.set_rotation(host, yaw, clamped_pitch);
    let _ = veh.set_head_yaw(host, yaw);

    let cur_vel = veh.velocity(host).unwrap_or([0.0; 3]);
    let in_water = veh.is_in_water(host).unwrap_or(false);
    let on_ground = veh.on_ground(host).unwrap_or(false);

    // Calibrated thematic mount speeds (capped <= 0.50 blocks/tick so mounts NEVER tunnel into walls!)
    let buffs = compute_trainer_buffs(host, player);
    let sprint_mult = if (flags & MFLAG_SPRINT) != 0 { 1.32 } else { 1.0 };
    let base_spd = mount_base_speed(&beast_kind, mount_kind, in_water);
    let buff_spd = (1.0 + (f64::from(buffs.speed_mult) - 1.0) * 0.35).clamp(1.0, 1.15);
    let nat_clamped = f64::from(nat_spd).clamp(0.95, 1.15);
    let spd = (base_spd * buff_spd * nat_clamped * sprint_mult).clamp(0.14, 0.50);

    let yaw_rad = f64::from(yaw).to_radians();
    let fwd_x = -yaw_rad.sin();
    let fwd_z = yaw_rad.cos();
    let right_x = -fwd_z;
    let right_z = fwd_x;

    let mut mx = 0.0f64;
    let mut mz = 0.0f64;
    if (flags & MFLAG_FWD) != 0 {
        mx += fwd_x;
        mz += fwd_z;
    }
    if (flags & MFLAG_BACK) != 0 {
        mx -= fwd_x * 0.65;
        mz -= fwd_z * 0.65;
    }
    if (flags & MFLAG_LEFT) != 0 {
        mx -= right_x * 0.72;
        mz -= right_z * 0.72;
    }
    if (flags & MFLAG_RIGHT) != 0 {
        mx += right_x * 0.72;
        mz += right_z * 0.72;
    }
    let len = (mx * mx + mz * mz).sqrt();
    if len > 0.01 {
        mx = (mx / len) * spd;
        mz = (mz / len) * spd;
    } else {
        mx = 0.0;
        mz = 0.0;
    }

    // Per-axis solid wall / ceiling / floor collision clamp so mounts + riders NEVER clip into walls!
    let mut auto_step = false;
    let tall = is_tall_species(&beast_kind);
    let head_layers: i32 = if tall { 3 } else { 2 };
    let mut ceiling_blocked = false;
    let mut floor_blocked = false;
    if let Some(vp) = veh.position(host)
        && let Some(vlvl) = veh.level(host)
    {
        let by = vp[1].floor() as i32;
        let bz_cur = vp[2].floor() as i32;
        let bx_cur = vp[0].floor() as i32;

        // Check X movement against walls & rider headroom
        if mx.abs() > 0.001 {
            let probe_x = (vp[0] + mx.signum() * (0.68 + mx.abs())).floor() as i32;
            let foot_solid = is_solid_collision_block(host, vlvl, [probe_x, by, bz_cur]);
            let upper_blocked = (1..=head_layers)
                .any(|dy| is_solid_collision_block(host, vlvl, [probe_x, by + dy, bz_cur]));
            let step_open = !is_solid_collision_block(host, vlvl, [probe_x, by + 1, bz_cur])
                && !is_solid_collision_block(host, vlvl, [probe_x, by + 2, bz_cur]);
            if upper_blocked || (foot_solid && (!on_ground || mount_kind == MountKind::Flying || !step_open)) {
                mx = 0.0;
            } else if foot_solid && on_ground && step_open {
                auto_step = true;
            }
        }

        // Check Z movement against walls & rider headroom
        if mz.abs() > 0.001 {
            let probe_z = (vp[2] + mz.signum() * (0.68 + mz.abs())).floor() as i32;
            let foot_solid = is_solid_collision_block(host, vlvl, [bx_cur, by, probe_z]);
            let upper_blocked = (1..=head_layers)
                .any(|dy| is_solid_collision_block(host, vlvl, [bx_cur, by + dy, probe_z]));
            let step_open = !is_solid_collision_block(host, vlvl, [bx_cur, by + 1, probe_z])
                && !is_solid_collision_block(host, vlvl, [bx_cur, by + 2, probe_z]);
            if upper_blocked || (foot_solid && (!on_ground || mount_kind == MountKind::Flying || !step_open)) {
                mz = 0.0;
            } else if foot_solid && on_ground && step_open {
                auto_step = true;
            }
        }

        // Check diagonal corner when moving diagonally
        if mx.abs() > 0.001 && mz.abs() > 0.001 {
            let px = (vp[0] + mx.signum() * (0.68 + mx.abs())).floor() as i32;
            let pz = (vp[2] + mz.signum() * (0.68 + mz.abs())).floor() as i32;
            if is_solid_collision_block(host, vlvl, [px, by + 1, pz])
                || is_solid_collision_block(host, vlvl, [px, by + 2, pz])
            {
                mx *= 0.25;
                mz *= 0.25;
            }
        }

        ceiling_blocked = is_solid_collision_block(host, vlvl, [bx_cur, by + head_layers, bz_cur]);
        floor_blocked = is_solid_collision_block(host, vlvl, [bx_cur, (vp[1] - 0.28).floor() as i32, bz_cur]);
    }

    let mut vy = match mount_kind {
        MountKind::Flying => {
            let _ = veh.set_no_gravity(host, true);
            if (flags & MFLAG_JUMP) != 0 {
                0.36
            } else if len > 0.01 {
                (-f64::from(pitch).to_radians().sin() * spd * 0.85).clamp(-0.34, 0.36)
            } else {
                0.0
            }
        }
        MountKind::Aquatic if in_water => {
            let _ = veh.set_no_gravity(host, false);
            if (flags & MFLAG_JUMP) != 0 {
                0.30
            } else if len > 0.01 {
                (-f64::from(pitch).to_radians().sin() * spd * 0.80).clamp(-0.30, 0.30)
            } else {
                0.02
            }
        }
        _ => {
            let _ = veh.set_no_gravity(host, false);
            if (flags & MFLAG_JUMP) != 0 && (on_ground || in_water) {
                0.52
            } else if auto_step {
                0.44
            } else if on_ground {
                cur_vel[1].min(0.0)
            } else {
                (cur_vel[1] - 0.08).max(-1.4)
            }
        }
    };
    if ceiling_blocked && vy > 0.0 {
        vy = 0.0;
    }
    if mount_kind == MountKind::Flying && floor_blocked && vy < 0.0 {
        vy = 0.0;
    }

    let _ = veh.set_velocity(host, [mx, vy, mz]);
}

// === Healing Machine (ONLY place beasts can be healed — ONLY main party 1..6!) ===
pub fn on_right_click_healing_machine(host: &mut dyn ServerHost, player: PlayerRef, pos: [i32; 3], dim: &str) {
    let uuid = player.uuid();
    {
        let mut st = state().lock().unwrap();
        ensure_player_loaded(host, &mut st, uuid);
        // Remember block location for particles when heal starts
        st.healing_sessions.insert(
            uuid,
            HealingSession {
                block_pos: pos,
                dimension: dim.to_owned(),
                start_tick: 0, // 0 = opened screen, not started yet
                duration: 60,
            },
        );
    }
    sync_player(host, player);
    let _ = player.send_payload(
        host,
        &PayloadId(PAYLOAD_S2C.into()),
        PayloadBytes(vec![S2C_OPEN_HEAL_MACHINE]),
    );
}

fn start_healing_machine(host: &mut dyn ServerHost, player: PlayerRef) {
    let uuid = player.uuid();
    let now = state().lock().unwrap().tick;
    let ok = {
        let mut st = state().lock().unwrap();
        if let Some(sess) = st.healing_sessions.get_mut(&uuid) {
            if sess.start_tick == 0 {
                sess.start_tick = now.max(1);
                true
            } else {
                false
            }
        } else {
            false
        }
    };
    if ok {
        let _ = player.play_sound(host, "minecraft:block.note_block.bell", SoundSource::Blocks, 0.9, 1.0);
        let _ = player.send_payload(
            host,
            &PayloadId(PAYLOAD_S2C.into()),
            PayloadBytes(vec![S2C_HEAL_PROGRESS, 1]),
        );
    }
}

fn process_healing_machines(host: &mut dyn ServerHost) {
    let Some(keys) = KEYS.get().copied() else { return };
    let now = state().lock().unwrap().tick;
    let active_sessions: Vec<(u128, HealingSession)> = {
        let st = state().lock().unwrap();
        st.healing_sessions
            .iter()
            .filter(|(_, s)| s.start_tick > 0)
            .map(|(&u, s)| (u, s.clone()))
            .collect()
    };

    for (uuid, sess) in active_sessions {
        let Some(player) = host.player(uuid) else { continue };
        let elapsed = now.saturating_sub(sess.start_tick);
        let pct = ((elapsed * 100) / sess.duration).min(100) as u8;

        // Visible glowing vertical light pillar around the Healing Machine for all players!
        if elapsed.is_multiple_of(5)
            && let Some(level) = host.level(&sess.dimension)
        {
            let bx = f64::from(sess.block_pos[0]) + 0.5;
            let by = f64::from(sess.block_pos[1]) + 1.05;
            let bz = f64::from(sess.block_pos[2]) + 0.5;
            for h_step in 0..4 {
                let y = by + f64::from(h_step) * 0.55;
                let _ = level.send_particles(host, &ParticleOptions::simple(keys.p_end_rod), None, [bx, y, bz], [0.22, 0.1, 0.22], 0.02, 2);
            }
        }
        // Play iconic 5-note Pokémon Center rising chime!
        if matches!(elapsed, 10 | 20 | 30 | 42 | 56) {
            let pitch = match elapsed {
                10 => 1.0,
                20 => 1.0,
                30 => 1.12,
                42 => 1.26,
                _ => 1.50,
            };
            let _ = player.play_sound(host, "minecraft:block.note_block.bell", SoundSource::Blocks, 1.0, pitch);
            if let Some(level) = host.level(&sess.dimension) {
                let p = [
                    f64::from(sess.block_pos[0]) + 0.5,
                    f64::from(sess.block_pos[1]) + 1.25,
                    f64::from(sess.block_pos[2]) + 0.5,
                ];
                let _ = level.send_particles(host, &ParticleOptions::simple(keys.p_heart), None, p, [0.4, 0.35, 0.4], 0.05, 8);
                let _ = level.send_particles(host, &ParticleOptions::simple(keys.p_happy), None, p, [0.45, 0.35, 0.45], 0.05, 8);
            }
        }

        if elapsed % 4 == 0 || elapsed >= sess.duration {
            let _ = player.send_payload(
                host,
                &PayloadId(PAYLOAD_S2C.into()),
                PayloadBytes(vec![S2C_HEAL_PROGRESS, pct]),
            );
        }

        if elapsed >= sess.duration {
            // Heal ONLY main party (slots 0..6), NEVER PC Box!
            let (party_snap, deployed_ents) = {
                let mut st = state().lock().unwrap();
                st.healing_sessions.remove(&uuid);
                let party_clone = {
                    let party = st.parties.entry(uuid).or_default();
                    for b in party.iter_mut() {
                        b.hp = b.max_hp;
                    }
                    party.clone()
                };
                let ents: Vec<EntityRef> = st
                    .active
                    .values()
                    .filter(|a| a.owner == uuid)
                    .map(|a| a.entity)
                    .collect();
                (party_clone, ents)
            };
            for ent in deployed_ents {
                let liv = LivingRef::new(ent);
                if let Some(mh) = liv.max_health(host) {
                    let _ = liv.set_health(host, mh);
                }
            }
            save_list_disk(host, party_path(uuid), &party_snap);
            send_toast(
                host,
                player,
                0xFF4A_DE80,
                "💚 ¡EQUIPO PRINCIPAL CURADO AL 100%!",
                "Las bestias en la Caja PC no fueron modificadas.",
            );
            sync_player(host, player);
        }
    }
}

// === C2S Payload Dispatcher ===
pub fn handle_c2s_payload(host: &mut dyn ServerHost, player: PlayerRef, data: &[u8]) {
    let Some(&op) = data.first() else { return };
    let uuid = player.uuid();

    match op {
        OP_REQUEST_SYNC => sync_player(host, player),
        OP_TOGGLE_DEPLOY => {
            if let Some(&slot) = data.get(1) {
                deploy_or_recall(host, player, usize::from(slot), false);
            }
        }
        OP_SET_ORDER => {
            if let (Some(&slot), Some(&ord)) = (data.get(1), data.get(2)) {
                let order = BeastOrder::from_u8(ord);
                let snap = {
                    let mut st = state().lock().unwrap();
                    ensure_player_loaded(host, &mut st, uuid);
                    let snap = {
                        let party = st.parties.entry(uuid).or_default();
                        if let Some(b) = party.get_mut(usize::from(slot)) {
                            b.order = order;
                        }
                        party.clone()
                    };
                    if order == BeastOrder::Stay {
                        for a in st.active.values_mut() {
                            if a.owner == uuid && a.slot == usize::from(slot) {
                                a.forced_target = None;
                            }
                        }
                    }
                    snap
                };
                save_list_disk(host, party_path(uuid), &snap);
                let _ = player.action_bar(host, Text::literal(format!("§bOrden: {}", order.label())));
                sync_player(host, player);
            }
        }
        OP_RELEASE => {
            if let Some(&slot) = data.get(1) {
                let slot = usize::from(slot);
                let (removed_ent, snap) = {
                    let mut st = state().lock().unwrap();
                    let found_eid = st
                        .active
                        .iter()
                        .find(|(_, a)| a.owner == uuid && a.slot == slot)
                        .map(|(&eid, a)| (eid, a.entity));
                    let rem = found_eid.map(|(eid, e)| {
                        st.active.remove(&eid);
                        e
                    });
                    for a in st.active.values_mut() {
                        if a.owner == uuid && a.slot > slot {
                            a.slot -= 1;
                        }
                    }
                    let party = st.parties.entry(uuid).or_default();
                    if slot < party.len() {
                        party.remove(slot);
                    }
                    (rem, party.clone())
                };
                if let Some(ent) = removed_ent {
                    let _ = player.entity().stop_riding(host);
                    let _ = ent.discard(host);
                }
                save_list_disk(host, party_path(uuid), &snap);
                let _ = player.action_bar(host, Text::literal("§eCompañero liberado en la naturaleza."));
                sync_player(host, player);
            }
        }
        OP_ATTACK_LOOK => {
            let slot = data.get(1).copied().map(usize::from).unwrap_or(0);
            let p_ent = player.entity();
            let Some(level) = p_ent.level(host) else { return };
            let eye = p_ent.eye_position(host).unwrap_or([0.0; 3]);
            let rot = p_ent.rotation(host).unwrap_or([0.0; 2]);
            let dir = look_direction(rot[0], rot[1]);
            let to = [eye[0] + dir[0] * 26.0, eye[1] + dir[1] * 26.0, eye[2] + dir[2] * 26.0];
            if let Some(hits) = level.ray_trace_entities(host, eye, to, 1.0, Some(p_ent)) {
                let mut chosen = None;
                let st_ro = state().lock().unwrap();
                for h in hits {
                    if st_ro.active.contains_key(&h.entity.id()) {
                        // Allow targeting rival beast only if in active duel!
                        let own = st_ro.active[&h.entity.id()].owner;
                        let in_duel = st_ro
                            .active_duels
                            .iter()
                            .any(|d| (d.p1 == uuid && d.p2 == own) || (d.p2 == uuid && d.p1 == own));
                        if !in_duel {
                            continue;
                        }
                    }
                    if LivingRef::new(h.entity).alive(host).unwrap_or(false) {
                        chosen = Some(h.entity);
                        break;
                    }
                }
                drop(st_ro);
                if let Some(tgt) = chosen {
                    let mut st = state().lock().unwrap();
                    let mut found = false;
                    for a in st.active.values_mut() {
                        if a.owner == uuid {
                            a.forced_target = Some(tgt);
                            found = true;
                        }
                    }
                    if let Some(party) = st.parties.get_mut(&uuid)
                        && let Some(b) = party.get_mut(slot)
                    {
                        b.order = BeastOrder::Attack;
                    }
                    drop(st);
                    if !found {
                        if let Some(spawned) = deploy_or_recall(host, player, slot, true)
                            && let Some(a) = state().lock().unwrap().active.get_mut(&spawned.id())
                        {
                            a.forced_target = Some(tgt);
                        }
                    }
                    let _ = player.play_sound(host, "minecraft:entity.wolf.growl", SoundSource::Players, 0.85, 1.1);
                    let _ = player.action_bar(host, Text::literal("§c⚔ ¡Orden enviada: ATACAR OBJETIVO!"));
                    sync_player(host, player);
                } else {
                    let _ = player.action_bar(host, Text::literal("§eApunta a un enemigo antes de pulsar [V]."));
                }
            }
        }
        OP_USE_SPECIAL => {
            let slot = data.get(1).copied().map(usize::from).unwrap_or(0);
            let ability_idx = data.get(2).copied().map(usize::from).unwrap_or(0).min(3);
            trigger_special_ability(host, player, slot, ability_idx);
        }
        OP_TOGGLE_MOUNT => {
            let slot = data.get(1).copied().map(usize::from).unwrap_or(0);
            toggle_mount(host, player, slot);
        }
        OP_MOUNT_INPUT => {
            if let Some((flags, yaw, pitch)) = decode_mount_input(data) {
                handle_mount_input(host, player, flags, yaw, pitch);
            }
        }
        OP_MOVE_TO_PC => {
            if let Some(&slot) = data.get(1) {
                let slot = usize::from(slot);
                // Recall if active
                let is_active = state()
                    .lock()
                    .unwrap()
                    .active
                    .values()
                    .any(|a| a.owner == uuid && a.slot == slot);
                if is_active {
                    deploy_or_recall(host, player, slot, false);
                }
                let res = {
                    let mut st = state().lock().unwrap();
                    ensure_player_loaded(host, &mut st, uuid);
                    let pc_len = st.pcs.get(&uuid).map_or(0, Vec::len);
                    let p_len = st.parties.get(&uuid).map_or(0, Vec::len);
                    if slot < p_len && pc_len < MAX_PC {
                        for a in st.active.values_mut() {
                            if a.owner == uuid && a.slot > slot {
                                a.slot -= 1;
                            }
                        }
                        let mut beast = st.parties.get_mut(&uuid).unwrap().remove(slot);
                        beast.active = false;
                        st.pcs.entry(uuid).or_default().push(beast);
                        Some((st.parties[&uuid].clone(), st.pcs[&uuid].clone()))
                    } else {
                        None
                    }
                };
                if let Some((p, pc)) = res {
                    save_list_disk(host, party_path(uuid), &p);
                    save_list_disk(host, pc_path(uuid), &pc);
                    let _ = player.action_bar(host, Text::literal("§bTransferido a la Caja PC."));
                    sync_player(host, player);
                }
            }
        }
        OP_MOVE_FROM_PC => {
            if let Some(&pc_slot) = data.get(1) {
                let pc_slot = usize::from(pc_slot);
                let res = {
                    let mut st = state().lock().unwrap();
                    ensure_player_loaded(host, &mut st, uuid);
                    let pc_len = st.pcs.get(&uuid).map_or(0, Vec::len);
                    let p_len = st.parties.get(&uuid).map_or(0, Vec::len);
                    if pc_slot < pc_len && p_len < MAX_PARTY {
                        let beast = st.pcs.get_mut(&uuid).unwrap().remove(pc_slot);
                        st.parties.entry(uuid).or_default().push(beast);
                        Some((st.parties[&uuid].clone(), st.pcs[&uuid].clone()))
                    } else {
                        None
                    }
                };
                if let Some((p, pc)) = res {
                    save_list_disk(host, party_path(uuid), &p);
                    save_list_disk(host, pc_path(uuid), &pc);
                    let _ = player.action_bar(host, Text::literal("§aMovido a tu Equipo principal."));
                    sync_player(host, player);
                } else {
                    let _ = player.action_bar(host, Text::literal("§eTu equipo ya está lleno (6/6)."));
                }
            }
        }
        OP_SWAP_PARTY => {
            if let (Some(&a), Some(&b)) = (data.get(1), data.get(2)) {
                let (ia, ib) = (usize::from(a), usize::from(b));
                let snap = {
                    let mut st = state().lock().unwrap();
                    let len = st.parties.get(&uuid).map_or(0, Vec::len);
                    if ia < len && ib < len && ia != ib {
                        st.parties.get_mut(&uuid).unwrap().swap(ia, ib);
                        for act in st.active.values_mut() {
                            if act.owner == uuid {
                                if act.slot == ia {
                                    act.slot = ib;
                                } else if act.slot == ib {
                                    act.slot = ia;
                                }
                            }
                        }
                        Some(st.parties[&uuid].clone())
                    } else {
                        None
                    }
                };
                if let Some(s) = snap {
                    save_list_disk(host, party_path(uuid), &s);
                    sync_player(host, player);
                }
            }
        }
        OP_RENAME_BEAST => {
            let mut idx = 1;
            if let Some(&slot_u8) = data.get(idx) {
                idx += 1;
                if let Some(new_name) = get_str(data, &mut idx) {
                    let clean: String = new_name.trim().chars().take(20).collect();
                    if !clean.is_empty() {
                        let slot = usize::from(slot_u8);
                        let (snap, ent_opt, lv, shiny) = {
                            let mut st = state().lock().unwrap();
                            let party = st.parties.entry(uuid).or_default();
                            let mut info = (None, 1u16, false);
                            if let Some(b) = party.get_mut(slot) {
                                b.name = clean.clone();
                                info = (None, b.level, b.shiny);
                            }
                            let snap = party.clone();
                            for a in st.active.values() {
                                if a.owner == uuid && a.slot == slot {
                                    info.0 = Some(a.entity);
                                }
                            }
                            (snap, info.0, info.1, info.2)
                        };
                        if let Some(e) = ent_opt {
                            let star = if shiny { "§6★ " } else { "" };
                            let _ = e.set_custom_name(host, Some(Text::literal(format!("{star}§b{clean} §7Nv.{lv}"))));
                        }
                        save_list_disk(host, party_path(uuid), &snap);
                        let _ = player.action_bar(host, Text::literal(format!("§aApodo cambiado a: {clean}")));
                        sync_player(host, player);
                    }
                }
            }
        }
        OP_HEAL_MACHINE_START => start_healing_machine(host, player),
        OP_PROPOSE_TRADE => {
            if let (Some(&slot), Some(&peer_idx)) = (data.get(1), data.get(2)) {
                let peers: Vec<PlayerRef> = host
                    .players()
                    .server_players()
                    .into_iter()
                    .filter(|p| p.uuid() != uuid)
                    .collect();
                if let Some(&target_p) = peers.get(usize::from(peer_idx)) {
                    let my_name = player.name(host).unwrap_or_else(|| "Entrenador".into());
                    let b_opt = state()
                        .lock()
                        .unwrap()
                        .parties
                        .get(&uuid)
                        .and_then(|p| p.get(usize::from(slot)).cloned());
                    if let Some(b) = b_opt {
                        state().lock().unwrap().pending_trades.insert(
                            target_p.uuid(),
                            TradeOffer {
                                from: uuid,
                                from_name: my_name.clone(),
                                from_slot: usize::from(slot),
                                beast_name: b.name.clone(),
                                beast_level: b.level,
                            },
                        );
                        send_toast(
                            host,
                            target_p,
                            0xFF38_BDF8,
                            &format!("⇄ {} ofrece intercambio!", my_name),
                            &format!("Ofrece {} (Nv.{}) · Abre [R] para aceptar", b.name, b.level),
                        );
                        let _ = player.action_bar(host, Text::literal("§bSolicitud de intercambio enviada."));
                        sync_player(host, target_p);
                    }
                }
            }
        }
        OP_ACCEPT_TRADE => {
            if let Some(&my_slot) = data.get(1) {
                let my_slot = usize::from(my_slot);
                let offer = state().lock().unwrap().pending_trades.remove(&uuid);
                if let Some(off) = offer {
                    // Recall both players' beasts before swapping
                    if let Some(other_p) = host.player(off.from) {
                        deploy_or_recall(host, player, my_slot, false);
                        deploy_or_recall(host, other_p, off.from_slot, false);
                        let done = {
                            let mut st = state().lock().unwrap();
                            ensure_player_loaded(host, &mut st, uuid);
                            ensure_player_loaded(host, &mut st, off.from);
                            let ok1 = st.parties.get(&uuid).is_some_and(|p| my_slot < p.len());
                            let ok2 = st.parties.get(&off.from).is_some_and(|p| off.from_slot < p.len());
                            if ok1 && ok2 {
                                let mut b1 = st.parties.get_mut(&uuid).unwrap().remove(my_slot);
                                let mut b2 = st.parties.get_mut(&off.from).unwrap().remove(off.from_slot);
                                b1.active = false;
                                b2.active = false;
                                st.bestiaries.entry(uuid).or_default().insert(b2.kind.clone());
                                st.bestiaries.entry(off.from).or_default().insert(b1.kind.clone());
                                st.parties.get_mut(&uuid).unwrap().insert(my_slot, b2);
                                st.parties.get_mut(&off.from).unwrap().insert(off.from_slot, b1);
                                Some((
                                    st.parties[&uuid].clone(),
                                    st.parties[&off.from].clone(),
                                    st.bestiaries[&uuid].clone(),
                                    st.bestiaries[&off.from].clone(),
                                ))
                            } else {
                                None
                            }
                        };
                        if let Some((p1, p2, bs1, bs2)) = done {
                            save_list_disk(host, party_path(uuid), &p1);
                            save_list_disk(host, party_path(off.from), &p2);
                            save_bestiary_disk(host, uuid, &bs1);
                            save_bestiary_disk(host, off.from, &bs2);
                            send_toast(host, player, 0xFF4A_DE80, "⇄ ¡INTERCAMBIO COMPLETADO!", "Nuevo compañero en tu equipo");
                            send_toast(host, other_p, 0xFF4A_DE80, "⇄ ¡INTERCAMBIO COMPLETADO!", "Nuevo compañero en tu equipo");
                            sync_player(host, player);
                            sync_player(host, other_p);
                        }
                    }
                }
            }
        }
        OP_DECLINE_TRADE => {
            state().lock().unwrap().pending_trades.remove(&uuid);
            sync_player(host, player);
        }
        OP_CHALLENGE_DUEL => {
            if let Some(&peer_idx) = data.get(1) {
                let peers: Vec<PlayerRef> = host
                    .players()
                    .server_players()
                    .into_iter()
                    .filter(|p| p.uuid() != uuid)
                    .collect();
                if let Some(&target_p) = peers.get(usize::from(peer_idx)) {
                    let my_name = player.name(host).unwrap_or_else(|| "Entrenador".into());
                    state()
                        .lock()
                        .unwrap()
                        .pending_duels
                        .insert(target_p.uuid(), (uuid, my_name.clone()));
                    send_toast(
                        host,
                        target_p,
                        0xFFFF_5C6C,
                        &format!("⚔ {} te reta a un DUELO!", my_name),
                        "Abre [R] para aceptar (amistoso, hasta 1 HP)",
                    );
                    let _ = player.action_bar(host, Text::literal("§eReto de duelo enviado."));
                    sync_player(host, target_p);
                }
            }
        }
        OP_ACCEPT_DUEL => {
            let req = state().lock().unwrap().pending_duels.remove(&uuid);
            if let Some((chal_id, chal_name)) = req
                && let Some(chal_p) = host.player(chal_id)
            {
                let my_name = player.name(host).unwrap_or_else(|| "Entrenador".into());
                // Deploy both players' lead conscious beast automatically!
                let s1 = find_first_conscious_slot(uuid);
                let s2 = find_first_conscious_slot(chal_id);
                if let (Some(sl1), Some(sl2)) = (s1, s2) {
                    let e1 = deploy_or_recall(host, player, sl1, true);
                    let e2 = deploy_or_recall(host, chal_p, sl2, true);
                    if let (Some(ent1), Some(ent2)) = (e1, e2) {
                        let mut st = state().lock().unwrap();
                        st.active_duels.retain(|d| d.p1 != uuid && d.p2 != uuid && d.p1 != chal_id && d.p2 != chal_id);
                        st.active_duels.push(ActiveDuel {
                            p1: chal_id,
                            p2: uuid,
                            p1_name: chal_name.clone(),
                            p2_name: my_name.clone(),
                        });
                        let b1_info = st.parties.get(&chal_id).and_then(|p| p.get(sl2)).cloned();
                        let b2_info = st.parties.get(&uuid).and_then(|p| p.get(sl1)).cloned();
                        if let Some(a1) = st.active.get_mut(&ent1.id()) {
                            a1.forced_target = Some(ent2);
                        }
                        if let Some(a2) = st.active.get_mut(&ent2.id()) {
                            a2.forced_target = Some(ent1);
                        }
                        drop(st);
                        let vs_bytes = encode_vs_banner(&VsBannerPacket {
                            left_player: chal_name.clone(),
                            left_kind: b1_info.as_ref().map_or_else(String::new, |b| b.kind.clone()),
                            left_beast: b1_info.as_ref().map_or_else(|| "Bestia".into(), |b| b.name.clone()),
                            right_player: my_name.clone(),
                            right_kind: b2_info.as_ref().map_or_else(String::new, |b| b.kind.clone()),
                            right_beast: b2_info.as_ref().map_or_else(|| "Bestia".into(), |b| b.name.clone()),
                        });
                        let _ = player.send_payload(host, &PayloadId(PAYLOAD_S2C.into()), PayloadBytes(vs_bytes.clone()));
                        let _ = chal_p.send_payload(host, &PayloadId(PAYLOAD_S2C.into()), PayloadBytes(vs_bytes));
                        send_sound_hint(host, player, "poke_beasts:fx.smash_vs", 0.95, 1.0);
                        send_sound_hint(host, chal_p, "poke_beasts:fx.smash_vs", 0.95, 1.0);
                        sync_player(host, player);
                        sync_player(host, chal_p);
                    }
                } else {
                    let _ = player.action_bar(host, Text::literal("§cAmbos entrenadores necesitan al menos 1 bestia consciente."));
                }
            }
        }
        OP_DECLINE_DUEL => {
            state().lock().unwrap().pending_duels.remove(&uuid);
            sync_player(host, player);
        }
        OP_TAG_SWAP => {
            if let Some(&target_slot) = data.get(1) {
                let target_slot = usize::from(target_slot);
                // Instant Smash Tag-Swap: recall currently active beast & immediately deploy target slot!
                let cur_active = state()
                    .lock()
                    .unwrap()
                    .active
                    .values()
                    .find(|a| a.owner == uuid)
                    .map(|a| a.slot);
                if let Some(cur_sl) = cur_active {
                    if cur_sl != target_slot {
                        deploy_or_recall(host, player, cur_sl, false);
                        if deploy_or_recall(host, player, target_slot, true).is_some() {
                            send_sound_hint(host, player, "poke_beasts:fx.smash_deploy", 0.9, 1.08);
                        }
                    }
                }
            }
        }
        OP_SHOP_BUY => {
            if let Some(&offer_idx) = data.get(1) {
                handle_shop_buy(host, player, usize::from(offer_idx));
            }
        }
        OP_REQUEST_MAP => {
            send_world_map(host, player);
        }
        OP_TOGGLE_SADDLE => {
            let slot = data.get(1).copied().map(usize::from).unwrap_or(0);
            handle_toggle_saddle(host, player, slot);
        }
        _ => {}
    }
}

fn find_first_conscious_slot(uuid: u128) -> Option<usize> {
    let st = state().lock().unwrap();
    st.parties
        .get(&uuid)?
        .iter()
        .position(|b| !b.is_fainted())
}

// === Custom Weapons & Consumables ===
pub fn on_right_click_custom_item(host: &mut dyn ServerHost, player: PlayerRef, item: ItemKey) -> bool {
    let Some(keys) = KEYS.get().copied() else { return false };
    let uuid = player.uuid();

    // Astral Staff: fires an 18-block astral bolt + reduces active beast special CD by 35%!
    if item == keys.astral_staff {
        let p_ent = player.entity();
        let Some(level) = p_ent.level(host) else { return false };
        let eye = p_ent.eye_position(host).unwrap_or([0.0; 3]);
        let rot = p_ent.rotation(host).unwrap_or([0.0; 2]);
        let dir = look_direction(rot[0], rot[1]);
        for step in 1..=14 {
            let d = f64::from(step) * 1.25;
            let pt = [eye[0] + dir[0] * d, eye[1] + dir[1] * d, eye[2] + dir[2] * d];
            let _ = level.send_particles(host, &ParticleOptions::simple(keys.p_witch), None, pt, [0.12, 0.12, 0.12], 0.02, 3);
        }
        let to = [eye[0] + dir[0] * 18.0, eye[1] + dir[1] * 18.0, eye[2] + dir[2] * 18.0];
        if let Some(hits) = level.ray_trace_entities(host, eye, to, 0.9, Some(p_ent)) {
            let active_ids: HashSet<u32> = state().lock().unwrap().active.keys().copied().collect();
            for h in hits {
                if active_ids.contains(&h.entity.id()) {
                    continue;
                }
                if LivingRef::new(h.entity).alive(host).unwrap_or(false) {
                    let _ = h.entity.hurt(host, "minecraft:magic", 7.5, Some(p_ent), Some(p_ent));
                    if let Some(hp) = h.entity.position(host) {
                        let _ = level.send_particles(host, &ParticleOptions::simple(keys.p_end_rod), None, [hp[0], hp[1] + 1.0, hp[2]], [0.5, 0.5, 0.5], 0.1, 16);
                    }
                    break;
                }
            }
        }
        // Refund 35% of active beast's special cooldown!
        {
            let mut st = state().lock().unwrap();
            let now = st.tick;
            for a in st.active.values_mut() {
                if a.owner == uuid && a.special_ready_tick > now {
                    let rem = a.special_ready_tick - now;
                    a.special_ready_tick = now + (rem * 65) / 100;
                }
            }
        }
        let _ = player.play_sound(host, "minecraft:entity.illusioner.cast_spell", SoundSource::Players, 0.8, 1.35);
        sync_player(host, player);
        return true;
    }

    // XP Candy: grants +150 XP to active companion!
    if item == keys.xp_candy {
        let active_slot = state()
            .lock()
            .unwrap()
            .active
            .values()
            .find(|a| a.owner == uuid)
            .map(|a| (a.slot, a.entity));
        if let Some((slot, ent)) = active_slot {
            consume_one_item(host, player, keys.xp_candy);
            award_xp_to_slot(host, player, slot, Some(ent), 150);
            let _ = player.play_sound(host, "minecraft:entity.experience_orb.pickup", SoundSource::Players, 0.9, 1.5);
            return true;
        } else {
            let _ = player.action_bar(host, Text::literal("§eSaca primero a un compañero con [G] para darle el Caramelo de XP."));
            return true;
        }
    }

    // Beast Saddle: if beast already saddled -> mount; otherwise open PokeBeast Interface to equip saddle!
    if item == keys.saddle || item == keys.v_saddle {
        let (slot, saddled) = {
            let mut st = state().lock().unwrap();
            ensure_player_loaded(host, &mut st, uuid);
            let sl = st
                .active
                .values()
                .find(|a| a.owner == uuid)
                .map_or(0, |a| a.slot);
            let sad = st.parties.get(&uuid).and_then(|p| p.get(sl)).is_some_and(|b| b.saddled);
            (sl, sad)
        };
        if saddled {
            toggle_mount(host, player, slot);
        } else {
            sync_player(host, player);
            let _ = player.send_payload(
                host,
                &PayloadId(PAYLOAD_S2C.into()),
                PayloadBytes(vec![S2C_OPEN_BEAST_UI, slot as u8]),
            );
        }
        return true;
    }

    // Affinity Treats (cooked meat/fish/berries/apple): temporary Speed + Strength morale boost (NO HP healing!)
    if is_affinity_treat(&keys, item) {
        let active_ent = state()
            .lock()
            .unwrap()
            .active
            .values()
            .find(|a| a.owner == uuid)
            .map(|a| a.entity);
        if let Some(ent) = active_ent {
            consume_one_item(host, player, item);
            let liv = LivingRef::new(ent);
            if let Some(spd) = keys.e_speed {
                let _ = liv.add_effect(host, &ActiveEffect::new(spd, 400, 0, false, true, true));
            }
            if let Some(str_eff) = keys.e_strength {
                let _ = liv.add_effect(host, &ActiveEffect::new(str_eff, 400, 0, false, true, true));
            }
            if let Some(bp) = ent.position(host)
                && let Some(lvl) = ent.level(host)
            {
                let _ = lvl.send_particles(host, &ParticleOptions::simple(keys.p_heart), None, [bp[0], bp[1] + 1.0, bp[2]], [0.45, 0.4, 0.45], 0.05, 10);
            }
            let _ = player.play_sound(host, "minecraft:entity.generic.eat", SoundSource::Players, 0.85, 1.15);
            let _ = player.action_bar(host, Text::literal("§d♥ ¡Golosina de afinidad! Velocidad y Fuerza +20s (la vida solo se cura en la Máquina)."));
            return true;
        }
    }

    false
}

/// Handles Alpha Blade marking (+25% beast damage) and Tamer Whip False Swipe (never kills wild mobs — leaves at 1 HP!).
pub fn on_attack_entity(host: &mut dyn ServerHost, target_id: u32) -> bool {
    let Some(keys) = KEYS.get().copied() else { return false };
    let Some(target) = host.entity(target_id) else { return false };
    let t_pos = target.position(host).unwrap_or([0.0; 3]);

    // Find closest player attacking this target
    let attacker = host
        .players()
        .server_players()
        .into_iter()
        .filter_map(|p| {
            let pp = p.entity().position(host)?;
            let d2 = dist_sq(pp, t_pos);
            (d2 <= 49.0).then_some((d2, p))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, p)| p);
    let Some(player) = attacker else { return false };

    let held = LivingRef::new(player.entity()).hand_item(host, Hand::Main);
    let Some(stack) = held else { return false };

    // Tamer Whip: FALSE SWIPE! Always leaves wild catchable mobs at >= 1.0 HP!
    if stack.item() == keys.tamer_whip {
        let liv = LivingRef::new(target);
        if let Some(hp) = liv.health(host) {
            let dmg = 5.0f32.min((hp - 1.0).max(0.0));
            if dmg > 0.05 {
                let _ = liv.set_health(host, (hp - dmg).max(1.0));
            }
            if let Some(level) = target.level(host) {
                let _ = level.send_particles(host, &ParticleOptions::simple(keys.p_crit), None, [t_pos[0], t_pos[1] + 0.9, t_pos[2]], [0.3, 0.3, 0.3], 0.1, 8);
            }
            let _ = player.play_sound(host, "minecraft:entity.fishing_bobber.retrieve", SoundSource::Players, 0.9, 1.3);
            let _ = player.action_bar(host, Text::literal("§eLátigo de Domador (Falsotortazo): debilitado sin matar!"));
            return true; // cancel vanilla hit so it never kills!
        }
    }

    // Alpha Blade: mark enemy so beasts deal +25% bonus damage for 10s!
    if stack.item() == keys.beast_blade {
        let now = state().lock().unwrap().tick;
        let mut st = state().lock().unwrap();
        let entry = st.wild_mobs.entry(target_id).or_insert(WildMobMeta {
            level: 1,
            next_ability_tick: now + 180,
            alert_text: String::new(),
            alert_until: 0,
            marked_until: 0,
            is_boss: false,
        });
        entry.marked_until = now + 200;
        let _ = player.action_bar(host, Text::literal("§b✦ Objetivo marcado por Espada Alfa (+25% daño de Bestias)"));
    }

    false
}

fn award_xp_to_slot(
    host: &mut dyn ServerHost,
    player: PlayerRef,
    slot: usize,
    ent_opt: Option<EntityRef>,
    base_xp: u32,
) {
    let uuid = player.uuid();
    let buffs = compute_trainer_buffs(host, player);
    let cfg = ensure_config_loaded(host);
    let xp = ((base_xp as f32) * buffs.xp_mult * cfg.xp_multiplier).round().max(1.0) as u32;

    let (leveled, evolved_name, new_lv, bname, max_hp, rank, shiny, evolved, snap) = {
        let mut st = state().lock().unwrap();
        let party = st.parties.entry(uuid).or_default();
        if let Some(b) = party.get_mut(slot) {
            let bonus_xp = ((xp as f32) * b.trait_kind.xp_mult()).round().max(1.0) as u32;
            let lv = b.add_xp(bonus_xp);
            let evo = b.check_evolution();
            (lv, evo, b.level, b.name.clone(), b.max_hp, b.rank(), b.shiny, b.evolved, party.clone())
        } else {
            return;
        }
    };
    save_list_disk(host, party_path(uuid), &snap);
    if leveled || evolved_name.is_some() {
        if let Some(ent) = ent_opt {
            let liv = LivingRef::new(ent);
            let eff_max = (max_hp * buffs.hp_mult).clamp(8.0, 600.0);
            let _ = liv.set_attribute_base(host, "minecraft:max_health", f64::from(eff_max));
            if evolved_name.is_some() {
                let _ = liv.set_health(host, eff_max);
            }
            let mut sc: f64 = match rank {
                2 => 1.30,
                1 => 1.15,
                _ => 1.0,
            };
            if evolved {
                sc = (sc * 1.15).min(1.48);
            }
            let _ = liv.set_attribute_base(host, "minecraft:scale", sc);
            let star = if shiny || evolved { "§6★ " } else { "" };
            let _ = ent.set_custom_name(host, Some(Text::literal(format!("{star}§b{bname} §7Nv.{new_lv}"))));
            if evolved_name.is_some()
                && let Some(keys) = KEYS.get().copied()
                && let Some(lvl) = ent.level(host)
                && let Some(ep) = ent.position(host)
            {
                let _ = lvl.send_particles(host, &ParticleOptions::simple(keys.p_end_rod), None, [ep[0], ep[1] + 1.2, ep[2]], [1.2, 1.4, 1.2], 0.14, 48);
                let _ = lvl.send_particles(host, &ParticleOptions::simple(keys.p_happy), None, [ep[0], ep[1] + 1.2, ep[2]], [1.0, 1.0, 1.0], 0.10, 32);
            }
        }
        if let Some(evo) = evolved_name {
            send_sound_hint(host, player, "poke_beasts:fx.capture_success", 1.0, 1.0);
            let _ = player.play_sound(host, "minecraft:ui.toast.challenge_complete", SoundSource::Players, 0.9, 1.1);
            send_toast(
                host,
                player,
                0xFFFF_D700,
                &format!("★ ¡EVOLUCIÓN NIVEL 30! → {evo}"),
                "+30% Vida · +28% Ataque · +Tamaño",
            );
        } else {
            let _ = player.play_sound(host, "minecraft:entity.player.levelup", SoundSource::Players, 0.9, 1.3);
            let subtitle = if new_lv == 20 {
                "¡ASCENDIÓ A RANGO ALFA! (+Tamaño y Stats)"
            } else if new_lv == 35 {
                "¡ASCENDIÓ A RANGO LEGENDARIO!"
            } else {
                "Stats y vida máxima aumentados"
            };
            send_toast(host, player, 0xFFFA_CC15, &format!("★ ¡{bname} subió a Nv.{new_lv}!"), subtitle);
        }
    }
    sync_player(host, player);
}

// === Living Death (Faint Protection + Duel Victory!) ===
pub fn on_living_death(host: &mut dyn ServerHost, entity_id: u32) -> bool {
    let Some(keys) = KEYS.get().copied() else { return false };

    let active_hit = {
        let mut st = state().lock().unwrap();
        st.wild_mobs.remove(&entity_id);
        st.active.remove(&entity_id)
    };

    let Some(act) = active_hit else {
        return false;
    };

    // Faint protection: cancel death, set to 1 HP, recall to ball — must heal at Healing Machine!
    if let Some(pos) = act.entity.position(host)
        && let Some(level) = act.entity.level(host)
    {
        let _ = level.send_particles(host, &ParticleOptions::simple(keys.p_cloud), None, [pos[0], pos[1] + 0.7, pos[2]], [0.5, 0.5, 0.5], 0.08, 22);
    }
    if let Some(owner_p) = host.player(act.owner) {
        let _ = owner_p.entity().stop_riding(host);
    }
    let _ = act.entity.discard(host);

    let (bname, snap, duel_winner) = {
        let mut st = state().lock().unwrap();
        let mut bname = String::from("Tu compañero");
        let party = st.parties.entry(act.owner).or_default();
        if let Some(b) = party.get_mut(act.slot) {
            b.active = false;
            b.hp = 1.0;
            bname = b.name.clone();
        }
        let snap = party.clone();

        // Check if this finished an active friendly 1v1 Duel!
        let mut winner = None;
        if let Some(idx) = st.active_duels.iter().position(|d| d.p1 == act.owner || d.p2 == act.owner) {
            let d = st.active_duels.remove(idx);
            let win_id = if d.p1 == act.owner { d.p2 } else { d.p1 };
            let win_name = if d.p1 == act.owner { d.p2_name } else { d.p1_name };
            winner = Some((win_id, win_name, act.owner));
        }
        (bname, snap, winner)
    };

    save_list_disk(host, party_path(act.owner), &snap);
    if let Some(owner_p) = host.player(act.owner) {
        send_sound_hint(host, owner_p, "poke_beasts:fx.smash_ko", 0.9, 1.0);
        send_toast(
            host,
            owner_p,
            0xFFFF_5C6C,
            &format!("¡{bname} fue debilitado!"),
            "Volvió a su esfera (1 HP) · Cúralo en la Máquina de Curación",
        );
        sync_player(host, owner_p);
    }
    if let Some((win_id, win_name, _)) = duel_winner
        && let Some(wp) = host.player(win_id)
    {
        send_toast(host, wp, 0xFFFF_D700, "★ ¡GANASTE EL DUELO!", &format!("¡Victoria para {win_name}!"));
        sync_player(host, wp);
    }
    true
}

fn find_weapon_hotbar_slot(host: &dyn ServerHost, keys: &ModKeys, player: PlayerRef) -> (Option<usize>, Option<usize>) {
    let mut weapon_slot = None;
    let mut occupied = [false; 9];
    if let Some(slots) = player.inventory_slots(host) {
        for (slot_idx, stack) in slots {
            if slot_idx < 9 {
                let s = slot_idx as usize;
                occupied[s] = true;
                let it = stack.item();
                let id_str = it.id(host);
                let is_weapon = it == keys.beast_blade
                    || it == keys.tamer_whip
                    || it == keys.astral_staff
                    || id_str.ends_with("_sword")
                    || id_str.ends_with("_axe")
                    || id_str == "minecraft:trident"
                    || id_str == "minecraft:mace";
                if is_weapon && weapon_slot.is_none() {
                    weapon_slot = Some(s);
                }
            }
        }
    }
    let empty_slot = occupied.iter().position(|&o| !o);
    (weapon_slot, empty_slot)
}

// === Nightfall Cinematic Trigger (Heroic Companion Mode + Scared / No-Beast Huddle Mode!) ===
fn check_nightfall_cinematic(host: &mut dyn ServerHost, level: LevelRef) {
    let Some(keys) = KEYS.get().copied() else { return };
    let cfg = ensure_config_loaded(host);
    if !cfg.nightfall_cinematic {
        return;
    }
    let Some(day_time) = level.day_time(host) else { return };
    let day = day_time / 24000;
    let time_of_day = day_time % 24000;
    if !(13000..=13600).contains(&time_of_day) {
        return;
    }
    {
        let mut st = state().lock().unwrap();
        if st.last_night_day == day {
            return;
        }
        st.last_night_day = day;
    }

    let players = host.players().server_players();
    if players.is_empty() {
        return;
    }

    // Collect positions of all online players to detect players together (within 24 blocks) for huddle!
    let positions: Vec<(u128, [f64; 3])> = players
        .iter()
        .filter_map(|p| Some((p.uuid(), p.entity().position(host)?)))
        .collect();

    let mut summaries = Vec::new();
    let mut any_has_beast = false;
    let mut any_scared = false;

    for p in &players {
        let uuid = p.uuid();
        let pname = p.name(host).unwrap_or_else(|| "Entrenador".into());
        let p_ent = p.entity();
        let p_pos = p_ent.position(host).unwrap_or([0.0; 3]);

        // Check if another player is nearby (<= 24 blocks) -> huddle together if scared or grouped!
        let nearest_peer = positions
            .iter()
            .filter(|(u, _)| *u != uuid)
            .map(|(_, pos)| (dist_sq(p_pos, *pos), *pos))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .filter(|(d2, _)| *d2 <= 576.0);

        let existing_slot = state()
            .lock()
            .unwrap()
            .active
            .values()
            .find(|a| a.owner == uuid)
            .map(|a| (a.slot, a.entity));
        let deployed = match existing_slot {
            Some((sl, ent)) => Some((sl, ent)),
            None => find_first_conscious_slot(uuid)
                .and_then(|sl| deploy_or_recall(host, *p, sl, true).map(|e| (sl, e))),
        };

        if let Some((sl, ent)) = deployed {
            any_has_beast = true;
            let b = {
                let mut st = state().lock().unwrap();
                if let Some(party) = st.parties.get_mut(&uuid)
                    && let Some(b) = party.get_mut(sl)
                {
                    b.order = BeastOrder::Defend;
                    Some(b.clone())
                } else {
                    None
                }
            };
            if let Some(beast) = b {
                summaries.push(PeerSummary {
                    name: pname,
                    lead_kind: beast.kind,
                    lead_name: beast.name,
                    lead_level: beast.level,
                    lead_shiny: beast.shiny,
                    entity_id: ent.id(),
                    stance: 0,
                    huddled: nearest_peer.is_some(),
                });
            }
        } else {
            // NO conscious beasts available -> SCARED DEFENSIVE MODE!
            // Pull out sword if player has one, otherwise bare fists!
            any_scared = true;
            let (weapon_sl, empty_sl) = find_weapon_hotbar_slot(host, &keys, *p);
            let (stance, stance_lbl) = if let Some(ws) = weapon_sl {
                let _ = p.set_selected_slot(host, ws);
                (1u8, "Espada en mano")
            } else {
                if let Some(es) = empty_sl {
                    let _ = p.set_selected_slot(host, es);
                }
                (2u8, "A puños limpios")
            };

            let huddled = if let Some((d2, peer_pos)) = nearest_peer {
                // Gently step closer together (if > 3 blocks apart) and face outward back-to-back!
                if d2 > 9.0 {
                    let dx = peer_pos[0] - p_pos[0];
                    let dz = peer_pos[2] - p_pos[2];
                    let len = (dx * dx + dz * dz).sqrt().max(0.1);
                    let _ = p.set_velocity(host, [dx / len * 0.42, 0.14, dz / len * 0.42]);
                }
                // Nervous puff particles around huddled scared players!
                let _ = level.send_particles(
                    host,
                    &ParticleOptions::simple(keys.p_cloud),
                    None,
                    [p_pos[0], p_pos[1] + 1.5, p_pos[2]],
                    [0.35, 0.25, 0.35],
                    0.04,
                    8,
                );
                true
            } else {
                let _ = level.send_particles(
                    host,
                    &ParticleOptions::simple(keys.p_cloud),
                    None,
                    [p_pos[0], p_pos[1] + 1.5, p_pos[2]],
                    [0.3, 0.2, 0.3],
                    0.04,
                    6,
                );
                false
            };

            summaries.push(PeerSummary {
                name: pname,
                lead_kind: String::new(),
                lead_name: stance_lbl.to_owned(),
                lead_level: 0,
                lead_shiny: false,
                entity_id: p_ent.id(),
                stance,
                huddled,
            });
        }
    }

    if summaries.is_empty() {
        return;
    }

    let scared_mode = any_scared && !any_has_beast;
    let payload = encode_nightfall(&NightfallPacket {
        duration_ticks: 96, // 4.8 seconds cinematic!
        scared_mode,
        players: summaries,
    });
    for p in players {
        if any_scared {
            send_sound_hint(host, p, "poke_beasts:fx.nightfall_scared", 0.95, 1.0);
        } else {
            send_sound_hint(host, p, "poke_beasts:fx.smash_deploy", 0.90, 0.92);
        }
        let _ = p.send_payload(host, &PayloadId(PAYLOAD_S2C.into()), PayloadBytes(payload.clone()));
    }
}

// === Custom Biome Wildlife & Monster Spawner (works on EXISTING worlds!) ===
pub fn on_custom_spawner_tick(host: &mut dyn ServerHost, dimension: &str, spawn_enemies: bool) {
    let now = state().lock().unwrap().tick;
    {
        let mut st = state().lock().unwrap();
        if now < st.last_spawner_tick + 160 {
            // Every 8 seconds
            return;
        }
        st.last_spawner_tick = now;
    }
    let Some(level) = host.level(dimension) else { return };
    let players = host.players().server_players();
    if players.is_empty() {
        return;
    }
    let day_time = level.day_time(host).unwrap_or(6000);
    let is_night = (day_time % 24000) >= 13000 && (day_time % 24000) <= 23000;

    for p in players {
        let p_ent = p.entity();
        let Some(plvl) = p_ent.level(host) else { continue };
        let Some(p_pos) = p_ent.position(host) else { continue };

        // Density cap: skip if already >= 6 custom PokeBeasts within 48 blocks
        let min = [p_pos[0] - 48.0, p_pos[1] - 20.0, p_pos[2] - 48.0];
        let max = [p_pos[0] + 48.0, p_pos[1] + 24.0, p_pos[2] + 48.0];
        let mut custom_count = 0usize;
        if let Some(ents) = plvl.entities_in(host, min, max) {
            for e in ents {
                if let Some(k) = e.kind(host)
                    && k.id(host).starts_with("poke_beasts:")
                {
                    custom_count += 1;
                }
            }
        }
        if custom_count >= 6 {
            continue;
        }

        let (angle, dist, roll) = {
            let mut st = state().lock().unwrap();
            let a = rand_f32(&mut st) * std::f32::consts::TAU;
            let d = 18.0 + rand_f32(&mut st) * 20.0;
            let r = next_rand(&mut st);
            (f64::from(a), f64::from(d), r)
        };
        let sx = (p_pos[0] + angle.cos() * dist).round() as i32;
        let sz = (p_pos[2] + angle.sin() * dist).round() as i32;
        let sy = p_pos[1].round() as i32;

        // Find a safe air spot above a solid block (or water for Shark)
        let biome = plvl.biome_at(host, [sx, sy, sz]).unwrap_or_default();
        let species_id = pick_biome_custom_creature(dimension, &biome, is_night, spawn_enemies, roll);
        let Some(sid) = species_id else { continue };
        if !host.entity_type_exists(sid) {
            continue;
        }

        let mut spawn_y = None;
        for dy in -6..=8 {
            let y = sy + dy;
            let here = plvl.block_state(host, [sx, y, sz]).map(|s| s.block().id(host));
            let below = plvl.block_state(host, [sx, y - 1, sz]).map(|s| s.block().id(host));
            if sid == "poke_beasts:shark" || sid == "poke_beasts:orca" {
                if here.as_deref() == Some("minecraft:water") {
                    spawn_y = Some(f64::from(y));
                    break;
                }
            } else if matches!(here.as_deref(), Some("minecraft:air" | "minecraft:short_grass" | "minecraft:snow"))
                && !matches!(below.as_deref(), None | Some("minecraft:air" | "minecraft:water" | "minecraft:lava"))
            {
                spawn_y = Some(f64::from(y) + 0.1);
                break;
            }
        }
        if let Some(y) = spawn_y {
            let _ = plvl.spawn_mob(
                host,
                sid,
                [f64::from(sx) + 0.5, y, f64::from(sz) + 0.5],
                SpawnReason::Natural,
            );
        }
    }
}

fn pick_biome_custom_creature(
    dim: &str,
    biome: &str,
    is_night: bool,
    spawn_enemies: bool,
    roll: u64,
) -> Option<&'static str> {
    if dim == "minecraft:the_nether" {
        return Some(if roll % 3 == 0 {
            "poke_beasts:phoenix"
        } else if spawn_enemies {
            "poke_beasts:magma_drake"
        } else {
            "poke_beasts:phoenix"
        });
    }
    if dim == "minecraft:the_end" {
        return spawn_enemies.then_some("poke_beasts:crystal_dragon");
    }
    if is_night && spawn_enemies && roll % 3 == 0 {
        if biome.contains("snow") || biome.contains("ice") || biome.contains("frozen") {
            return Some(if roll % 4 == 0 {
                "poke_beasts:crystal_dragon"
            } else {
                "poke_beasts:frost_golem"
            });
        }
        if biome.contains("peak") || biome.contains("mountain") || biome.contains("hill") || biome.contains("windswept") {
            return Some(if roll % 3 == 0 {
                "poke_beasts:crystal_dragon"
            } else {
                "poke_beasts:storm_griffin"
            });
        }
        return Some(match roll % 6 {
            0 => "poke_beasts:magma_drake",
            1 => "poke_beasts:storm_griffin",
            2 => "poke_beasts:frost_golem",
            3 => "poke_beasts:crystal_dragon",
            _ => "poke_beasts:shadow_stalker",
        });
    }
    if biome.contains("ocean") {
        return Some(if biome.contains("cold") || biome.contains("frozen") || roll % 2 == 0 {
            "poke_beasts:orca"
        } else {
            "poke_beasts:shark"
        });
    }
    if biome.contains("savanna") || biome.contains("badlands") {
        return Some(match roll % 5 {
            0 => "poke_beasts:giraffe",
            1 => "poke_beasts:lion",
            2 => "poke_beasts:elephant",
            3 => "poke_beasts:rhino",
            _ => "poke_beasts:phoenix",
        });
    }
    if biome.contains("jungle") || biome.contains("bamboo") {
        return Some(if roll % 2 == 0 {
            "poke_beasts:gorilla"
        } else {
            "poke_beasts:tiger"
        });
    }
    if biome.contains("swamp") || biome.contains("mangrove") || biome.contains("river") {
        return Some(if roll % 2 == 0 {
            "poke_beasts:crocodile"
        } else {
            "poke_beasts:capybara"
        });
    }
    if biome.contains("snow") || biome.contains("ice") || biome.contains("frozen") {
        return Some(if roll % 2 == 0 {
            "poke_beasts:arctic_fox"
        } else {
            "poke_beasts:penguin"
        });
    }
    if biome.contains("forest") || biome.contains("taiga") || biome.contains("grove") {
        return Some(match roll % 3 {
            0 => "poke_beasts:eagle",
            1 => "poke_beasts:arctic_fox",
            _ => "poke_beasts:forest_bear",
        });
    }
    Some(match roll % 7 {
        0 => "poke_beasts:eagle",
        1 => "poke_beasts:giraffe",
        2 => "poke_beasts:lion",
        3 => "poke_beasts:capybara",
        4 => "poke_beasts:rhino",
        5 => "poke_beasts:gorilla",
        _ => "poke_beasts:forest_bear",
    })
}

// === Main Server Tick: AI, Wild Scaling, Wild Abilities, Hostiles Attacking Beasts, Floating Bars ===
pub fn on_level_tick_post(host: &mut dyn ServerHost, level: LevelRef) {
    let Some(keys) = KEYS.get().copied() else { return };
    let is_overworld = host.level("minecraft:overworld") == Some(level);

    let now = {
        let mut st = state().lock().unwrap();
        if is_overworld {
            st.tick = st.tick.wrapping_add(1);
        }
        st.tick
    };

    process_flying_balls(host, level);

    if is_overworld {
        process_pending_captures(host);
        process_healing_machines(host);
        if now.is_multiple_of(20) {
            check_nightfall_cinematic(host, level);
            process_combat_statuses(host, level, now);
        }
        if now.is_multiple_of(120) {
            process_trainer_camps(host, level, now);
        }
    }

    // Run combat AI, wild scaling & floating bar broadcast every 4 ticks (5Hz)!
    if !now.is_multiple_of(4) {
        return;
    }
    let cfg = ensure_config_loaded(host);

    // 1) Compute average/max beast level of online players for wild monster scaling!
    let online_players = host.players().server_players();
    // Dynamic handheld glow for Astral Staff (steady, low-rate particle so light never jiggles!)
    if now.is_multiple_of(8) {
        for &p in &online_players {
            let p_ent = p.entity();
            if p_ent.level(host) != Some(level) {
                continue;
            }
            let pliv = LivingRef::new(p_ent);
            let holding_staff = pliv.hand_item(host, Hand::Main).is_some_and(|s| s.item() == keys.astral_staff)
                || pliv.hand_item(host, Hand::Off).is_some_and(|s| s.item() == keys.astral_staff);
            if holding_staff
                && let Some(eye) = p_ent.eye_position(host)
                && let Some(rot) = p_ent.rotation(host)
            {
                let dir = look_direction(rot[0], rot[1]);
                let pt = [eye[0] + dir[0] * 0.45, eye[1] - 0.12 + dir[1] * 0.35, eye[2] + dir[2] * 0.45];
                let _ = level.send_particles(host, &ParticleOptions::simple(keys.p_end_rod), None, pt, [0.0, 0.0, 0.0], 0.0, 1);
            }
        }
    }
    let max_party_lv: u16 = {
        let st = state().lock().unwrap();
        online_players
            .iter()
            .filter_map(|p| st.parties.get(&p.uuid()))
            .flat_map(|party| party.iter().map(|b| b.level))
            .max()
            .unwrap_or(1)
    };

    // 2) Active Beasts AI + Sync HP + Alpha Boots Resistance Aura
    let snapshot: Vec<(u32, ActiveBeast, BeastEntry)> = {
        let st = state().lock().unwrap();
        st.active
            .iter()
            .filter_map(|(&eid, act)| {
                let b = st.parties.get(&act.owner)?.get(act.slot)?.clone();
                Some((eid, act.clone(), b))
            })
            .collect()
    };

    let active_ids: HashMap<u32, u128> = snapshot.iter().map(|(id, a, _)| (*id, a.owner)).collect();
    // Laptop-friendly particle throttle: reduce ambient sparkle rate when > 6 active beasts
    let heavy_scene = snapshot.len() > 6;

    for (eid, mut act, beast) in snapshot {
        let Some(b_lvl) = act.entity.level(host) else { continue };
        if b_lvl != level {
            continue;
        }
        let Some(b_pos) = act.entity.position(host) else { continue };
        let Some(owner_p) = host.player(act.owner) else { continue };
        let owner_ent = owner_p.entity();
        let buffs = compute_trainer_buffs(host, owner_p);

        // Alpha Boots passive Resistance Aura!
        if buffs.resistance_aura
            && now.is_multiple_of(40)
            && let Some(res) = keys.e_resistance
        {
            let eff = ActiveEffect::new(res, 60, 0, true, false, false);
            let _ = LivingRef::new(owner_ent).add_effect(host, &eff);
            let _ = LivingRef::new(act.entity).add_effect(host, &eff);
        }

        // Shiny / Alpha / Legendary aura particles!
        let aura_period = if heavy_scene { 24 } else { 12 };
        if (beast.shiny || beast.rank() > 0) && now.is_multiple_of(aura_period) {
            let p_key = if beast.rank() >= 2 {
                keys.p_end_rod
            } else if beast.shiny {
                keys.p_happy
            } else {
                keys.p_witch
            };
            let _ = b_lvl.send_particles(
                host,
                &ParticleOptions::simple(p_key),
                None,
                [b_pos[0], b_pos[1] + 0.9, b_pos[2]],
                [0.4, 0.4, 0.4],
                0.02,
                if heavy_scene { 1 } else { 2 },
            );
        }

        // Sync live HP back to party model
        if let Some(cur_hp) = LivingRef::new(act.entity).health(host) {
            let mut st = state().lock().unwrap();
            if let Some(p) = st.parties.get_mut(&act.owner)
                && let Some(e) = p.get_mut(act.slot)
            {
                e.hp = (cur_hp / buffs.hp_mult).clamp(1.0, e.max_hp);
            }
        }

        // Safety check: if rider dismounted via vanilla Shift, immediately restore AI & gravity!
        if act.mounted {
            let still_riding = owner_ent.vehicle(host).is_some_and(|v| v.id() == eid);
            if still_riding {
                continue;
            }
            act.mounted = false;
            let m = MobRef::new(act.entity);
            let _ = m.set_ai_paused(host, false);
            let _ = m.set_no_ai(host, false);
            let _ = act.entity.set_no_gravity(host, false);
            if let Some(entry) = state().lock().unwrap().active.get_mut(&eid) {
                entry.mounted = false;
            }
            sync_player(host, owner_p);
        }

        let mob = MobRef::new(act.entity);
        if act.attack_cd > 0 {
            act.attack_cd -= 1;
        }

        // Check active duel opponent!
        let duel_opp = {
            let st = state().lock().unwrap();
            st.active_duels
                .iter()
                .find(|d| d.p1 == act.owner || d.p2 == act.owner)
                .map(|d| if d.p1 == act.owner { d.p2 } else { d.p1 })
        };

        // Target selection
        let mut target: Option<EntityRef> = None;
        if let Some(ft) = act.forced_target {
            if LivingRef::new(ft).alive(host).unwrap_or(false)
                && ft.position(host).is_some_and(|tp| dist_sq(b_pos, tp) <= 900.0)
            {
                target = Some(ft);
            } else {
                act.forced_target = None;
            }
        }

        if target.is_none() && beast.order != BeastOrder::Stay {
            let radius = if beast.order == BeastOrder::Attack { 18.0 } else { 12.0 };
            let min = [b_pos[0] - radius, b_pos[1] - 6.0, b_pos[2] - radius];
            let max = [b_pos[0] + radius, b_pos[1] + 8.0, b_pos[2] + radius];
            if let Some(nearby) = b_lvl.entities_in(host, min, max) {
                let mut best: Option<(f64, EntityRef)> = None;
                for e in nearby {
                    if e.id() == eid || e.id() == owner_ent.id() {
                        continue;
                    }
                    if !LivingRef::new(e).alive(host).unwrap_or(false) {
                        continue;
                    }
                    // Co-op ally protection: NEVER target another player or non-duel ally beast!
                    if let Some(&other_owner) = active_ids.get(&e.id()) {
                        if duel_opp != Some(other_owner) {
                            continue;
                        }
                    } else if let Some(k) = e.kind(host) {
                        if !is_hostile_mob(&k.id(host)) {
                            continue;
                        }
                    } else {
                        continue;
                    }
                    if let Some(ep) = e.position(host) {
                        let d2 = dist_sq(b_pos, ep);
                        if best.is_none_or(|(bd, _)| d2 < bd) {
                            best = Some((d2, e));
                        }
                    }
                }
                target = best.map(|(_, e)| e);
            }
        }

        if let Some(tgt) = target
            && let Some(t_pos) = tgt.position(host)
        {
            let d2 = dist_sq(b_pos, t_pos);
            let sp = find_species(&beast.kind);
            let is_ranged = sp.is_some_and(|s| s.is_ranged);
            let reach_sq = if is_ranged { 110.0 } else { 9.5 };
            let move_spd = 0.34 * f64::from(buffs.speed_mult * beast.nature.speed_mult() * beast.trait_kind.speed_mult());

            // Keep vanilla hostile AI paused so captured dragons/monsters NEVER attack owner!
            let _ = mob.set_target(host, None);
            let _ = mob.set_brain_target(host, None);
            let _ = mob.set_ai_paused(host, true);
            if !is_ranged || d2 > 64.0 {
                steer_companion_toward(host, act.entity, b_lvl, b_pos, t_pos, move_spd, beast.mount_kind());
            } else {
                face_companion_toward(host, act.entity, b_pos, t_pos);
            }

            if d2 <= reach_sq && act.attack_cd == 0 {
                let def_el = tgt
                    .kind(host)
                    .map_or(crate::species::Element::Shadow, |k| element_of(&k.id(host)));
                let el_mult = beast.element().multiplier_against(def_el);
                let mark_mult = {
                    let st = state().lock().unwrap();
                    if st.wild_mobs.get(&tgt.id()).is_some_and(|m| now <= m.marked_until) {
                        1.25
                    } else {
                        1.0
                    }
                };
                let dmg = beast.atk * buffs.dmg_mult * el_mult * mark_mult;
                let _ = tgt.hurt(host, "minecraft:mob_attack", dmg, Some(act.entity), Some(owner_ent));
                broadcast_attack_anim(host, b_pos, act.entity.id(), beast.ability().anim_kind(), 14);

                // Visible elemental effectiveness callout + sound cue!
                if el_mult > 1.2 {
                    send_sound_hint(host, owner_p, "poke_beasts:fx.super_effective", 0.75, 1.1);
                    let _ = owner_p.action_bar(host, Text::literal("§6✦ ¡SÚPER EFICAZ! (x1.5)"));
                } else if el_mult < 0.9 {
                    send_sound_hint(host, owner_p, "poke_beasts:fx.not_effective", 0.65, 0.9);
                    let _ = owner_p.action_bar(host, Text::literal("§7● Poco eficaz (x0.75)"));
                }

                if is_ranged {
                    // Draw a visual projectile particle trail from beast to target!
                    for s in 1..=5 {
                        let f = f64::from(s) / 5.0;
                        let pt = [
                            b_pos[0] + (t_pos[0] - b_pos[0]) * f,
                            b_pos[1] + 0.8 + (t_pos[1] - b_pos[1]) * f,
                            b_pos[2] + (t_pos[2] - b_pos[2]) * f,
                        ];
                        let _ = b_lvl.send_particles(host, &ParticleOptions::simple(keys.p_end_rod), None, pt, [0.1, 0.1, 0.1], 0.02, 2);
                    }
                }
                let _ = b_lvl.send_particles(
                    host,
                    &ParticleOptions::simple(keys.p_crit),
                    None,
                    [t_pos[0], t_pos[1] + 0.9, t_pos[2]],
                    [0.35, 0.35, 0.35],
                    0.12,
                    9,
                );
                let _ = b_lvl.play_sound(host, "minecraft:entity.player.attack.strong", t_pos, SoundSource::Neutral, 0.7, 1.15);
                act.attack_cd = 4;

                // XP award on kill (+ Co-op shared XP to nearby allied players!)
                if !LivingRef::new(tgt).alive(host).unwrap_or(true) {
                    let wlv = state().lock().unwrap().wild_mobs.get(&tgt.id()).map_or(1, |m| m.level);
                    let xp_gain = 26 + u32::from(wlv) * 6;
                    award_xp_to_slot(host, owner_p, act.slot, Some(act.entity), xp_gain);
                    // Shared Co-op XP (65%) for nearby online allies!
                    for ally in &online_players {
                        if ally.uuid() != act.owner
                            && let Some(ap) = ally.entity().position(host)
                            && dist_sq(ap, b_pos) <= 400.0
                        {
                            let ally_active = state()
                                .lock()
                                .unwrap()
                                .active
                                .values()
                                .find(|a| a.owner == ally.uuid())
                                .map(|a| (a.slot, a.entity));
                            if let Some((asl, aent)) = ally_active {
                                award_xp_to_slot(host, *ally, asl, Some(aent), (xp_gain * 65) / 100);
                            }
                        }
                    }
                    act.forced_target = None;
                }
            }
        } else if beast.order != BeastOrder::Stay {
            // Keep vanilla AI paused & smoothly steer toward owner (100% owner-safe for all 82 species!)
            let _ = mob.set_target(host, None);
            let _ = mob.set_brain_target(host, None);
            let _ = mob.set_ai_paused(host, true);
            if let Some(op) = owner_ent.position(host) {
                let d2 = dist_sq(b_pos, op);
                if d2 > 625.0 {
                    let safe = find_safe_deploy_pos(host, b_lvl, op, [1.0, 0.0, 0.0], is_tall_species(&beast.kind));
                    let _ = act.entity.teleport_to(host, safe, None);
                } else if d2 > 11.0 {
                    let follow_spd = 0.31 * f64::from(buffs.speed_mult * beast.trait_kind.speed_mult());
                    steer_companion_toward(host, act.entity, b_lvl, b_pos, op, follow_spd, beast.mount_kind());
                } else {
                    face_companion_toward(host, act.entity, b_pos, op);
                }
            }
        } else {
            let _ = mob.set_target(host, None);
            let _ = mob.set_brain_target(host, None);
            let _ = mob.set_ai_paused(host, true);
            let _ = act.entity.set_velocity(host, [0.0, -0.08, 0.0]);
        }

        // Passive Regenerator trait: heals +2 HP every 4 seconds while deployed!
        if beast.trait_kind == BeastTrait::Regenerator && now.is_multiple_of(80) {
            let _ = LivingRef::new(act.entity).heal(host, 2.0);
        }

        if let Some(entry) = state().lock().unwrap().active.get_mut(&eid) {
            entry.forced_target = act.forced_target;
            entry.attack_cd = act.attack_cd;
        }
    }

    // 3) Hostile Mobs: Dynamic Scaling + Actively Attacking Captured Beasts + Wild Monster Special Abilities!
    // 4) Simultaneously build & send `S2C_NEARBY_BARS` for floating 3D health bars!
    let day_time = level.day_time(host).unwrap_or(6000);
    let is_night = (day_time % 24000) >= 13000 && (day_time % 24000) <= 23000;

    for p in &online_players {
        let p_ent = p.entity();
        let Some(p_pos) = p_ent.position(host) else { continue };
        let Some(p_lvl) = p_ent.level(host) else { continue };
        let buffs = compute_trainer_buffs(host, *p);
        let held_ball = LivingRef::new(p_ent)
            .hand_item(host, Hand::Main)
            .and_then(|s| ball_kind_of(&keys, s.item()));

        let min = [p_pos[0] - 26.0, p_pos[1] - 12.0, p_pos[2] - 26.0];
        let max = [p_pos[0] + 26.0, p_pos[1] + 14.0, p_pos[2] + 26.0];
        let Some(nearby) = p_lvl.entities_in(host, min, max) else { continue };

        let mut bars = Vec::new();
        let dense_mobs = nearby.len() > 10;
        for e in nearby {
            let eid = e.id();
            if eid == p_ent.id() {
                continue;
            }
            let liv = LivingRef::new(e);
            if !liv.alive(host).unwrap_or(false) {
                continue;
            }
            let Some(epos) = e.position(host) else { continue };
            let Some(kind_key) = e.kind(host) else { continue };
            let kind_str = kind_key.id(host);
            if kind_str == "minecraft:player" {
                continue;
            }
            let eye_h = e.eye_height(host).unwrap_or(1.4);
            let head_pos = [epos[0], epos[1] + eye_h + 0.45, epos[2]];

            // Is this an active captured beast?
            if let Some(&owner_id) = active_ids.get(&eid) {
                let b_opt = {
                    let st = state().lock().unwrap();
                    st.active
                        .get(&eid)
                        .and_then(|a| st.parties.get(&owner_id)?.get(a.slot).cloned())
                };
                if let Some(b) = b_opt {
                    let cur_hp = liv.health(host).unwrap_or(b.hp);
                    let cur_max = liv.max_health(host).unwrap_or(b.max_hp);
                    let status_mask = state()
                        .lock()
                        .unwrap()
                        .statuses
                        .get(&eid)
                        .map_or(0, |s| s.mask(now))
                        | if b.saddled { 0x80 } else { 0 };
                    bars.push(NearbyBarInfo {
                        entity_id: eid,
                        pos: head_pos,
                        name: b.name.clone(),
                        hp: cur_hp,
                        max_hp: cur_max,
                        level: b.level,
                        relation: if owner_id == p.uuid() {
                            BarRelation::OwnBeast
                        } else {
                            BarRelation::AllyBeast
                        },
                        element: b.element(),
                        shiny: b.shiny,
                        is_rare: false,
                        rank: b.rank(),
                        catch_pct: 0,
                        alert: String::new(),
                        status_mask,
                    });
                }
                continue;
            }

            let hostile = is_hostile_mob(&kind_str);
            let sp_opt = find_species(&kind_str);
            if !hostile && sp_opt.is_none() {
                continue;
            }

            // Dynamic wild monster level scaling + Wandering Wild Alpha Bosses + active beast aggro + wild abilities!
            let mut wild_lv = 1u16;
            let mut alert_str = String::new();
            let mut is_wild_boss = false;
            if hostile {
                let (wlv, fire_ability, alert_now, boss_flag, just_spawned_boss) = {
                    let mut st = state().lock().unwrap();
                    let is_new = !st.wild_mobs.contains_key(&eid);
                    let mut spawned_boss = false;
                    if is_new {
                        let variance = (next_rand(&mut st) % 5) as i32 - 2;
                        let boss_roll = is_night && (next_rand(&mut st) % 25 == 0); // 4% at night -> WILD ALPHA BOSS!
                        let target_lv = if cfg.wild_monster_scaling {
                            let base_lv = (i32::from(max_party_lv) + variance).clamp(1, i32::from(MAX_LEVEL)) as u16;
                            if boss_roll {
                                (base_lv + 5).min(MAX_LEVEL)
                            } else {
                                base_lv
                            }
                        } else if boss_roll {
                            8
                        } else {
                            1
                        };
                        let next_ab = now + 140 + (next_rand(&mut st) % 100);
                        st.wild_mobs.insert(
                            eid,
                            WildMobMeta {
                                level: target_lv,
                                next_ability_tick: next_ab,
                                alert_text: String::new(),
                                alert_until: 0,
                                marked_until: 0,
                                is_boss: boss_roll,
                            },
                        );
                        spawned_boss = boss_roll;
                    }
                    let meta = st.wild_mobs.get_mut(&eid).unwrap();
                    let do_ab = cfg.wild_monster_abilities && now >= meta.next_ability_tick;
                    if do_ab {
                        meta.next_ability_tick = now + if meta.is_boss { 150 } else { 200 };
                    }
                    let al = if now <= meta.alert_until {
                        meta.alert_text.clone()
                    } else {
                        String::new()
                    };
                    (meta.level, do_ab, al, meta.is_boss, spawned_boss)
                };
                wild_lv = wlv;
                alert_str = alert_now;
                is_wild_boss = boss_flag;

                if just_spawned_boss {
                    let _ = liv.set_attribute_base(host, "minecraft:scale", 1.55);
                    let boss_name = sp_opt.map_or("Monstruo", |s| s.name);
                    send_sound_hint(host, *p, "poke_beasts:fx.boss_appear", 0.9, 1.0);
                    send_toast(
                        host,
                        *p,
                        0xFFC0_84FC,
                        &format!("★ ¡JEFE ALFA SALVAJE: {}!", boss_name),
                        &format!("Nv.{wild_lv} · Gran poder y mayor probabilidad Shiny"),
                    );
                }

                // Boss purple-gold aura (throttled when many mobs nearby for laptop performance!)
                if is_wild_boss && now.is_multiple_of(if dense_mobs { 24 } else { 12 }) {
                    let _ = p_lvl.send_particles(
                        host,
                        &ParticleOptions::simple(keys.p_witch),
                        None,
                        [epos[0], epos[1] + 1.2, epos[2]],
                        [0.55, 0.55, 0.55],
                        0.04,
                        if dense_mobs { 2 } else { 4 },
                    );
                }

                // Apply scaled Max HP to wild monsters & bosses!
                if (cfg.wild_monster_scaling && wild_lv > 1) || is_wild_boss {
                    let base = sp_opt.map_or(24.0, |s| s.base_hp);
                    let boss_mult = if is_wild_boss { 1.85 } else { 1.0 };
                    let desired_max = ((base + f32::from(wild_lv.saturating_sub(1)) * 3.2) * boss_mult).min(560.0);
                    let cur_max = liv.max_health(host).unwrap_or(base);
                    if (cur_max - desired_max).abs() > 2.0 {
                        let _ = liv.set_attribute_base(host, "minecraft:max_health", f64::from(desired_max));
                        let _ = liv.set_health(host, desired_max);
                    }
                }

                // Make hostile mobs ACTIVELY target & attack nearby captured beasts (never ignore them!)
                let nearest_beast: Option<(f64, EntityRef)> = snapshot_nearest_beast(host, &active_ids, epos);
                if let Some((bd2, bent)) = nearest_beast
                    && bd2 <= 324.0
                {
                    let hmob = MobRef::new(e);
                    let _ = hmob.set_target(host, Some(LivingRef::new(bent)));
                    let _ = hmob.set_brain_target(host, Some(LivingRef::new(bent)));
                    let _ = hmob.set_aggressive(host, true);
                    if bd2 > 6.5 {
                        if let Some(bp) = bent.position(host) {
                            let _ = hmob.move_to(host, bp, if is_wild_boss { 1.25 } else { 1.15 });
                        }
                    } else if now.is_multiple_of(16) {
                        let boss_dmg = if is_wild_boss { 1.45 } else { 1.0 };
                        let wild_dmg = (4.0 + f32::from(wild_lv) * 0.48) * boss_dmg;
                        let _ = bent.hurt(host, "minecraft:mob_attack", wild_dmg, Some(e), Some(e));
                    }

                    if fire_ability && bd2 <= 144.0 {
                        let ab_name = unleash_wild_monster_ability(
                            host, &keys, p_lvl, e, &kind_str, epos, bent, p_ent, wild_lv,
                        );
                        if let Some(meta) = state().lock().unwrap().wild_mobs.get_mut(&eid) {
                            meta.alert_text = format!("! {ab_name}");
                            meta.alert_until = now + 50;
                        }
                        alert_str = format!("! {ab_name}");
                    }
                }
            }

            let cur_hp = liv.health(host).unwrap_or(20.0);
            let cur_max = liv.max_health(host).unwrap_or(20.0);
            let catch_pct = if let (Some(sp), Some(bk)) = (sp_opt, held_ball) {
                (compute_catch_chance(sp, cur_hp, cur_max, bk, is_night, buffs.catch_bonus) * 100.0).round() as u8
            } else if let Some(sp) = sp_opt
                && buffs.show_catch_pct
            {
                (compute_catch_chance(sp, cur_hp, cur_max, 0, is_night, buffs.catch_bonus) * 100.0).round() as u8
            } else {
                0
            };

            let display_name = sp_opt
                .map(|s| s.name.to_owned())
                .unwrap_or_else(|| kind_str.strip_prefix("minecraft:").unwrap_or(&kind_str).to_owned());

            // Wild (uncaptured) animals & monsters: ONLY show floating HP bar when VERY close (<= 7.5 blocks)!
            if dist_sq(p_pos, epos) > 56.25 {
                continue;
            }
            let status_mask = state()
                .lock()
                .unwrap()
                .statuses
                .get(&eid)
                .map_or(0, |s| s.mask(now));
            bars.push(NearbyBarInfo {
                entity_id: eid,
                pos: head_pos,
                name: display_name,
                hp: cur_hp,
                max_hp: cur_max,
                level: wild_lv,
                relation: if is_wild_boss {
                    BarRelation::WildBoss
                } else if hostile {
                    BarRelation::WildHostile
                } else {
                    BarRelation::WildAnimal
                },
                element: element_of(&kind_str),
                shiny: false,
                is_rare: is_wild_boss || sp_opt.is_some_and(crate::species::SpeciesInfo::is_rare),
                rank: if is_wild_boss { 3 } else { 0 },
                catch_pct,
                alert: alert_str,
                status_mask,
            });
        }

        let _ = p.send_payload(
            host,
            &PayloadId(PAYLOAD_S2C.into()),
            PayloadBytes(encode_nearby_bars(&bars)),
        );
    }
}

fn snapshot_nearest_beast(
    host: &dyn ServerHost,
    active_ids: &HashMap<u32, u128>,
    pos: [f64; 3],
) -> Option<(f64, EntityRef)> {
    let mut best: Option<(f64, EntityRef)> = None;
    for &bid in active_ids.keys() {
        if let Some(bent) = host.entity(bid)
            && LivingRef::new(bent).alive(host).unwrap_or(false)
            && let Some(bp) = bent.position(host)
        {
            let d2 = dist_sq(pos, bp);
            if best.is_none_or(|(bd, _)| d2 < bd) {
                best = Some((d2, bent));
            }
        }
    }
    best
}

fn unleash_wild_monster_ability(
    host: &mut dyn ServerHost,
    keys: &ModKeys,
    level: LevelRef,
    mob: EntityRef,
    kind: &str,
    mpos: [f64; 3],
    beast: EntityRef,
    player_ent: EntityRef,
    wild_lv: u16,
) -> &'static str {
    let dmg = 4.5 + f32::from(wild_lv) * 0.45;
    let (name, particle, sound, debuff) = match kind {
        "poke_beasts:shadow_stalker" | "minecraft:enderman" | "minecraft:wither_skeleton" => {
            ("Paso Sombrío", keys.p_witch, "minecraft:entity.enderman.teleport", keys.e_blindness)
        }
        "poke_beasts:magma_drake" | "minecraft:blaze" | "minecraft:ghast" | "minecraft:magma_cube" => {
            ("Anillo de Magma", keys.p_flame, "minecraft:entity.blaze.shoot", None)
        }
        "poke_beasts:frost_golem" | "minecraft:stray" => {
            ("Tormenta Glacial", keys.p_snow, "minecraft:block.glass.break", keys.e_slowness)
        }
        "poke_beasts:storm_griffin" | "minecraft:creeper" => {
            ("Pulso Eléctrico", keys.p_end_rod, "minecraft:entity.lightning_bolt.impact", keys.e_slowness)
        }
        "minecraft:spider" | "minecraft:cave_spider" | "minecraft:witch" | "minecraft:bogged" => {
            ("Telaraña Tóxica", keys.p_witch, "minecraft:entity.spider.ambient", keys.e_poison)
        }
        "minecraft:skeleton" | "minecraft:pillager" => {
            ("Salva Múltiple", keys.p_crit, "minecraft:entity.arrow.shoot", keys.e_slowness)
        }
        _ => ("Embestida Salvaje", keys.p_crit, "minecraft:entity.zombie.attack_iron_door", keys.e_slowness),
    };

    let _ = level.send_particles(
        host,
        &ParticleOptions::simple(particle),
        None,
        [mpos[0], mpos[1] + 1.0, mpos[2]],
        [1.8, 0.8, 1.8],
        0.12,
        24,
    );
    let _ = level.play_sound(host, sound, mpos, SoundSource::Hostile, 0.85, 1.0);

    // Hit the beast (and knock back slightly)
    let _ = beast.hurt(host, "minecraft:mob_attack", dmg, Some(mob), Some(mob));
    if let Some(d_key) = debuff {
        let _ = LivingRef::new(beast).add_effect(host, &ActiveEffect::new(d_key, 70, 0, false, true, true));
    }
    if let Some(pp) = player_ent.position(host)
        && dist_sq(pp, mpos) <= 36.0
    {
        let _ = player_ent.hurt(host, "minecraft:mob_attack", dmg * 0.55, Some(mob), Some(mob));
    }
    name
}

// =========================================================================
// v3.3.0: 3D Attack Anim Broadcast, Combat Statuses, Shop & Trainer Camps
// =========================================================================

pub fn broadcast_attack_anim(
    host: &mut dyn ServerHost,
    pos: [f64; 3],
    entity_id: u32,
    anim_kind: u8,
    duration_ticks: u8,
) {
    let payload = encode_attack_anim(&AttackAnimPacket {
        entity_id,
        anim_kind,
        duration_ticks,
    });
    for p in host.players().server_players() {
        if let Some(pp) = p.entity().position(host)
            && dist_sq(pp, pos) <= 48.0 * 48.0
        {
            let _ = p.send_payload(host, &PayloadId(PAYLOAD_S2C.into()), PayloadBytes(payload.clone()));
        }
    }
}

pub fn apply_combat_status(
    host: &mut dyn ServerHost,
    target: EntityRef,
    kind: StatusKind,
    duration_ticks: u64,
) {
    let eid = target.id();
    let now = state().lock().unwrap().tick;
    let until = now + duration_ticks;
    {
        let mut st = state().lock().unwrap();
        let entry = st.statuses.entry(eid).or_default();
        match kind {
            StatusKind::Burn => entry.burn_until = entry.burn_until.max(until),
            StatusKind::Freeze => entry.freeze_until = entry.freeze_until.max(until),
            StatusKind::Paralyze => entry.paralyze_until = entry.paralyze_until.max(until),
            StatusKind::Bleed => entry.bleed_until = entry.bleed_until.max(until),
        }
    }
    if let Some(keys) = KEYS.get().copied() {
        let liv = LivingRef::new(target);
        match kind {
            StatusKind::Freeze => {
                if let Some(slow) = keys.e_slowness {
                    let _ = liv.add_effect(host, &ActiveEffect::new(slow, duration_ticks as i32, 3, false, true, true));
                }
            }
            StatusKind::Paralyze => {
                if let Some(slow) = keys.e_slowness {
                    let _ = liv.add_effect(host, &ActiveEffect::new(slow, duration_ticks as i32, 2, false, true, true));
                }
            }
            _ => {}
        }
    }
}

fn process_combat_statuses(host: &mut dyn ServerHost, level: LevelRef, now: u64) {
    let Some(keys) = KEYS.get().copied() else { return };
    let active_list: Vec<(u32, u8)> = {
        let mut st = state().lock().unwrap();
        st.statuses.retain(|_, s| s.mask(now) != 0);
        st.statuses.iter().map(|(&id, s)| (id, s.mask(now))).collect()
    };

    for (eid, mask) in active_list {
        let Some(ent) = host.entity(eid) else {
            state().lock().unwrap().statuses.remove(&eid);
            continue;
        };
        if !LivingRef::new(ent).alive(host).unwrap_or(false) {
            state().lock().unwrap().statuses.remove(&eid);
            continue;
        }
        let pos = ent.position(host).unwrap_or([0.0; 3]);
        if (mask & StatusKind::Burn.bit()) != 0 {
            let _ = ent.hurt(host, "minecraft:on_fire", 2.0, None, None);
            let _ = level.send_particles(host, &ParticleOptions::simple(keys.p_flame), None, [pos[0], pos[1] + 0.9, pos[2]], [0.35, 0.35, 0.35], 0.04, 6);
        }
        if (mask & StatusKind::Bleed.bit()) != 0 {
            let _ = ent.hurt(host, "minecraft:mob_attack", 2.5, None, None);
            let _ = level.send_particles(host, &ParticleOptions::simple(keys.p_crit), None, [pos[0], pos[1] + 0.9, pos[2]], [0.35, 0.35, 0.35], 0.08, 6);
        }
        if (mask & StatusKind::Freeze.bit()) != 0 {
            let _ = level.send_particles(host, &ParticleOptions::simple(keys.p_snow), None, [pos[0], pos[1] + 1.0, pos[2]], [0.4, 0.4, 0.4], 0.02, 6);
        }
        if (mask & StatusKind::Paralyze.bit()) != 0 {
            let _ = ent.set_velocity(host, [0.0, -0.08, 0.0]);
            let _ = level.send_particles(host, &ParticleOptions::simple(keys.p_end_rod), None, [pos[0], pos[1] + 1.0, pos[2]], [0.35, 0.4, 0.35], 0.05, 5);
        }
    }
}

// === Camp Merchant Shop Catalog ===
#[derive(Clone, Copy)]
pub struct ShopOffer {
    pub name: &'static str,
    pub cost_label: &'static str,
    pub cost_count: u32,
    pub give_count: u32,
    pub is_sell: bool,
    pub item_id: &'static str,
}

pub const SHOP_OFFERS: [ShopOffer; 12] = [
    ShopOffer { name: "Esfera de Captura x4", cost_label: "2 Esmeraldas", cost_count: 2, give_count: 4, is_sell: false, item_id: "poke_beasts:capture_ball" },
    ShopOffer { name: "Súper Esfera x3", cost_label: "4 Esmeraldas", cost_count: 4, give_count: 3, is_sell: false, item_id: "poke_beasts:great_ball" },
    ShopOffer { name: "Esfera Oscura x3", cost_label: "5 Esmeraldas", cost_count: 5, give_count: 3, is_sell: false, item_id: "poke_beasts:dark_ball" },
    ShopOffer { name: "Esfera Maestra x1", cost_label: "16 Esmeraldas", cost_count: 16, give_count: 1, is_sell: false, item_id: "poke_beasts:master_ball" },
    ShopOffer { name: "Caramelo XP x2", cost_label: "3 Esmeraldas", cost_count: 3, give_count: 2, is_sell: false, item_id: "poke_beasts:xp_candy" },
    ShopOffer { name: "Montura PokeBeast", cost_label: "4 Esmeraldas", cost_count: 4, give_count: 1, is_sell: false, item_id: "poke_beasts:beast_saddle" },
    ShopOffer { name: "Látigo Domador", cost_label: "6 Esmeraldas", cost_count: 6, give_count: 1, is_sell: false, item_id: "poke_beasts:tamer_whip" },
    ShopOffer { name: "Corona Alfa", cost_label: "10 Esmeraldas", cost_count: 10, give_count: 1, is_sell: false, item_id: "poke_beasts:alpha_crown" },
    ShopOffer { name: "Báculo Astral", cost_label: "12 Esmeraldas", cost_count: 12, give_count: 1, is_sell: false, item_id: "poke_beasts:astral_staff" },
    ShopOffer { name: "Gorra Entrenador", cost_label: "5 Esmeraldas", cost_count: 5, give_count: 1, is_sell: false, item_id: "poke_beasts:trainer_cap" },
    ShopOffer { name: "Vender 8 Carne Podrida", cost_label: "8 Carne → 2 Esm.", cost_count: 8, give_count: 2, is_sell: true, item_id: "minecraft:rotten_flesh" },
    ShopOffer { name: "Vender 6 Huesos", cost_label: "6 Huesos → 2 Esm.", cost_count: 6, give_count: 2, is_sell: true, item_id: "minecraft:bone" },
];

fn count_and_take_item(
    host: &mut dyn ServerHost,
    player: PlayerRef,
    key: ItemKey,
    needed: u32,
) -> bool {
    let Some(slots) = player.inventory_slots(host) else {
        return false;
    };
    let total: u32 = slots
        .iter()
        .filter(|(_, stack)| stack.item() == key)
        .map(|(_, stack)| stack.count())
        .sum();
    if total < needed {
        return false;
    }
    let mut rem = needed;
    for (slot, st) in slots.iter() {
        if rem == 0 {
            break;
        }
        if st.item() == key {
            let take = st.count().min(rem);
            let left = st.count() - take;
            let next = if left > 0 { ItemStack::new(key, left) } else { None };
            let _ = player.set_inventory_slot(host, *slot, next);
            rem -= take;
        }
    }
    true
}

fn handle_shop_buy(host: &mut dyn ServerHost, player: PlayerRef, offer_idx: usize) {
    let Some(keys) = KEYS.get().copied() else { return };
    let Some(offer) = SHOP_OFFERS.get(offer_idx) else { return };

    let (pay_key, reward_key) = match offer_idx {
        0 => (keys.v_emerald, keys.capture_ball),
        1 => (keys.v_emerald, keys.great_ball),
        2 => (keys.v_emerald, keys.dark_ball),
        3 => (keys.v_emerald, keys.master_ball),
        4 => (keys.v_emerald, keys.xp_candy),
        5 => (keys.v_emerald, keys.saddle),
        6 => (keys.v_emerald, keys.tamer_whip),
        7 => (keys.v_emerald, keys.alpha_crown),
        8 => (keys.v_emerald, keys.astral_staff),
        9 => (keys.v_emerald, keys.trainer_cap),
        10 => (keys.v_rotten_flesh, keys.v_emerald),
        11 => (keys.v_bone, keys.v_emerald),
        _ => return,
    };

    if !count_and_take_item(host, player, pay_key, offer.cost_count) {
        send_toast(host, player, 0xFF_F87171, "Recursos insuficientes", offer.cost_label);
        return;
    }
    give_stack(host, player, reward_key, offer.give_count);
    send_sound_hint(host, player, "poke_beasts:fx.capture_success", 0.85, 1.25);
    send_toast(host, player, 0xFF_4ADE80, "¡Intercambio completado!", offer.name);
}

// === Trainer Outpost Camps (Structures + Nurse & Merchant NPCs) ===
fn camps_path() -> Option<ConfigPath> {
    ConfigPath::new("poke_beasts_camps.txt").ok()
}

fn ensure_camps_loaded(host: &dyn ServerHost) {
    let mut st = state().lock().unwrap();
    if st.camps_loaded {
        return;
    }
    st.camps_loaded = true;
    if let Some(p) = camps_path()
        && let Ok(bytes) = host.data_files().read(&p)
    {
        for line in String::from_utf8_lossy(&bytes).lines() {
            let parts: Vec<i32> = line.split(',').filter_map(|v| v.trim().parse().ok()).collect();
            if parts.len() == 3 {
                st.camp_centers.push([parts[0], parts[1], parts[2]]);
            }
        }
    }
}

fn save_camps_disk(host: &dyn ServerHost, camps: &[[i32; 3]]) {
    if let Some(p) = camps_path() {
        let body: String = camps
            .iter()
            .map(|c| format!("{},{},{}\n", c[0], c[1], c[2]))
            .collect();
        let _ = host.data_files().write(&p, body.as_bytes());
    }
}

fn is_natural_camp_ground(id: &str) -> bool {
    matches!(
        id,
        "minecraft:grass_block"
            | "minecraft:dirt"
            | "minecraft:coarse_dirt"
            | "minecraft:podzol"
            | "minecraft:sand"
            | "minecraft:red_sand"
            | "minecraft:snow_block"
            | "minecraft:stone"
    )
}

fn is_replaceable_air(id: &str) -> bool {
    id.contains("air")
        || id.contains("grass")
        || id.contains("fern")
        || id.contains("flower")
        || id.contains("snow")
        || id.contains("bush")
        || id.contains("dandelion")
        || id.contains("poppy")
}

fn set_camp_block(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: [i32; 3],
    key: BlockKey,
    flags: BlockUpdateFlags,
) {
    let Some(state) = host.block_state_default(key) else {
        return;
    };
    let _ = level.set_block(host, pos, state, flags);
}

fn process_trainer_camps(host: &mut dyn ServerHost, level: LevelRef, _now: u64) {
    let Some(keys) = KEYS.get().copied() else { return };
    ensure_camps_loaded(host);

    let players = host.players().server_players();
    let Some(p) = players.first().copied() else { return };
    let Some(ppos) = p.entity().position(host) else { return };
    let px = ppos[0].floor() as i32;
    let py = ppos[1].floor() as i32;
    let pz = ppos[2].floor() as i32;

    // Only build a new camp if none exists within 150 blocks
    let has_nearby = {
        let st = state().lock().unwrap();
        st.camp_centers.iter().any(|c| {
            let dx = (c[0] - px) as f64;
            let dz = (c[2] - pz) as f64;
            dx * dx + dz * dz < 150.0 * 150.0
        })
    };
    if has_nearby {
        return;
    }

    // Pick a candidate offset 34 blocks away in a pseudo-random direction
    let (cx, cz) = {
        let mut st = state().lock().unwrap();
        let angle = rand_f32(&mut st) * std::f32::consts::TAU;
        let dist = 34.0f32;
        (px + (angle.cos() * dist) as i32, pz + (angle.sin() * dist) as i32)
    };

    // Find surface Y near player's altitude
    let mut ground_y = None;
    for y in ((py - 8).max(58)..=(py + 10).min(130)).rev() {
        let below = level.block_state(host, [cx, y, cz]).map(|s| s.block().id(host));
        let above = level.block_state(host, [cx, y + 1, cz]).map(|s| s.block().id(host));
        if let (Some(b), Some(a)) = (below, above)
            && is_natural_camp_ground(&b)
            && is_replaceable_air(&a)
        {
            ground_y = Some(y);
            break;
        }
    }
    let Some(cy) = ground_y else { return };

    // Verify 9x9 footprint is clear of player structures (only air/plants above cy)
    for dx in -4..=4 {
        for dz in -4..=4 {
            if let Some(st) = level.block_state(host, [cx + dx, cy + 2, cz + dz])
                && !is_replaceable_air(&st.block().id(host))
            {
                return;
            }
        }
    }

    // Build 9x9 Trainer Camp!
    for dx in -4i32..=4 {
        for dz in -4i32..=4 {
            let floor_blk = if dx.abs() == 4 || dz.abs() == 4 {
                keys.b_cobblestone
            } else {
                keys.b_oak_planks
            };
            set_camp_block(
                host,
                level,
                [cx + dx, cy, cz + dz],
                floor_blk,
                BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS,
            );
            for dy in 1..=4 {
                set_camp_block(
                    host,
                    level,
                    [cx + dx, cy + dy, cz + dz],
                    keys.b_air,
                    BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS,
                );
            }
        }
    }
    // Corner fence posts + hanging lanterns
    for &(dx, dz) in &[(-4, -4), (4, -4), (-4, 4), (4, 4)] {
        set_camp_block(host, level, [cx + dx, cy + 1, cz + dz], keys.b_oak_log, BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS);
        set_camp_block(host, level, [cx + dx, cy + 2, cz + dz], keys.b_oak_fence, BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS);
        set_camp_block(host, level, [cx + dx, cy + 3, cz + dz], keys.b_lantern, BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS);
    }
    // Central campfire
    set_camp_block(host, level, [cx, cy + 1, cz], keys.b_campfire, BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS);
    // Nurse's Healing Machine (West side)
    set_camp_block(host, level, [cx - 2, cy + 1, cz - 2], keys.healing_machine_block, BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS);

    // Red/White Nurse Tent canopy (West) & Blue/White Merchant Tent canopy (East)
    for dz in -3..=-1 {
        set_camp_block(host, level, [cx - 3, cy + 1, cz + dz], keys.b_red_wool, BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS);
        set_camp_block(host, level, [cx - 3, cy + 2, cz + dz], keys.b_red_wool, BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS);
        set_camp_block(host, level, [cx - 2, cy + 3, cz + dz], keys.b_white_wool, BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS);
        set_camp_block(host, level, [cx - 3, cy + 3, cz + dz], keys.b_red_wool, BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS);

        set_camp_block(host, level, [cx + 3, cy + 1, cz + dz], keys.b_blue_wool, BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS);
        set_camp_block(host, level, [cx + 3, cy + 2, cz + dz], keys.b_blue_wool, BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS);
        set_camp_block(host, level, [cx + 2, cy + 3, cz + dz], keys.b_white_wool, BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS);
        set_camp_block(host, level, [cx + 3, cy + 3, cz + dz], keys.b_blue_wool, BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS);
    }

    // Spawn Nurse NPC & Merchant NPC
    let nurse_pos = [f64::from(cx - 2) + 0.5, f64::from(cy + 1), f64::from(cz - 1) + 0.5];
    if let Some(nurse) = level.spawn_mob(host, "minecraft:villager", nurse_pos, SpawnReason::Command) {
        let _ = nurse.set_custom_name(host, Some(Text::literal("§d✚ Enfermera del Campamento")));
        let _ = nurse.set_custom_name_visible(host, true);
        let _ = MobRef::new(nurse).set_ai_paused(host, true);
        state().lock().unwrap().camp_nurses.insert(nurse.id());
    }
    let merch_pos = [f64::from(cx + 2) + 0.5, f64::from(cy + 1), f64::from(cz - 1) + 0.5];
    if let Some(merch) = level.spawn_mob(host, "minecraft:villager", merch_pos, SpawnReason::Command) {
        let _ = merch.set_custom_name(host, Some(Text::literal("§6✦ Vendedor PokeBeasts")));
        let _ = merch.set_custom_name_visible(host, true);
        let _ = MobRef::new(merch).set_ai_paused(host, true);
        state().lock().unwrap().camp_merchants.insert(merch.id());
    }

    let camps = {
        let mut st = state().lock().unwrap();
        st.camp_centers.push([cx, cy, cz]);
        st.camp_centers.clone()
    };
    save_camps_disk(host, &camps);

    for pl in host.players().server_players() {
        send_toast(
            host,
            pl,
            0xFF_38BDF8,
            "⛺ ¡Campamento de Entrenadores descubierto!",
            &format!("X:{cx} Y:{cy} Z:{cz} (Enfermera + Vendedor)"),
        );
    }
}

pub fn on_interact_camp_npc(
    host: &mut dyn ServerHost,
    player: PlayerRef,
    target: EntityRef,
) -> bool {
    let tid = target.id();
    let (is_nurse, is_merch) = {
        let st = state().lock().unwrap();
        (st.camp_nurses.contains(&tid), st.camp_merchants.contains(&tid))
    };
    // Also recognize NPCs after world reload by custom name
    let name_str = target.name(host).unwrap_or_default();
    let nurse = is_nurse || name_str.contains("Enfermera del Campamento");
    let merch = is_merch || name_str.contains("Vendedor PokeBeasts");

    if nurse {
        let uuid = player.uuid();
        let healed = {
            let mut st = state().lock().unwrap();
            ensure_player_loaded(host, &mut st, uuid);
            let mut count = 0usize;
            if let Some(party) = st.parties.get_mut(&uuid) {
                for b in party.iter_mut() {
                    b.hp = b.max_hp;
                    count += 1;
                }
                let cloned = party.clone();
                save_list_disk(host, party_path(uuid), &cloned);
            }
            count
        };
        if let Some(keys) = KEYS.get().copied()
            && let Some(level) = target.level(host)
            && let Some(pos) = target.position(host)
        {
            let _ = level.send_particles(host, &ParticleOptions::simple(keys.p_heart), None, [pos[0], pos[1] + 1.4, pos[2]], [0.6, 0.4, 0.6], 0.05, 16);
        }
        send_sound_hint(host, player, "poke_beasts:fx.capture_success", 0.9, 1.3);
        send_toast(
            host,
            player,
            0xFF_F472B6,
            "✚ Enfermera del Campamento",
            &format!("¡Tu equipo ({healed}) ha sido curado al 100%!"),
        );
        sync_player(host, player);
        return true;
    }

    if merch {
        let _ = player.send_payload(
            host,
            &PayloadId(PAYLOAD_S2C.into()),
            PayloadBytes(vec![S2C_OPEN_SHOP]),
        );
        return true;
    }
    false
}

// =========================================================================
// v3.4.0: 100% Owner-Safe Companion Steering + Global World Radar Map
// =========================================================================

fn face_companion_toward(host: &mut dyn ServerHost, ent: EntityRef, from: [f64; 3], to: [f64; 3]) {
    let dx = to[0] - from[0];
    let dz = to[2] - from[2];
    if dx * dx + dz * dz > 0.01 {
        let yaw = ((-dx).atan2(dz).to_degrees()) as f32;
        let _ = ent.set_rotation(host, yaw, 0.0);
        let _ = ent.set_head_yaw(host, yaw);
    }
}

fn steer_companion_toward(
    host: &mut dyn ServerHost,
    ent: EntityRef,
    level: LevelRef,
    from: [f64; 3],
    to: [f64; 3],
    speed: f64,
    mount_kind: MountKind,
) {
    let dx = to[0] - from[0];
    let dy = to[1] - from[1];
    let dz = to[2] - from[2];
    let horiz = (dx * dx + dz * dz).sqrt().max(0.001);
    let nx = dx / horiz;
    let nz = dz / horiz;
    let spd = speed.clamp(0.18, 0.58);

    face_companion_toward(host, ent, from, to);

    let vy = match mount_kind {
        MountKind::Flying => {
            let _ = ent.set_no_gravity(host, true);
            ((dy + 1.2) * 0.16).clamp(-0.26, 0.34)
        }
        MountKind::Aquatic => {
            let _ = ent.set_no_gravity(host, false);
            (dy * 0.14).clamp(-0.22, 0.28)
        }
        _ => {
            let _ = ent.set_no_gravity(host, false);
            // Smooth 1-block step-up when encountering a solid block ahead
            let ax = (from[0] + nx * 0.95).floor() as i32;
            let ay = from[1].floor() as i32;
            let az = (from[2] + nz * 0.95).floor() as i32;
            let blocked_front = level
                .block_state(host, [ax, ay, az])
                .is_some_and(|s| !is_replaceable_air(&s.block().id(host)));
            if blocked_front || dy > 0.85 {
                0.38
            } else {
                -0.12
            }
        }
    };
    let _ = ent.set_velocity(host, [nx * spd, vy, nz * spd]);
}

fn send_world_map(host: &mut dyn ServerHost, player: PlayerRef) {
    ensure_camps_loaded(host);
    let p_ent = player.entity();
    let Some(ppos) = p_ent.position(host) else { return };
    let Some(plvl) = p_ent.level(host) else { return };
    let yaw = p_ent.rotation(host).map_or(0.0, |r| r[0]);
    let px = ppos[0].floor() as i32;
    let py = ppos[1].floor() as i16;
    let pz = ppos[2].floor() as i32;

    let mut blips: Vec<(f64, MapBlip)> = Vec::new();
    let (camps, active_ids, wild_bosses): (Vec<[i32; 3]>, HashSet<u32>, HashSet<u32>) = {
        let st = state().lock().unwrap();
        let bosses = st
            .wild_mobs
            .iter()
            .filter(|(_, m)| m.is_boss)
            .map(|(&id, _)| id)
            .collect();
        (st.camp_centers.clone(), st.active.keys().copied().collect(), bosses)
    };

    for c in camps {
        let d2 = f64::from(c[0] - px).powi(2) + f64::from(c[2] - pz).powi(2);
        if d2 <= 256.0 * 256.0 {
            blips.push((
                d2,
                MapBlip {
                    x: c[0],
                    y: c[1] as i16,
                    z: c[2],
                    kind: 3, // Trainer Camp
                    name: "Campamento".to_owned(),
                },
            ));
        }
    }

    let min = [ppos[0] - 128.0, -64.0, ppos[2] - 128.0];
    let max = [ppos[0] + 128.0, 320.0, ppos[2] + 128.0];
    if let Some(nearby) = plvl.entities_in(host, min, max) {
        for e in nearby {
            if e.id() == p_ent.id() || !LivingRef::new(e).alive(host).unwrap_or(false) {
                continue;
            }
            let Some(ep) = e.position(host) else { continue };
            let Some(kk) = e.kind(host) else { continue };
            let kid = kk.id(host);
            if kid == "minecraft:player" {
                continue;
            }
            let sp = find_species(&kid);
            let hostile = is_hostile_mob(&kid);
            if sp.is_none() && !hostile {
                continue;
            }
            let b_kind = if active_ids.contains(&e.id()) {
                4u8
            } else if wild_bosses.contains(&e.id()) || sp.is_some_and(crate::species::SpeciesInfo::is_rare) {
                2u8
            } else if hostile {
                1u8
            } else {
                0u8
            };
            let name = sp
                .map(|s| s.name.to_owned())
                .unwrap_or_else(|| kid.strip_prefix("minecraft:").unwrap_or(&kid).to_owned());
            let d2 = dist_sq(ppos, ep);
            blips.push((
                d2,
                MapBlip {
                    x: ep[0].floor() as i32,
                    y: ep[1].floor() as i16,
                    z: ep[2].floor() as i32,
                    kind: b_kind,
                    name,
                },
            ));
        }
    }

    // Prioritize Camps & Rare/Bosses first, then closest animals/monsters up to 120 blips!
    blips.sort_by(|a, b| {
        let prio = |k: u8| match k {
            3 => 0,
            2 => 1,
            4 => 2,
            _ => 3,
        };
        prio(a.1.kind)
            .cmp(&prio(b.1.kind))
            .then_with(|| a.0.total_cmp(&b.0))
    });
    let out_blips: Vec<MapBlip> = blips.into_iter().take(120).map(|(_, b)| b).collect();
    let pkt = WorldMapPacket {
        player_x: px,
        player_y: py,
        player_z: pz,
        player_yaw: yaw,
        blips: out_blips,
    };
    let _ = player.send_payload(
        host,
        &PayloadId(PAYLOAD_S2C.into()),
        PayloadBytes(encode_world_map(&pkt)),
    );
}

// =========================================================================
// v3.4.1: Saddle Equip / Unequip + Direct PokeBeast Interface Trigger
// =========================================================================

pub fn on_interact_own_beast(
    host: &mut dyn ServerHost,
    player: PlayerRef,
    target: EntityRef,
) -> bool {
    let uuid = player.uuid();
    let slot_opt = {
        let st = state().lock().unwrap();
        st.active
            .get(&target.id())
            .filter(|a| a.owner == uuid)
            .map(|a| a.slot)
    };
    let Some(slot) = slot_opt else {
        return false;
    };
    sync_player(host, player);
    let _ = player.send_payload(
        host,
        &PayloadId(PAYLOAD_S2C.into()),
        PayloadBytes(vec![S2C_OPEN_BEAST_UI, slot as u8]),
    );
    true
}

fn handle_toggle_saddle(host: &mut dyn ServerHost, player: PlayerRef, slot: usize) {
    let Some(keys) = KEYS.get().copied() else { return };
    let uuid = player.uuid();

    let cur_info = {
        let mut st = state().lock().unwrap();
        ensure_player_loaded(host, &mut st, uuid);
        st.parties
            .get(&uuid)
            .and_then(|p| p.get(slot))
            .map(|b| (b.saddled, b.name.clone()))
    };
    let Some((currently_saddled, bname)) = cur_info else {
        return;
    };

    if !currently_saddled {
        let took = count_and_take_item(host, player, keys.saddle, 1)
            || count_and_take_item(host, player, keys.v_saddle, 1);
        if !took {
            send_toast(
                host,
                player,
                0xFF_F87171,
                "Necesitas una Silla de Montura",
                "Lleva una Montura PokeBeast o Silla en tu inventario",
            );
            return;
        }
        let (snap, ent_opt) = {
            let mut st = state().lock().unwrap();
            let ent = st
                .active
                .values()
                .find(|a| a.owner == uuid && a.slot == slot)
                .map(|a| a.entity);
            if let Some(p) = st.parties.get_mut(&uuid)
                && let Some(b) = p.get_mut(slot)
            {
                b.saddled = true;
            }
            (st.parties.get(&uuid).cloned().unwrap_or_default(), ent)
        };
        save_list_disk(host, party_path(uuid), &snap);
        if let Some(ent) = ent_opt
            && let Some(lvl) = ent.level(host)
            && let Some(ep) = ent.position(host)
        {
            let _ = lvl.send_particles(
                host,
                &ParticleOptions::simple(keys.p_happy),
                None,
                [ep[0], ep[1] + 1.1, ep[2]],
                [0.6, 0.5, 0.6],
                0.08,
                18,
            );
        }
        let _ = player.play_sound(host, "minecraft:entity.horse.saddle", SoundSource::Players, 0.9, 1.05);
        send_toast(
            host,
            player,
            0xFF4A_DE80,
            &format!("🐴 ¡Silla equipada en {bname}!"),
            "Ya puedes montarlo con [M] o desde esta interfaz",
        );
        sync_player(host, player);
    } else {
        // If currently riding this beast, dismount cleanly before removing saddle!
        let p_ent = player.entity();
        if let Some(veh) = p_ent.vehicle(host) {
            let is_this = state()
                .lock()
                .unwrap()
                .active
                .get(&veh.id())
                .is_some_and(|a| a.owner == uuid && a.slot == slot);
            if is_this {
                let _ = p_ent.stop_riding(host);
                if let Some(a) = state().lock().unwrap().active.get_mut(&veh.id()) {
                    a.mounted = false;
                }
            }
        }
        let snap = {
            let mut st = state().lock().unwrap();
            if let Some(p) = st.parties.get_mut(&uuid)
                && let Some(b) = p.get_mut(slot)
            {
                b.saddled = false;
            }
            st.parties.get(&uuid).cloned().unwrap_or_default()
        };
        save_list_disk(host, party_path(uuid), &snap);
        give_stack(host, player, keys.saddle, 1);
        let _ = player.play_sound(host, "minecraft:entity.horse.saddle", SoundSource::Players, 0.85, 0.85);
        send_toast(
            host,
            player,
            0xFF38_BDF8,
            &format!("↩ Silla retirada de {bname}"),
            "Devuelta a tu inventario",
        );
        sync_player(host, player);
    }
}

// =========================================================================
// v3.4.2: Calibrated Thematic Mount Speeds & Safe Collision / Spawn Guards
// =========================================================================

pub fn mount_base_speed(kind: &str, mount_kind: MountKind, in_water: bool) -> f64 {
    match kind {
        "poke_beasts:elephant"
        | "poke_beasts:rhino"
        | "poke_beasts:capybara"
        | "poke_beasts:frost_golem"
        | "minecraft:turtle"
        | "minecraft:iron_golem"
        | "minecraft:sniffer" => 0.22,
        "poke_beasts:tiger"
        | "poke_beasts:arctic_fox"
        | "poke_beasts:giraffe"
        | "minecraft:horse"
        | "minecraft:ocelot"
        | "minecraft:fox" => 0.34,
        "poke_beasts:crystal_dragon"
        | "poke_beasts:phoenix"
        | "poke_beasts:storm_griffin"
        | "poke_beasts:magma_drake"
        | "poke_beasts:eagle" => 0.38,
        _ => match mount_kind {
            MountKind::Flying => 0.36,
            MountKind::FastGround => 0.33,
            MountKind::Aquatic => if in_water { 0.34 } else { 0.19 },
            MountKind::Ground => 0.27,
        },
    }
}

fn is_tall_species(kind: &str) -> bool {
    matches!(
        kind,
        "poke_beasts:giraffe"
            | "poke_beasts:elephant"
            | "poke_beasts:gorilla"
            | "poke_beasts:frost_golem"
            | "poke_beasts:shadow_stalker"
            | "poke_beasts:crystal_dragon"
            | "minecraft:enderman"
            | "minecraft:iron_golem"
            | "minecraft:warden"
    )
}

pub fn is_passable_non_solid(id: &str) -> bool {
    matches!(
        id,
        "minecraft:air"
            | "minecraft:cave_air"
            | "minecraft:void_air"
            | "minecraft:short_grass"
            | "minecraft:tall_grass"
            | "minecraft:fern"
            | "minecraft:large_fern"
            | "minecraft:snow"
            | "minecraft:dandelion"
            | "minecraft:poppy"
            | "minecraft:blue_orchid"
            | "minecraft:allium"
            | "minecraft:azure_bluet"
            | "minecraft:oxeye_daisy"
            | "minecraft:cornflower"
            | "minecraft:lily_of_the_valley"
            | "minecraft:torch"
            | "minecraft:wall_torch"
            | "minecraft:soul_torch"
            | "minecraft:redstone_torch"
            | "minecraft:dead_bush"
            | "minecraft:sugar_cane"
            | "minecraft:vine"
            | "minecraft:wheat"
            | "minecraft:carrots"
            | "minecraft:potatoes"
            | "minecraft:beetroots"
    ) || id.ends_with("_tulip")
        || id.ends_with("_carpet")
        || id.ends_with("_button")
        || id.ends_with("_pressure_plate")
}

fn is_solid_collision_block(host: &dyn ServerHost, level: LevelRef, pos: [i32; 3]) -> bool {
    let Some(st) = level.block_state(host, pos) else {
        return false;
    };
    let id = st.block().id(host);
    !is_passable_non_solid(&id) && id != "minecraft:water"
}

fn is_valid_floor_block(host: &dyn ServerHost, level: LevelRef, pos: [i32; 3]) -> bool {
    let Some(st) = level.block_state(host, pos) else {
        return false;
    };
    let id = st.block().id(host);
    !is_passable_non_solid(&id) && id != "minecraft:lava" && id != "minecraft:fire"
}

fn find_safe_deploy_pos(
    host: &dyn ServerHost,
    level: LevelRef,
    p_pos: [f64; 3],
    dir: [f64; 3],
    tall: bool,
) -> [f64; 3] {
    let right = [-dir[2], 0.0, dir[0]];
    let candidates: [[f64; 2]; 8] = [
        [p_pos[0] + dir[0] * 2.0, p_pos[2] + dir[2] * 2.0],
        [p_pos[0] + dir[0] * 1.4, p_pos[2] + dir[2] * 1.4],
        [p_pos[0] + right[0] * 1.6, p_pos[2] + right[2] * 1.6],
        [p_pos[0] - right[0] * 1.6, p_pos[2] - right[2] * 1.6],
        [p_pos[0] + dir[0] * 0.9, p_pos[2] + dir[2] * 0.9],
        [p_pos[0] - dir[0] * 1.5, p_pos[2] - dir[2] * 1.5],
        [p_pos[0] + right[0] * 1.0, p_pos[2] + right[2] * 1.0],
        [p_pos[0], p_pos[2]],
    ];
    let base_y = p_pos[1].floor() as i32;
    let clearance = if tall { 3 } else { 2 };

    for [cx, cz] in candidates {
        let bx = cx.floor() as i32;
        let bz = cz.floor() as i32;
        // Scan at same level, up +1/+2, or at most -1 below player (NEVER deep under surfaces!)
        for dy in [0, 1, 2, -1] {
            let y = base_y + dy;
            if !is_valid_floor_block(host, level, [bx, y - 1, bz]) {
                continue;
            }
            let clear = (0..clearance).all(|h| {
                level
                    .block_state(host, [bx, y + h, bz])
                    .is_some_and(|s| is_passable_non_solid(&s.block().id(host)))
            });
            if clear {
                return [f64::from(bx) + 0.5, f64::from(y) + 0.05, f64::from(bz) + 0.5];
            }
        }
    }
    // Guaranteed fallback: exact player feet (never inside a wall or under a floor!)
    [p_pos[0], p_pos[1] + 0.05, p_pos[2]]
}
