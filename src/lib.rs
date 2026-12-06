//! PokeBeasts — Horizon Rust WebAssembly Mod (.hmod)
//!
//! Atrapa animales de Minecraft con Esferas de Captura, sube su nivel y dales órdenes
//! de pelea desde una interfaz visual 3D real dibujada en el cliente.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, OnceLock};

use mod_api::{
    ClientHost, ClientTickPostEvent, ConfigPath, Corner, EntityInteractEvent, EntityRef, Flow,
    GuiEntity, GuiEntityLook, GuiEntityView, Hand, Hooks, Host, HostSide, IPayloadContext,
    IPayloadHandler, InteractionResult, ItemKey, ItemStack, KeyConflictContext, KeyRegistration,
    LevelTickPostEvent, LivingDeathEvent, LivingRef, MobRef, ParticleKey,
    ParticleOptions, PayloadBytes, PayloadHandleError, PayloadId, PlayerLoggedInEvent, PlayerRef,
    Registrar, RegistrationContext, RenderGuiPostEvent, RightClickItemEvent,
    ScreenKeyPressedPreEvent, ScreenMouseButtonPressedPreEvent, ScreenRenderPostEvent, ServerHost,
    SoundSource, SpawnReason, Text,
};

pub const ID: &str = "poke_beasts";
pub const KEY_OPEN_UI: &str = "open_ui";
pub const KEY_TOGGLE: &str = "toggle_beast";
pub const KEY_ATTACK: &str = "attack_cmd";

const PAYLOAD_C2S: &str = "poke_beasts:c2s";
const PAYLOAD_S2C: &str = "poke_beasts:s2c";
const MAX_PARTY: usize = 6;
const MAX_LEVEL: u16 = 50;

// C2S OpCodes
const OP_REQUEST_SYNC: u8 = 1;
const OP_TOGGLE_DEPLOY: u8 = 2; // [slot]
const OP_SET_ORDER: u8 = 3; // [slot, order]
const OP_HEAL: u8 = 4; // [slot]
const OP_RELEASE: u8 = 5; // [slot]
const OP_ATTACK_LOOK: u8 = 6; // [slot]

// Orders
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum BeastOrder {
    Attack = 0,
    Defend = 1,
    Stay = 2,
}

impl BeastOrder {
    pub fn from_u8(v: u8) -> Self {
        match v {
            0 => Self::Attack,
            1 => Self::Defend,
            _ => Self::Stay,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Attack => "ATACAR",
            Self::Defend => "DEFENDER",
            Self::Stay => "QUIETO",
        }
    }

    pub fn color(self) -> u32 {
        match self {
            Self::Attack => 0xFFFF_5555,
            Self::Defend => 0xFF55_CCFF,
            Self::Stay => 0xFFFF_D966,
        }
    }
}

/// Catchable animal species catalog: (entity_id, Spanish display name, base_hp, base_atk, gui_scale)
pub struct SpeciesInfo {
    pub id: &'static str,
    pub name: &'static str,
    pub base_hp: f32,
    pub base_atk: f32,
    pub gui_scale: f32,
}

pub const SPECIES: &[SpeciesInfo] = &[
    SpeciesInfo { id: "minecraft:wolf", name: "Lobo", base_hp: 20.0, base_atk: 5.5, gui_scale: 28.0 },
    SpeciesInfo { id: "minecraft:fox", name: "Zorro", base_hp: 16.0, base_atk: 5.0, gui_scale: 30.0 },
    SpeciesInfo { id: "minecraft:polar_bear", name: "Oso Polar", base_hp: 34.0, base_atk: 7.5, gui_scale: 18.0 },
    SpeciesInfo { id: "minecraft:panda", name: "Panda", base_hp: 28.0, base_atk: 6.5, gui_scale: 20.0 },
    SpeciesInfo { id: "minecraft:cat", name: "Gato", base_hp: 14.0, base_atk: 4.5, gui_scale: 32.0 },
    SpeciesInfo { id: "minecraft:ocelot", name: "Ocelote", base_hp: 16.0, base_atk: 5.0, gui_scale: 30.0 },
    SpeciesInfo { id: "minecraft:horse", name: "Caballo", base_hp: 30.0, base_atk: 6.0, gui_scale: 16.0 },
    SpeciesInfo { id: "minecraft:donkey", name: "Burro", base_hp: 26.0, base_atk: 5.5, gui_scale: 18.0 },
    SpeciesInfo { id: "minecraft:mule", name: "Mula", base_hp: 28.0, base_atk: 5.8, gui_scale: 17.0 },
    SpeciesInfo { id: "minecraft:llama", name: "Llama", base_hp: 24.0, base_atk: 5.5, gui_scale: 17.0 },
    SpeciesInfo { id: "minecraft:camel", name: "Camello", base_hp: 36.0, base_atk: 6.5, gui_scale: 14.0 },
    SpeciesInfo { id: "minecraft:goat", name: "Cabra", base_hp: 20.0, base_atk: 6.5, gui_scale: 24.0 },
    SpeciesInfo { id: "minecraft:cow", name: "Vaca", base_hp: 22.0, base_atk: 5.0, gui_scale: 20.0 },
    SpeciesInfo { id: "minecraft:mooshroom", name: "Champiñaca", base_hp: 24.0, base_atk: 5.5, gui_scale: 20.0 },
    SpeciesInfo { id: "minecraft:sheep", name: "Oveja", base_hp: 18.0, base_atk: 4.5, gui_scale: 22.0 },
    SpeciesInfo { id: "minecraft:pig", name: "Cerdo", base_hp: 18.0, base_atk: 4.8, gui_scale: 25.0 },
    SpeciesInfo { id: "minecraft:chicken", name: "Gallina", base_hp: 12.0, base_atk: 4.0, gui_scale: 36.0 },
    SpeciesInfo { id: "minecraft:rabbit", name: "Conejo", base_hp: 12.0, base_atk: 4.2, gui_scale: 38.0 },
    SpeciesInfo { id: "minecraft:bee", name: "Abeja", base_hp: 14.0, base_atk: 5.5, gui_scale: 34.0 },
    SpeciesInfo { id: "minecraft:frog", name: "Rana", base_hp: 16.0, base_atk: 4.8, gui_scale: 36.0 },
    SpeciesInfo { id: "minecraft:turtle", name: "Tortuga", base_hp: 32.0, base_atk: 5.0, gui_scale: 24.0 },
    SpeciesInfo { id: "minecraft:axolotl", name: "Ajolote", base_hp: 18.0, base_atk: 5.5, gui_scale: 34.0 },
    SpeciesInfo { id: "minecraft:parrot", name: "Loro", base_hp: 12.0, base_atk: 4.0, gui_scale: 36.0 },
    SpeciesInfo { id: "minecraft:armadillo", name: "Armadillo", base_hp: 24.0, base_atk: 5.0, gui_scale: 32.0 },
    SpeciesInfo { id: "minecraft:sniffer", name: "Sniffer", base_hp: 38.0, base_atk: 7.0, gui_scale: 13.0 },
    SpeciesInfo { id: "minecraft:iron_golem", name: "Gólem de Hierro", base_hp: 60.0, base_atk: 11.0, gui_scale: 13.0 },
    SpeciesInfo { id: "minecraft:snow_golem", name: "Gólem de Nieve", base_hp: 20.0, base_atk: 5.0, gui_scale: 18.0 },
];

pub fn find_species(kind: &str) -> Option<&'static SpeciesInfo> {
    SPECIES.iter().find(|s| s.id == kind)
}

pub fn is_hostile_mob(kind: &str) -> bool {
    matches!(
        kind,
        "minecraft:zombie"
            | "minecraft:skeleton"
            | "minecraft:creeper"
            | "minecraft:spider"
            | "minecraft:cave_spider"
            | "minecraft:enderman"
            | "minecraft:witch"
            | "minecraft:slime"
            | "minecraft:magma_cube"
            | "minecraft:blaze"
            | "minecraft:ghast"
            | "minecraft:drowned"
            | "minecraft:husk"
            | "minecraft:stray"
            | "minecraft:bogged"
            | "minecraft:pillager"
            | "minecraft:vindicator"
            | "minecraft:evoker"
            | "minecraft:ravager"
            | "minecraft:vex"
            | "minecraft:phantom"
            | "minecraft:silverfish"
            | "minecraft:endermite"
            | "minecraft:wither_skeleton"
            | "minecraft:piglin_brute"
            | "minecraft:hoglin"
            | "minecraft:zoglin"
            | "minecraft:zombified_piglin"
            | "minecraft:guardian"
            | "minecraft:elder_guardian"
            | "minecraft:shulker"
            | "minecraft:warden"
            | "minecraft:breeze"
            | "minecraft:creaking"
    )
}

#[derive(Clone, Debug, PartialEq)]
pub struct BeastEntry {
    pub species: String,
    pub name: String,
    pub level: u16,
    pub xp: u32,
    pub hp: f32,
    pub max_hp: f32,
    pub atk: f32,
    pub order: BeastOrder,
    pub active: bool,
}

impl BeastEntry {
    pub fn from_species(info: &SpeciesInfo, current_hp: f32) -> Self {
        let max_hp = info.base_hp.max(current_hp);
        Self {
            species: info.id.to_owned(),
            name: info.name.to_owned(),
            level: 1,
            xp: 0,
            hp: current_hp.clamp(1.0, max_hp),
            max_hp,
            atk: info.base_atk,
            order: BeastOrder::Defend,
            active: false,
        }
    }

    pub fn xp_needed(&self) -> u32 {
        40 + u32::from(self.level) * 25
    }

    /// Adds XP and returns how many levels were gained.
    pub fn grant_xp(&mut self, amount: u32) -> u16 {
        let mut gained = 0;
        self.xp = self.xp.saturating_add(amount);
        while self.level < MAX_LEVEL && self.xp >= self.xp_needed() {
            self.xp -= self.xp_needed();
            self.level += 1;
            self.max_hp += 3.0;
            self.hp = self.max_hp;
            self.atk += 1.2;
            gained += 1;
        }
        gained
    }

    pub fn serialize_line(&self) -> String {
        format!(
            "{}|{}|{}|{}|{:.1}|{:.1}|{:.1}|{}",
            self.species,
            self.name.replace('|', " "),
            self.level,
            self.xp,
            self.hp,
            self.max_hp,
            self.atk,
            self.order as u8
        )
    }

    pub fn parse_line(line: &str) -> Option<Self> {
        let p: Vec<&str> = line.trim().split('|').collect();
        if p.len() < 8 {
            return None;
        }
        Some(Self {
            species: p[0].to_owned(),
            name: p[1].to_owned(),
            level: p[2].parse().ok()?,
            xp: p[3].parse().ok()?,
            hp: p[4].parse().ok()?,
            max_hp: p[5].parse().ok()?,
            atk: p[6].parse().ok()?,
            order: BeastOrder::from_u8(p[7].parse().ok()?),
            active: false,
        })
    }
}

/// Compact wire encoding for syncing a player's party to the client UI.
pub fn encode_party(party: &[BeastEntry]) -> Vec<u8> {
    let mut out = Vec::new();
    let count = party.len().min(MAX_PARTY) as u8;
    out.push(count);
    for b in party.iter().take(MAX_PARTY) {
        put_str(&mut out, &b.species);
        put_str(&mut out, &b.name);
        out.extend_from_slice(&b.level.to_le_bytes());
        out.extend_from_slice(&b.xp.to_le_bytes());
        out.extend_from_slice(&b.hp.to_le_bytes());
        out.extend_from_slice(&b.max_hp.to_le_bytes());
        out.extend_from_slice(&b.atk.to_le_bytes());
        out.push(b.order as u8);
        out.push(u8::from(b.active));
    }
    out
}

pub fn decode_party(bytes: &[u8]) -> Option<Vec<BeastEntry>> {
    let mut i = 0usize;
    let count = *bytes.get(i)? as usize;
    i += 1;
    if count > MAX_PARTY {
        return None;
    }
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        let species = take_str(bytes, &mut i)?;
        let name = take_str(bytes, &mut i)?;
        let level = u16::from_le_bytes(take_arr::<2>(bytes, &mut i)?);
        let xp = u32::from_le_bytes(take_arr::<4>(bytes, &mut i)?);
        let hp = f32::from_le_bytes(take_arr::<4>(bytes, &mut i)?);
        let max_hp = f32::from_le_bytes(take_arr::<4>(bytes, &mut i)?);
        let atk = f32::from_le_bytes(take_arr::<4>(bytes, &mut i)?);
        let order = BeastOrder::from_u8(*bytes.get(i)?);
        i += 1;
        let active = *bytes.get(i)? != 0;
        i += 1;
        out.push(BeastEntry {
            species,
            name,
            level,
            xp,
            hp,
            max_hp,
            atk,
            order,
            active,
        });
    }
    Some(out)
}

fn put_str(buf: &mut Vec<u8>, s: &str) {
    let b = s.as_bytes();
    let len = b.len().min(255) as u8;
    buf.push(len);
    buf.extend_from_slice(&b[..usize::from(len)]);
}

fn take_str(buf: &[u8], i: &mut usize) -> Option<String> {
    let len = *buf.get(*i)? as usize;
    *i += 1;
    let slice = buf.get(*i..*i + len)?;
    *i += len;
    Some(String::from_utf8_lossy(slice).into_owned())
}

fn take_arr<const N: usize>(buf: &[u8], i: &mut usize) -> Option<[u8; N]> {
    let slice = buf.get(*i..*i + N)?;
    *i += N;
    slice.try_into().ok()
}

// --- Registered keys ---
#[derive(Clone, Copy)]
struct Keys {
    capture_ball: ItemKey,
    great_ball: ItemKey,
    master_ball: ItemKey,
    whistle: ItemKey,
    p_heart: ParticleKey,
    p_happy: ParticleKey,
    p_crit: ParticleKey,
    p_end_rod: ParticleKey,
}

static KEYS: OnceLock<Keys> = OnceLock::new();

// --- Server-side state ---
#[derive(Clone)]
struct ActiveBeast {
    owner: u128,
    slot: usize,
    entity: EntityRef,
    attack_cd: u8,
    forced_target: Option<EntityRef>,
}

#[derive(Default)]
struct ServerState {
    parties: HashMap<u128, Vec<BeastEntry>>,
    active: HashMap<u32, ActiveBeast>, // entity.id() -> ActiveBeast
    starters_given: HashSet<u128>,
    starters_loaded: bool,
    heal_cd: HashMap<u128, u64>,
    tick: u64,
}

static SERVER: OnceLock<Mutex<ServerState>> = OnceLock::new();
fn server_state() -> &'static Mutex<ServerState> {
    SERVER.get_or_init(|| Mutex::new(ServerState::default()))
}

// --- Client-side state ---
enum PendingClientAction {
    SendC2S(Vec<u8>),
    OpenScreen,
    CloseScreen,
}

#[derive(Default)]
struct ClientState {
    party: Vec<BeastEntry>,
    selected: usize,
    prev_open_key: bool,
    prev_toggle_key: bool,
    prev_attack_key: bool,
    pending: Vec<PendingClientAction>,
    synced_once: bool,
}

static CLIENT: OnceLock<Mutex<ClientState>> = OnceLock::new();
fn client_state() -> &'static Mutex<ClientState> {
    CLIENT.get_or_init(|| Mutex::new(ClientState::default()))
}

// --- Persistence helpers ---
fn party_path(uuid: u128) -> Option<ConfigPath> {
    ConfigPath::new(&format!("party_{uuid:032x}.txt")).ok()
}

fn load_party_disk(host: &dyn Host, uuid: u128) -> Vec<BeastEntry> {
    let Some(path) = party_path(uuid) else {
        return Vec::new();
    };
    let Ok(bytes) = host.data_files().read(&path) else {
        return Vec::new();
    };
    let text = String::from_utf8_lossy(&bytes);
    text.lines()
        .filter_map(BeastEntry::parse_line)
        .take(MAX_PARTY)
        .collect()
}

fn save_party_disk(host: &dyn Host, uuid: u128, party: &[BeastEntry]) {
    if let Some(path) = party_path(uuid) {
        let mut out = String::new();
        for b in party.iter().take(MAX_PARTY) {
            out.push_str(&b.serialize_line());
            out.push('\n');
        }
        let _ = host.data_files().write(&path, out.as_bytes());
    }
}

fn ensure_starters_loaded(host: &dyn Host, st: &mut ServerState) {
    if st.starters_loaded {
        return;
    }
    st.starters_loaded = true;
    if let Ok(path) = ConfigPath::new("starters.txt")
        && let Ok(bytes) = host.data_files().read(&path)
    {
        for ln in String::from_utf8_lossy(&bytes).lines() {
            if let Ok(u) = u128::from_str_radix(ln.trim(), 16) {
                st.starters_given.insert(u);
            }
        }
    }
}

fn save_starters(host: &dyn Host, st: &ServerState) {
    if let Ok(path) = ConfigPath::new("starters.txt") {
        let mut s = String::new();
        for u in &st.starters_given {
            s.push_str(&format!("{u:032x}\n"));
        }
        let _ = host.data_files().write(&path, s.as_bytes());
    }
}

fn sync_party_to_player(host: &mut dyn ServerHost, player: PlayerRef) {
    let uuid = player.uuid();
    let encoded = {
        let mut st = server_state().lock().unwrap();
        let party = st
            .parties
            .entry(uuid)
            .or_insert_with(|| load_party_disk(host, uuid));
        encode_party(party)
    };
    let _ = player.send_payload(host, &PayloadId(PAYLOAD_S2C.into()), PayloadBytes(encoded));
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

fn look_direction(yaw_deg: f32, pitch_deg: f32) -> [f64; 3] {
    let yaw = f64::from(yaw_deg).to_radians();
    let pitch = f64::from(pitch_deg).to_radians();
    let cos_p = pitch.cos();
    [-yaw.sin() * cos_p, -pitch.sin(), yaw.cos() * cos_p]
}

fn dist_sq(a: [f64; 3], b: [f64; 3]) -> f64 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    let dz = a[2] - b[2];
    dx * dx + dy * dy + dz * dz
}

fn try_capture_entity(
    host: &mut dyn ServerHost,
    player: PlayerRef,
    target: EntityRef,
    ball_key: ItemKey,
    full_heal: bool,
) -> bool {
    let Some(keys) = KEYS.get().copied() else {
        return false;
    };
    // Prevent capturing an already-owned beast!
    {
        let st = server_state().lock().unwrap();
        if st.active.contains_key(&target.id()) {
            let _ = player.action_bar(host, Text::literal("Este animal ya pertenece a un entrenador."));
            return false;
        }
    }
    let Some(kind_key) = target.kind(host) else {
        return false;
    };
    let kind_str = kind_key.id(host);
    let Some(info) = find_species(&kind_str) else {
        let _ = player.action_bar(
            host,
            Text::literal("Solo puedes capturar animales y gólems con esta esfera."),
        );
        return false;
    };

    let uuid = player.uuid();
    let cur_hp = LivingRef::new(target).health(host).unwrap_or(info.base_hp);
    let mut entry = BeastEntry::from_species(info, cur_hp);
    if full_heal {
        entry.hp = entry.max_hp;
    }

    let (added, party_snapshot) = {
        let mut st = server_state().lock().unwrap();
        let party = st
            .parties
            .entry(uuid)
            .or_insert_with(|| load_party_disk(host, uuid));
        if party.len() >= MAX_PARTY {
            (false, Vec::new())
        } else {
            party.push(entry.clone());
            (true, party.clone())
        }
    };

    if !added {
        let _ = player.action_bar(
            host,
            Text::literal("Tu equipo está lleno (6/6). Libera uno en el menú [R]."),
        );
        return false;
    }

    let pos = target.position(host).unwrap_or([0.0; 3]);
    if let Some(level) = target.level(host) {
        let _ = level.send_particles(
            host,
            &ParticleOptions::simple(keys.p_heart),
            None,
            [pos[0], pos[1] + 0.8, pos[2]],
            [0.5, 0.5, 0.5],
            0.05,
            16,
        );
        let _ = level.send_particles(
            host,
            &ParticleOptions::simple(keys.p_end_rod),
            None,
            [pos[0], pos[1] + 0.8, pos[2]],
            [0.6, 0.6, 0.6],
            0.08,
            20,
        );
    }

    let _ = target.discard(host);
    consume_one_item(host, player, ball_key);
    save_party_disk(host, uuid, &party_snapshot);
    let _ = player.play_sound(host, "minecraft:block.amethyst_block.chime", SoundSource::Players, 1.0, 1.3);
    let _ = player.play_sound(host, "minecraft:entity.experience_orb.pickup", SoundSource::Players, 0.9, 1.2);
    let _ = player.tell(
        host,
        Text::literal(format!(
            "¡Capturaste a {} (Nv.{})! Pulsa [R] para abrir tu equipo o [G] para sacarlo.",
            entry.name, entry.level
        )),
    );
    sync_party_to_player(host, player);
    true
}

fn deploy_or_recall(host: &mut dyn ServerHost, player: PlayerRef, slot: usize) {
    let Some(keys) = KEYS.get().copied() else {
        return;
    };
    let uuid = player.uuid();

    // Check if this slot is already active -> recall it!
    let existing_entity = {
        let mut st = server_state().lock().unwrap();
        let found_id = st
            .active
            .iter()
            .find(|(_, a)| a.owner == uuid && a.slot == slot)
            .map(|(&eid, a)| (eid, a.entity));
        if let Some((eid, ent)) = found_id {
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

    if let Some(ent) = existing_entity {
        let hp_now = LivingRef::new(ent).health(host);
        if let Some(pos) = ent.position(host)
            && let Some(level) = ent.level(host)
        {
            let _ = level.send_particles(
                host,
                &ParticleOptions::simple(keys.p_end_rod),
                None,
                [pos[0], pos[1] + 0.6, pos[2]],
                [0.4, 0.4, 0.4],
                0.05,
                14,
            );
        }
        let _ = ent.discard(host);
        let snap = {
            let mut st = server_state().lock().unwrap();
            if let Some(party) = st.parties.get_mut(&uuid) {
                if let Some(b) = party.get_mut(slot)
                    && let Some(h) = hp_now
                {
                    b.hp = h.clamp(1.0, b.max_hp);
                }
                party.clone()
            } else {
                Vec::new()
            }
        };
        save_party_disk(host, uuid, &snap);
        let _ = player.play_sound(host, "minecraft:entity.enderman.teleport", SoundSource::Players, 0.7, 1.4);
        let _ = player.action_bar(host, Text::literal("Animal guardado en su Esfera."));
        sync_party_to_player(host, player);
        return;
    }

    // Otherwise spawn it right in front of the player!
    let beast_opt = {
        let mut st = server_state().lock().unwrap();
        let party = st
            .parties
            .entry(uuid)
            .or_insert_with(|| load_party_disk(host, uuid));
        party.get(slot).cloned()
    };
    let Some(beast) = beast_opt else {
        let _ = player.action_bar(host, Text::literal("Ranura vacía. ¡Atrapa un animal primero!"));
        return;
    };

    let p_ent = player.entity();
    let Some(level) = p_ent.level(host) else {
        return;
    };
    let p_pos = p_ent.position(host).unwrap_or([0.0, 64.0, 0.0]);
    let rot = p_ent.rotation(host).unwrap_or([0.0, 0.0]);
    let dir = look_direction(rot[0], 0.0);
    let spawn_pos = [p_pos[0] + dir[0] * 2.2, p_pos[1] + 0.2, p_pos[2] + dir[2] * 2.2];

    let Some(spawned) = level.spawn_mob(host, &beast.species, spawn_pos, SpawnReason::Event) else {
        let _ = player.action_bar(host, Text::literal("No se pudo sacar al animal aquí."));
        return;
    };

    let mob = MobRef::new(spawned);
    let living = LivingRef::new(spawned);
    let _ = mob.set_persistence_required(host);
    let _ = spawned.set_custom_name(
        host,
        Some(Text::literal(format!("{} Nv.{}", beast.name, beast.level))),
    );
    let _ = spawned.set_custom_name_visible(host, true);
    let max_hp = living.max_health(host).unwrap_or(20.0);
    let _ = living.set_health(host, beast.hp.clamp(1.0, max_hp));

    let _ = level.send_particles(
        host,
        &ParticleOptions::simple(keys.p_happy),
        None,
        [spawn_pos[0], spawn_pos[1] + 0.8, spawn_pos[2]],
        [0.5, 0.5, 0.5],
        0.08,
        18,
    );
    let _ = player.play_sound(host, "minecraft:entity.experience_orb.pickup", SoundSource::Players, 0.9, 1.3);

    {
        let mut st = server_state().lock().unwrap();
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
                attack_cd: 0,
                forced_target: None,
            },
        );
    }
    let _ = player.action_bar(
        host,
        Text::literal(format!("¡Adelante, {} (Nv.{})!", beast.name, beast.level)),
    );
    sync_party_to_player(host, player);
}

fn order_attack_look(host: &mut dyn ServerHost, player: PlayerRef, slot: usize) {
    let p_ent = player.entity();
    let Some(level) = p_ent.level(host) else {
        return;
    };
    let eye = p_ent.eye_position(host).unwrap_or([0.0, 65.0, 0.0]);
    let rot = p_ent.rotation(host).unwrap_or([0.0, 0.0]);
    let dir = look_direction(rot[0], rot[1]);
    let to = [eye[0] + dir[0] * 24.0, eye[1] + dir[1] * 24.0, eye[2] + dir[2] * 24.0];

    let hits = level
        .ray_trace_entities(host, eye, to, 1.2, Some(p_ent))
        .unwrap_or_default();

    let uuid = player.uuid();
    let mut target_found = None;
    {
        let st = server_state().lock().unwrap();
        for hit in hits {
            if st.active.contains_key(&hit.entity.id()) {
                continue;
            }
            if let Some(k) = hit.entity.kind(host) {
                let ks = k.id(host);
                if ks != "minecraft:player" && ks != "minecraft:item" {
                    target_found = Some(hit.entity);
                    break;
                }
            }
        }
    }

    let Some(target) = target_found else {
        let _ = player.action_bar(host, Text::literal("Apunta hacia un enemigo y pulsa [V] para ordenar ataque."));
        return;
    };

    let mut assigned = false;
    {
        let mut st = server_state().lock().unwrap();
        for act in st.active.values_mut() {
            if act.owner == uuid && (act.slot == slot || !assigned) {
                act.forced_target = Some(target);
                assigned = true;
            }
        }
        if let Some(party) = st.parties.get_mut(&uuid)
            && let Some(b) = party.get_mut(slot)
        {
            b.order = BeastOrder::Attack;
        }
    }

    if assigned {
        let _ = player.play_sound(host, "minecraft:entity.wolf.ambient", SoundSource::Players, 0.9, 1.2);
        let _ = player.action_bar(host, Text::literal("⚔ ¡Orden de ATAQUE enviada a tu animal!"));
        sync_party_to_player(host, player);
    } else {
        let _ = player.action_bar(host, Text::literal("Primero saca un animal con [G] o desde [R]."));
    }
}

// --- Network Handlers ---
struct C2SHandler;
impl IPayloadHandler for C2SHandler {
    fn handle(&self, bytes: PayloadBytes, ctx: &mut dyn IPayloadContext) -> Result<(), PayloadHandleError> {
        let Ok(player) = ctx.player() else {
            return Ok(());
        };
        let Ok(host) = ctx.server_host() else {
            return Ok(());
        };
        let data = &bytes.0;
        let Some(&op) = data.first() else {
            return Ok(());
        };
        let uuid = player.uuid();
        match op {
            OP_REQUEST_SYNC => sync_party_to_player(host, player),
            OP_TOGGLE_DEPLOY => {
                if let Some(&slot) = data.get(1) {
                    deploy_or_recall(host, player, usize::from(slot));
                }
            }
            OP_SET_ORDER => {
                if let (Some(&slot), Some(&ord)) = (data.get(1), data.get(2)) {
                    let order = BeastOrder::from_u8(ord);
                    let snap = {
                        let mut st = server_state().lock().unwrap();
                        let snap = {
                            let party = st
                                .parties
                                .entry(uuid)
                                .or_insert_with(|| load_party_disk(host, uuid));
                            if let Some(b) = party.get_mut(usize::from(slot)) {
                                b.order = order;
                            }
                            party.clone()
                        };
                        if order == BeastOrder::Stay {
                            for act in st.active.values_mut() {
                                if act.owner == uuid && act.slot == usize::from(slot) {
                                    act.forced_target = None;
                                }
                            }
                        }
                        snap
                    };
                    save_party_disk(host, uuid, &snap);
                    let _ = player.action_bar(
                        host,
                        Text::literal(format!("Orden actualizada: {}", order.label())),
                    );
                    sync_party_to_player(host, player);
                }
            }
            OP_HEAL => {
                if let Some(&slot) = data.get(1) {
                    let (ok, snap, ent_opt) = {
                        let mut st = server_state().lock().unwrap();
                        let now = st.tick;
                        let ready = st.heal_cd.get(&uuid).is_none_or(|&t| now >= t);
                        if !ready {
                            (false, Vec::new(), None)
                        } else {
                            st.heal_cd.insert(uuid, now + 300); // 15s cooldown
                            let ent = st
                                .active
                                .values()
                                .find(|a| a.owner == uuid && a.slot == usize::from(slot))
                                .map(|a| a.entity);
                            let party = st
                                .parties
                                .entry(uuid)
                                .or_insert_with(|| load_party_disk(host, uuid));
                            if let Some(b) = party.get_mut(usize::from(slot)) {
                                b.hp = b.max_hp;
                            }
                            (true, party.clone(), ent)
                        }
                    };
                    if ok {
                        if let Some(ent) = ent_opt {
                            let living = LivingRef::new(ent);
                            if let Some(mh) = living.max_health(host) {
                                let _ = living.set_health(host, mh);
                            }
                        }
                        save_party_disk(host, uuid, &snap);
                        let _ = player.play_sound(
                            host,
                            "minecraft:block.beacon.power_select",
                            SoundSource::Players,
                            0.8,
                            1.4,
                        );
                        let _ = player.action_bar(host, Text::literal("💚 ¡Animal curado al 100%!"));
                        sync_party_to_player(host, player);
                    } else {
                        let _ = player.action_bar(host, Text::literal("Curación en enfriamiento (15s)."));
                    }
                }
            }
            OP_RELEASE => {
                if let Some(&slot) = data.get(1) {
                    let slot = usize::from(slot);
                    let (released, snap) = {
                        let mut st = server_state().lock().unwrap();
                        // Remove active tracking if out (leaves the animal free in the world!)
                        st.active.retain(|_, a| !(a.owner == uuid && a.slot == slot));
                        for act in st.active.values_mut() {
                            if act.owner == uuid && act.slot > slot {
                                act.slot -= 1;
                            }
                        }
                        let party = st
                            .parties
                            .entry(uuid)
                            .or_insert_with(|| load_party_disk(host, uuid));
                        if slot < party.len() {
                            let removed = party.remove(slot);
                            (Some(removed), party.clone())
                        } else {
                            (None, party.clone())
                        }
                    };
                    if let Some(b) = released {
                        save_party_disk(host, uuid, &snap);
                        let _ = player.tell(
                            host,
                            Text::literal(format!("Has liberado a {} de vuelta a la naturaleza.", b.name)),
                        );
                        sync_party_to_player(host, player);
                    }
                }
            }
            OP_ATTACK_LOOK => {
                if let Some(&slot) = data.get(1) {
                    order_attack_look(host, player, usize::from(slot));
                }
            }
            _ => {}
        }
        Ok(())
    }
}

struct S2CHandler;
impl IPayloadHandler for S2CHandler {
    fn handle(&self, bytes: PayloadBytes, _ctx: &mut dyn IPayloadContext) -> Result<(), PayloadHandleError> {
        if let Some(party) = decode_party(&bytes.0) {
            let mut cs = client_state().lock().unwrap();
            cs.party = party;
            if cs.selected >= cs.party.len() && !cs.party.is_empty() {
                cs.selected = cs.party.len() - 1;
            }
            cs.synced_once = true;
        }
        Ok(())
    }
}

// --- Client Visual GUI Layout (Smash / Pokémon Party Screen) ---
struct ScreenLayout {
    px: f32,
    py: f32,
    pw: f32,
    ph: f32,
    cards: [[f32; 4]; MAX_PARTY],
    buttons: [[f32; 4]; 7], // 0=Toggle, 1=Attack, 2=Defend, 3=Stay, 4=Heal, 5=Release, 6=Close
}

impl ScreenLayout {
    fn compute(sw: f32, sh: f32) -> Self {
        let pw = 360.0_f32.min(sw - 20.0);
        let ph = 224.0_f32.min(sh - 20.0);
        let px = ((sw - pw) * 0.5).floor();
        let py = ((sh - ph) * 0.5).floor();

        let pad = 10.0;
        let gap = 8.0;
        let cw = ((pw - pad * 2.0 - gap * 2.0) / 3.0).floor();
        let ch = 72.0;
        let mut cards = [[0.0; 4]; MAX_PARTY];
        for idx in 0..MAX_PARTY {
            let col = (idx % 3) as f32;
            let row = (idx / 3) as f32;
            cards[idx] = [
                px + pad + col * (cw + gap),
                py + 32.0 + row * (ch + gap),
                cw,
                ch,
            ];
        }

        let by1 = py + ph - 48.0;
        let by2 = py + ph - 25.0;
        let bw = ((pw - pad * 2.0 - gap * 2.0) / 3.0).floor();
        let bh = 19.0;
        let buttons = [
            [px + pad, by1, bw, bh],                     // 0: Sacar/Guardar
            [px + pad + (bw + gap), by1, bw, bh],        // 1: Atacar
            [px + pad + 2.0 * (bw + gap), by1, bw, bh],  // 2: Defender
            [px + pad, by2, bw, bh],                     // 3: Quieto
            [px + pad + (bw + gap), by2, bw, bh],        // 4: Curar
            [px + pad + 2.0 * (bw + gap), by2, bw, bh],  // 5: Liberar
            [px + pw - 22.0, py + 5.0, 17.0, 17.0],      // 6: Cerrar [X]
        ];
        Self { px, py, pw, ph, cards, buttons }
    }
}

fn hit_rect(r: [f32; 4], m: [f32; 2]) -> bool {
    m[0] >= r[0] && m[0] <= r[0] + r[2] && m[1] >= r[1] && m[1] <= r[1] + r[3]
}

fn hp_bar_color(frac: f32) -> u32 {
    if frac > 0.5 {
        0xFF38_E068
    } else if frac > 0.25 {
        0xFFFF_C83D
    } else {
        0xFFFF_4545
    }
}

// --- Mod Entrypoint ---
#[derive(Default)]
struct PokeBeasts;

#[mod_api::horizon_mod]
impl Hooks for PokeBeasts {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        r.register_key_mapping(
            KeyRegistration::new(KEY_OPEN_UI, "key.keyboard.r")
                .label("key.poke_beasts.open_ui")
                .context(KeyConflictContext::InGame),
        );
        r.register_key_mapping(
            KeyRegistration::new(KEY_TOGGLE, "key.keyboard.g")
                .label("key.poke_beasts.toggle_beast")
                .context(KeyConflictContext::InGame),
        );
        r.register_key_mapping(
            KeyRegistration::new(KEY_ATTACK, "key.keyboard.v")
                .label("key.poke_beasts.attack_cmd")
                .context(KeyConflictContext::InGame),
        );

        let mut payloads = r.payload_handlers();
        let mut reg = payloads.registrar("1");
        reg.play_to_server(PayloadId(PAYLOAD_C2S.into()), Arc::new(C2SHandler));
        reg.play_to_client(PayloadId(PAYLOAD_S2C.into()), Some(Arc::new(S2CHandler)));

        let _ = KEYS.set(Keys {
            capture_ball: r.item_key("poke_beasts:capture_ball"),
            great_ball: r.item_key("poke_beasts:great_ball"),
            master_ball: r.item_key("poke_beasts:master_ball"),
            whistle: r.item_key("poke_beasts:beast_whistle"),
            p_heart: r.particle_key("minecraft:heart"),
            p_happy: r.particle_key("minecraft:happy_villager"),
            p_crit: r.particle_key("minecraft:crit"),
            p_end_rod: r.particle_key("minecraft:end_rod"),
        });
    }

    fn player_logged_in(&self, host: &mut dyn ServerHost, event: &mut PlayerLoggedInEvent<'_>) {
        let Some(player) = host.player(event.player) else {
            return;
        };
        let Some(keys) = KEYS.get().copied() else {
            return;
        };

        let give_starter = {
            let mut st = server_state().lock().unwrap();
            ensure_starters_loaded(host, &mut st);
            let uuid = event.player;
            st.parties
                .entry(uuid)
                .or_insert_with(|| load_party_disk(host, uuid));
            if st.starters_given.insert(uuid) {
                save_starters(host, &st);
                true
            } else {
                false
            }
        };

        if give_starter {
            if let Some(balls) = ItemStack::new(keys.capture_ball, 8) {
                let _ = player.give_stack(host, balls);
            }
            if let Some(mballs) = ItemStack::new(keys.master_ball, 2) {
                let _ = player.give_stack(host, mballs);
            }
            let _ = player.give_stack(host, ItemStack::of(keys.whistle));
            let _ = player.tell(
                host,
                Text::literal("✦ PokeBeasts listo: haz Clic Derecho con una Esfera de Captura en cualquier animal. Pulsa [R] para tu interfaz 3D, [G] para sacar/guardar y [V] para ordenar ¡ATACA!"),
            );
        }
        sync_party_to_player(host, player);
    }

    fn entity_interact(
        &self,
        host: HostSide,
        event: &mut EntityInteractEvent<'_>,
    ) -> Option<InteractionResult> {
        let HostSide::Server(host) = host else {
            return None;
        };
        if event.hand != Hand::Main {
            return None;
        }
        let Some(keys) = KEYS.get().copied() else {
            return None;
        };
        let stack = event.stack?;
        let item = stack.item();
        let is_ball = item == keys.capture_ball || item == keys.great_ball || item == keys.master_ball;
        if !is_ball {
            return None;
        }
        let target = host.entity(event.entity as u32)?;
        let t_pos = target.position(host)?;
        let player = host
            .players()
            .server_players()
            .into_iter()
            .filter(|p| {
                p.inventory_slots(host)
                    .is_some_and(|slots| slots.iter().any(|(_, s)| s.item() == item))
            })
            .filter_map(|p| {
                let p_pos = p.entity().position(host)?;
                let d2 = dist_sq(p_pos, t_pos);
                (d2 <= 64.0).then_some((d2, p))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, p)| p)?;
        if try_capture_entity(host, player, target, item, item != keys.capture_ball) {
            Some(InteractionResult::SuccessServer)
        } else {
            Some(InteractionResult::Fail)
        }
    }

    fn right_click_item(&self, host: HostSide, event: &mut RightClickItemEvent<'_>) -> Flow {
        let Some(keys) = KEYS.get().copied() else {
            return Flow::Continue;
        };
        if event.click.hand != Hand::Main {
            return Flow::Continue;
        }
        let item = event.click.stack.item();

        // Whistle opens the visual GUI directly on client!
        if item == keys.whistle {
            if let HostSide::Client(chost) = host {
                let _ = chost.mod_screen_open(ID);
                let _ = chost.send_payload_to_server(
                    &PayloadId(PAYLOAD_C2S.into()),
                    PayloadBytes(vec![OP_REQUEST_SYNC]),
                );
            }
            *event.cancellation_result = InteractionResult::Success;
            return Flow::Cancel;
        }

        // Mid-range raycast capture (up to 12 blocks!) on Server when holding any Capture Ball
        let is_ball = item == keys.capture_ball || item == keys.great_ball || item == keys.master_ball;
        if !is_ball {
            return Flow::Continue;
        }
        if let HostSide::Server(shost) = host
            && let Some(player) = shost.player(event.click.player)
        {
            let p_ent = player.entity();
            if let Some(level) = p_ent.level(shost) {
                let eye = p_ent.eye_position(shost).unwrap_or([0.0; 3]);
                let rot = p_ent.rotation(shost).unwrap_or([0.0; 2]);
                let dir = look_direction(rot[0], rot[1]);
                let to = [eye[0] + dir[0] * 12.0, eye[1] + dir[1] * 12.0, eye[2] + dir[2] * 12.0];
                if let Some(hits) = level.ray_trace_entities(shost, eye, to, 0.8, Some(p_ent)) {
                    for hit in hits {
                        if let Some(k) = hit.entity.kind(shost) {
                            let ks = k.id(shost);
                            if find_species(&ks).is_some() {
                                if try_capture_entity(
                                    shost,
                                    player,
                                    hit.entity,
                                    item,
                                    item != keys.capture_ball,
                                ) {
                                    *event.cancellation_result = InteractionResult::SuccessServer;
                                    return Flow::Cancel;
                                }
                                break;
                            }
                        }
                    }
                }
            }
        }
        Flow::Continue
    }

    fn living_death(&self, host: &mut dyn ServerHost, event: &mut LivingDeathEvent<'_>) -> Flow {
        let Some(keys) = KEYS.get().copied() else {
            return Flow::Continue;
        };
        // 1. Faint protection for captured beasts (recalls safely to ball at 1 HP!)
        let fainted = {
            let mut st = server_state().lock().unwrap();
            if let Some(act) = st.active.remove(&event.entity) {
                if let Some(party) = st.parties.get_mut(&act.owner)
                    && let Some(b) = party.get_mut(act.slot)
                {
                    b.active = false;
                    b.hp = 1.0;
                    Some((act, b.name.clone(), party.clone()))
                } else {
                    None
                }
            } else {
                None
            }
        };
        if let Some((act, name, snap)) = fainted {
            let _ = act.entity.discard(host);
            save_party_disk(host, act.owner, &snap);
            if let Some(owner) = host.player(act.owner) {
                let _ = owner.tell(
                    host,
                    Text::literal(format!(
                        "¡{name} se debilitó y volvió a salvo a su Esfera! Cúralo en el menú [R]."
                    )),
                );
                sync_party_to_player(host, owner);
            }
            return Flow::Cancel;
        }

        // 2. Grant XP to any nearby active beast when an enemy dies!
        if let Some(dead_ent) = host.entity(event.entity)
            && let Some(dead_pos) = dead_ent.position(host)
        {
            let candidates: Vec<(u128, usize, EntityRef)> = {
                let st = server_state().lock().unwrap();
                st.active
                    .values()
                    .map(|a| (a.owner, a.slot, a.entity))
                    .collect()
            };
            for (owner_uuid, slot, beast_ent) in candidates {
                let Some(b_pos) = beast_ent.position(host) else {
                    continue;
                };
                if dist_sq(b_pos, dead_pos) <= 100.0 {
                    let (lvl_info, snap) = {
                        let mut st = server_state().lock().unwrap();
                        if let Some(party) = st.parties.get_mut(&owner_uuid)
                            && let Some(b) = party.get_mut(slot)
                        {
                            let up = b.grant_xp(35);
                            (Some((b.name.clone(), b.level, up)), party.clone())
                        } else {
                            (None, Vec::new())
                        }
                    };
                    if let Some((bname, new_lvl, gained)) = lvl_info {
                        save_party_disk(host, owner_uuid, &snap);
                        if gained > 0 {
                            let _ = beast_ent.set_custom_name(
                                host,
                                Some(Text::literal(format!("{bname} Nv.{new_lvl}"))),
                            );
                            let _ = LivingRef::new(beast_ent).heal(host, 99.0);
                            if let Some(lvl) = beast_ent.level(host) {
                                let _ = lvl.send_particles(
                                    host,
                                    &ParticleOptions::simple(keys.p_happy),
                                    None,
                                    [b_pos[0], b_pos[1] + 1.0, b_pos[2]],
                                    [0.6, 0.8, 0.6],
                                    0.1,
                                    25,
                                );
                            }
                            if let Some(owner) = host.player(owner_uuid) {
                                let _ = owner.play_sound(
                                    host,
                                    "minecraft:entity.player.levelup",
                                    SoundSource::Players,
                                    0.9,
                                    1.2,
                                );
                                let _ = owner.tell(
                                    host,
                                    Text::literal(format!(
                                        "✦ ¡Tu {bname} subió a Nivel {new_lvl}! (+HP y +Ataque)"
                                    )),
                                );
                            }
                        }
                        if let Some(owner) = host.player(owner_uuid) {
                            sync_party_to_player(host, owner);
                        }
                    }
                }
            }
        }
        Flow::Continue
    }

    fn level_tick_post(&self, host: HostSide, event: &mut LevelTickPostEvent) {
        let HostSide::Server(host) = host else {
            return;
        };
        let Some(keys) = KEYS.get().copied() else {
            return;
        };
        let tick = {
            let mut st = server_state().lock().unwrap();
            st.tick = st.tick.wrapping_add(1);
            st.tick
        };
        // Run AI every 4 ticks (5Hz) for smooth responsive combat with tiny CPU cost
        if !tick.is_multiple_of(4) {
            return;
        }

        let level = event.level;
        let active_list: Vec<(u32, ActiveBeast, BeastOrder, f32)> = {
            let st = server_state().lock().unwrap();
            st.active
                .iter()
                .filter_map(|(&eid, a)| {
                    let b = st.parties.get(&a.owner)?.get(a.slot)?;
                    Some((eid, a.clone(), b.order, b.atk))
                })
                .collect()
        };

        let mut dirty_owners: HashSet<u128> = HashSet::new();
        for (eid, mut act, order, atk) in active_list {
            if !host.entity_is_valid(act.entity) {
                let mut st = server_state().lock().unwrap();
                st.active.remove(&eid);
                if let Some(party) = st.parties.get_mut(&act.owner)
                    && let Some(b) = party.get_mut(act.slot)
                {
                    b.active = false;
                }
                dirty_owners.insert(act.owner);
                continue;
            }
            if act.entity.level(host) != Some(level) {
                continue;
            }
            let Some(b_pos) = act.entity.position(host) else {
                continue;
            };
            let mob = MobRef::new(act.entity);

            // Sync current HP back to party state
            if let Some(cur_hp) = LivingRef::new(act.entity).health(host) {
                let mut st = server_state().lock().unwrap();
                if let Some(party) = st.parties.get_mut(&act.owner)
                    && let Some(b) = party.get_mut(act.slot)
                    && (b.hp - cur_hp).abs() >= 0.5
                {
                    b.hp = cur_hp.clamp(1.0, b.max_hp);
                    dirty_owners.insert(act.owner);
                }
            }

            if act.attack_cd > 0 {
                act.attack_cd = act.attack_cd.saturating_sub(1);
            }

            // Clear stale forced target
            if let Some(ft) = act.forced_target
                && !host.entity_is_valid(ft)
            {
                act.forced_target = None;
            }

            // Stay mode: stop moving unless given an explicit forced target
            if order == BeastOrder::Stay && act.forced_target.is_none() {
                let _ = mob.stop(host);
                if let Some(slot_ref) = server_state().lock().unwrap().active.get_mut(&eid) {
                    *slot_ref = act;
                }
                continue;
            }

            // Find target enemy
            let mut target = act.forced_target;
            if target.is_none() {
                let scan_r = if order == BeastOrder::Attack { 16.0 } else { 9.0 };
                let min = [b_pos[0] - scan_r, b_pos[1] - 6.0, b_pos[2] - scan_r];
                let max = [b_pos[0] + scan_r, b_pos[1] + 6.0, b_pos[2] + scan_r];
                if let Some(nearby) = level.entities_in(host, min, max) {
                    let st = server_state().lock().unwrap();
                    let mut best: Option<(f64, EntityRef)> = None;
                    for e in nearby {
                        if e.id() == eid || st.active.contains_key(&e.id()) {
                            continue;
                        }
                        let Some(k) = e.kind(host) else { continue };
                        let ks = k.id(host);
                        if !is_hostile_mob(&ks) {
                            continue;
                        }
                        if let Some(ep) = e.position(host) {
                            let d = dist_sq(b_pos, ep);
                            if best.is_none_or(|(bd, _)| d < bd) {
                                best = Some((d, e));
                            }
                        }
                    }
                    target = best.map(|(_, e)| e);
                }
            }

            let owner_player = host.player(act.owner);
            let owner_ent = owner_player.map(|p| p.entity());

            if let Some(tgt) = target
                && let Some(t_pos) = tgt.position(host)
            {
                let d2 = dist_sq(b_pos, t_pos);
                let _ = mob.look_at(host, [t_pos[0], t_pos[1] + 0.8, t_pos[2]]);
                let _ = mob.move_to(host, t_pos, 1.38);
                let _ = mob.set_target(host, Some(LivingRef::new(tgt)));
                if d2 <= 7.8 && act.attack_cd == 0 {
                    let _ = tgt.hurt(host, "minecraft:mob_attack", atk, Some(act.entity), owner_ent);
                    let _ = level.send_particles(
                        host,
                        &ParticleOptions::simple(keys.p_crit),
                        None,
                        [t_pos[0], t_pos[1] + 0.9, t_pos[2]],
                        [0.35, 0.35, 0.35],
                        0.15,
                        10,
                    );
                    let _ = level.play_sound(
                        host,
                        "minecraft:entity.player.attack.strong",
                        t_pos,
                        SoundSource::Neutral,
                        0.7,
                        1.2,
                    );
                    act.attack_cd = 4; // 16 ticks (~0.8s)
                }
            } else if let Some(o_ent) = owner_ent
                && let Some(o_pos) = o_ent.position(host)
            {
                let d2 = dist_sq(b_pos, o_pos);
                if d2 > 625.0 {
                    // > 25 blocks -> teleport gently beside owner
                    let _ = act.entity.teleport_to(host, [o_pos[0] + 1.5, o_pos[1] + 0.2, o_pos[2] + 1.5], None);
                } else if d2 > 20.0 {
                    let _ = mob.move_to(host, o_pos, 1.25);
                }
            }

            if let Some(slot_ref) = server_state().lock().unwrap().active.get_mut(&eid) {
                *slot_ref = act;
            }
        }

        for owner_uuid in dirty_owners {
            if let Some(p) = host.player(owner_uuid) {
                sync_party_to_player(host, p);
            }
        }
    }

    // --- Client Keybinds, Screen Queue & HUD ---
    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        if !host.on(ID) {
            return;
        }
        // Drain pending screen button clicks
        let actions: Vec<PendingClientAction> = {
            let mut cs = client_state().lock().unwrap();
            if host.playing() && !cs.synced_once {
                cs.synced_once = true;
                cs.pending.push(PendingClientAction::SendC2S(vec![OP_REQUEST_SYNC]));
            }
            std::mem::take(&mut cs.pending)
        };
        for act in actions {
            match act {
                PendingClientAction::SendC2S(data) => {
                    let _ = host.send_payload_to_server(&PayloadId(PAYLOAD_C2S.into()), PayloadBytes(data));
                }
                PendingClientAction::OpenScreen => {
                    let _ = host.mod_screen_open(ID);
                }
                PendingClientAction::CloseScreen => {
                    host.mod_screen_close(ID);
                }
            }
        }

        let open_down = host.is_down(ID, KEY_OPEN_UI);
        let toggle_down = host.is_down(ID, KEY_TOGGLE);
        let attack_down = host.is_down(ID, KEY_ATTACK);

        let (fire_open, fire_toggle, fire_attack, sel) = {
            let mut cs = client_state().lock().unwrap();
            let fo = open_down && !cs.prev_open_key;
            let ft = toggle_down && !cs.prev_toggle_key;
            let fa = attack_down && !cs.prev_attack_key;
            cs.prev_open_key = open_down;
            cs.prev_toggle_key = toggle_down;
            cs.prev_attack_key = attack_down;
            (fo, ft, fa, cs.selected as u8)
        };

        if fire_open {
            if host.mod_screen() == Some(ID) {
                host.mod_screen_close(ID);
            } else if host.playing() && host.mod_screen_open(ID) {
                let _ = host.send_payload_to_server(
                    &PayloadId(PAYLOAD_C2S.into()),
                    PayloadBytes(vec![OP_REQUEST_SYNC]),
                );
            }
        }
        if fire_toggle && host.playing() {
            let _ = host.send_payload_to_server(
                &PayloadId(PAYLOAD_C2S.into()),
                PayloadBytes(vec![OP_TOGGLE_DEPLOY, sel]),
            );
        }
        if fire_attack && host.playing() {
            let _ = host.send_payload_to_server(
                &PayloadId(PAYLOAD_C2S.into()),
                PayloadBytes(vec![OP_ATTACK_LOOK, sel]),
            );
        }
    }

    fn render_gui_post(&self, host: &dyn ClientHost, event: &mut RenderGuiPostEvent<'_>) {
        if !host.on(ID) || !host.native_corner_shown(Corner::TopLeft) {
            return;
        }
        let (beast_opt, count) = {
            let cs = client_state().lock().unwrap();
            (cs.party.get(cs.selected).cloned(), cs.party.len())
        };
        let draw = &mut *event.draw;
        let w = 152.0;
        let h = if beast_opt.is_some() { 46.0 } else { 24.0 };
        let (x, y) = event.corners.place(Corner::TopLeft, w, h);

        // Sleek dark Smash-style HUD card
        draw.fill([x, y, w, h], 0xB812_1424);
        draw.fill([x, y, w, 2.0], 0xFFFF_C83D);

        if let Some(b) = beast_opt {
            // Live 3D miniature animal in HUD!
            let scale = find_species(&b.species).map_or(18.0, |s| s.gui_scale * 0.62);
            let _ = draw.entity(
                &GuiEntity::kind(b.species.clone()),
                GuiEntityView::new(
                    [x + 4.0, y + 5.0, x + 34.0, y + 34.0],
                    scale,
                    0.15,
                    GuiEntityLook::Turned { yaw: -25.0, pitch: 0.0 },
                ),
            );
            let status_col = if b.active { 0xFF55_FF77 } else { 0xFFAA_BBCC };
            draw.text(&format!("{} Nv.{}", b.name, b.level), [x + 38.0, y + 6.0], 0xFFFF_FFFF, true);
            draw.text(b.order.label(), [x + w - draw.text_width(b.order.label()) - 5.0, y + 6.0], b.order.color(), true);

            // HP Bar
            let frac = (b.hp / b.max_hp.max(1.0)).clamp(0.0, 1.0);
            let bx = x + 38.0;
            let by = y + 18.0;
            let bw = w - 44.0;
            draw.fill([bx, by, bw, 5.0], 0xFF28_2C3E);
            draw.fill([bx, by, bw * frac, 5.0], hp_bar_color(frac));
            draw.text(
                &format!("{:.0}/{:.0} HP  {}", b.hp, b.max_hp, if b.active { "[OUT]" } else { "[BALL]" }),
                [bx, y + 25.0],
                status_col,
                true,
            );
            draw.text("[R] Equipo  [G] Sacar  [V] Atacar", [x + 6.0, y + 36.0], 0xFFFF_D966, true);
        } else {
            draw.text(&format!("PokeBeasts ({count}/6) — [R] Equipo"), [x + 6.0, y + 8.0], 0xFFFF_D966, true);
        }
    }

    fn screen_render_post(&self, host: &dyn ClientHost, event: &mut ScreenRenderPostEvent<'_>) {
        if !host.on(ID) || host.mod_screen() != Some(ID) {
            return;
        }
        let (party, selected) = {
            let cs = client_state().lock().unwrap();
            (cs.party.clone(), cs.selected)
        };
        let draw = &mut *event.draw;
        let [sw, sh] = draw.size();
        let mouse = event.screen.mouse;
        let lay = ScreenLayout::compute(sw, sh);

        // Full-screen dim + Smash/Pokémon indigo-gold main panel
        draw.fill([0.0, 0.0, sw, sh], 0x9908_0A14);
        draw.fill_gradient([lay.px, lay.py, lay.pw, lay.ph], 0xF018_1C34, 0xF00E_1020);
        // Gold top & bottom accent borders
        draw.fill([lay.px, lay.py, lay.pw, 3.0], 0xFFFF_C83D);
        draw.fill([lay.px, lay.py + lay.ph - 2.0, lay.pw, 2.0], 0xFFFF_C83D);

        // Header bar
        draw.fill_gradient([lay.px, lay.py + 3.0, lay.pw, 22.0], 0xFF2B_2254, 0xFF1D_183D);
        draw.text(
            &format!("✦ EQUIPO POKE-BEASTS ({}/{MAX_PARTY}) ✦", party.len()),
            [lay.px + 10.0, lay.py + 10.0],
            0xFFFF_D966,
            true,
        );

        // Close [X] button
        let close_r = lay.buttons[6];
        let _ = draw.widget_button(close_r, &Text::literal("X"), hit_rect(close_r, mouse), false);

        // 6 Interactive Party Cards (2x3 grid) with LIVE 3D animals!
        for idx in 0..MAX_PARTY {
            let r = lay.cards[idx];
            let hovered = hit_rect(r, mouse);
            let is_sel = idx == selected;
            let border = if is_sel {
                0xFFFF_D700
            } else if hovered {
                0xFF7B_B8FF
            } else {
                0xFF3A_4066
            };
            draw.fill([r[0] - 1.0, r[1] - 1.0, r[2] + 2.0, r[3] + 2.0], border);
            draw.fill_gradient(r, 0xFF23_2847, 0xFF17_1B33);

            if let Some(b) = party.get(idx) {
                // Live 3D rendered animal looking at your mouse cursor!
                let scale = find_species(&b.species).map_or(22.0, |s| s.gui_scale * 0.85);
                let _ = draw.entity(
                    &GuiEntity::kind(b.species.clone()),
                    GuiEntityView::new(
                        [r[0] + 4.0, r[1] + 6.0, r[0] + 42.0, r[1] + 54.0],
                        scale,
                        0.15,
                        GuiEntityLook::At(mouse),
                    ),
                );
                let tx = r[0] + 45.0;
                draw.text(&b.name, [tx, r[1] + 7.0], 0xFFFF_FFFF, true);
                draw.text(&format!("Nv.{}  ATK {:.0}", b.level, b.atk), [tx, r[1] + 19.0], 0xFFFF_D966, true);

                // HP bar
                let hp_frac = (b.hp / b.max_hp.max(1.0)).clamp(0.0, 1.0);
                let bw = r[2] - 50.0;
                draw.fill([tx, r[1] + 32.0, bw, 5.0], 0xFF10_1322);
                draw.fill([tx, r[1] + 32.0, bw * hp_frac, 5.0], hp_bar_color(hp_frac));
                draw.text(&format!("{:.0}/{:.0}", b.hp, b.max_hp), [tx, r[1] + 39.0], 0xFFDD_E6FF, true);

                // XP bar
                let xp_frac = (b.xp as f32 / b.xp_needed().max(1) as f32).clamp(0.0, 1.0);
                draw.fill([tx, r[1] + 50.0, bw, 3.0], 0xFF10_1322);
                draw.fill([tx, r[1] + 50.0, bw * xp_frac, 3.0], 0xFF45_D8FF);

                // Status & Order footer
                let badge = if b.active { "EN CAMPO" } else { "ESFERA" };
                let bcol = if b.active { 0xFF55_FF77 } else { 0xFF99_AACC };
                draw.text(badge, [r[0] + 6.0, r[1] + 59.0], bcol, true);
                draw.text(
                    b.order.label(),
                    [r[0] + r[2] - draw.text_width(b.order.label()) - 5.0, r[1] + 59.0],
                    b.order.color(),
                    true,
                );
            } else {
                draw.text("Ranura vacía", [r[0] + 18.0, r[1] + 28.0], 0xFF66_7099, true);
                draw.text("Usa una Esfera", [r[0] + 14.0, r[1] + 40.0], 0xFF4D_5578, false);
            }
        }

        // Bottom Command Dock (6 real native buttons!)
        let has_sel = party.get(selected).is_some();
        let is_out = party.get(selected).is_some_and(|b| b.active);
        let labels = [
            if is_out { "Guardar" } else { "Sacar al campo" },
            "⚔ Atacar",
            "🛡 Defender",
            "✋ Quieto",
            "💚 Curar",
            "Liberar",
        ];
        for i in 0..6 {
            let r = lay.buttons[i];
            let _ = draw.widget_button(r, &Text::literal(labels[i]), hit_rect(r, mouse), !has_sel);
        }
    }

    fn screen_mouse_button_pressed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenMouseButtonPressedPreEvent<'_>,
    ) -> Flow {
        if !host.on(ID) || host.mod_screen() != Some(ID) || event.button != 0 {
            return Flow::Continue;
        }
        let mouse = event.screen.mouse;
        let [sw, sh] = [event.screen.rect[2], event.screen.rect[3]];
        let lay = ScreenLayout::compute(sw, sh);

        let mut cs = client_state().lock().unwrap();
        if hit_rect(lay.buttons[6], mouse) {
            cs.pending.push(PendingClientAction::CloseScreen);
            return Flow::Cancel;
        }
        for idx in 0..MAX_PARTY {
            if hit_rect(lay.cards[idx], mouse) {
                cs.selected = idx;
                return Flow::Cancel;
            }
        }
        let sel = cs.selected as u8;
        if cs.party.get(cs.selected).is_some() {
            if hit_rect(lay.buttons[0], mouse) {
                cs.pending.push(PendingClientAction::SendC2S(vec![OP_TOGGLE_DEPLOY, sel]));
                return Flow::Cancel;
            }
            if hit_rect(lay.buttons[1], mouse) {
                cs.pending.push(PendingClientAction::SendC2S(vec![OP_SET_ORDER, sel, BeastOrder::Attack as u8]));
                return Flow::Cancel;
            }
            if hit_rect(lay.buttons[2], mouse) {
                cs.pending.push(PendingClientAction::SendC2S(vec![OP_SET_ORDER, sel, BeastOrder::Defend as u8]));
                return Flow::Cancel;
            }
            if hit_rect(lay.buttons[3], mouse) {
                cs.pending.push(PendingClientAction::SendC2S(vec![OP_SET_ORDER, sel, BeastOrder::Stay as u8]));
                return Flow::Cancel;
            }
            if hit_rect(lay.buttons[4], mouse) {
                cs.pending.push(PendingClientAction::SendC2S(vec![OP_HEAL, sel]));
                return Flow::Cancel;
            }
            if hit_rect(lay.buttons[5], mouse) {
                cs.pending.push(PendingClientAction::SendC2S(vec![OP_RELEASE, sel]));
                return Flow::Cancel;
            }
        }
        Flow::Cancel
    }

    fn screen_key_pressed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenKeyPressedPreEvent<'_>,
    ) -> Flow {
        if !host.on(ID) || host.mod_screen() != Some(ID) {
            return Flow::Continue;
        }
        if event.key == "key.keyboard.r" || event.key == "key.keyboard.escape" {
            client_state()
                .lock()
                .unwrap()
                .pending
                .push(PendingClientAction::CloseScreen);
            return Flow::Cancel;
        }
        Flow::Continue
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn party_wire_round_trip() {
        let mut wolf = BeastEntry::from_species(find_species("minecraft:wolf").unwrap(), 18.0);
        wolf.active = true;
        wolf.order = BeastOrder::Attack;
        let bear = BeastEntry::from_species(find_species("minecraft:polar_bear").unwrap(), 30.0);
        let bytes = encode_party(&[wolf.clone(), bear.clone()]);
        let decoded = decode_party(&bytes).expect("decode");
        assert_eq!(decoded, vec![wolf, bear]);
    }

    #[test]
    fn persistence_line_round_trip() {
        let mut fox = BeastEntry::from_species(find_species("minecraft:fox").unwrap(), 12.0);
        fox.grant_xp(120);
        let line = fox.serialize_line();
        let parsed = BeastEntry::parse_line(&line).expect("parse");
        assert_eq!(parsed.species, fox.species);
        assert_eq!(parsed.level, fox.level);
        assert_eq!(parsed.order, fox.order);
    }

    #[test]
    fn xp_levels_up_and_scales_stats() {
        let mut b = BeastEntry::from_species(find_species("minecraft:panda").unwrap(), 20.0);
        let base_hp = b.max_hp;
        let base_atk = b.atk;
        let gained = b.grant_xp(200);
        assert!(gained >= 2);
        assert!(b.max_hp > base_hp);
        assert!(b.atk > base_atk);
        assert_eq!(b.hp, b.max_hp);
    }
}
