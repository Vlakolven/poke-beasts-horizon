//! Compact binary wire codec for PokeBeasts v2.0 C2S & S2C payloads (`poke_beasts:c2s`, `poke_beasts:s2c`).

use crate::model::{BeastEntry, BeastOrder, TrainerBuffs};
use crate::species::{Element, Nature};

pub const PAYLOAD_C2S: &str = "poke_beasts:c2s";
pub const PAYLOAD_S2C: &str = "poke_beasts:s2c";

// === C2S OpCodes ===
pub const OP_REQUEST_SYNC: u8 = 1;
pub const OP_TOGGLE_DEPLOY: u8 = 2;    // [slot]
pub const OP_SET_ORDER: u8 = 3;        // [slot, order]
pub const OP_RELEASE: u8 = 5;          // [slot]
pub const OP_ATTACK_LOOK: u8 = 6;      // [slot]
pub const OP_USE_SPECIAL: u8 = 7;      // [slot]
pub const OP_TOGGLE_MOUNT: u8 = 8;     // [slot]
pub const OP_MOUNT_INPUT: u8 = 9;      // [flags_u8, yaw_f32, pitch_f32]
pub const OP_MOVE_TO_PC: u8 = 10;      // [party_slot]
pub const OP_MOVE_FROM_PC: u8 = 11;    // [pc_slot]
pub const OP_SWAP_PARTY: u8 = 12;      // [slot_a, slot_b]
pub const OP_RENAME_BEAST: u8 = 13;    // [slot, name_str]
pub const OP_HEAL_MACHINE_START: u8 = 14; // []
pub const OP_PROPOSE_TRADE: u8 = 15;   // [my_slot, peer_idx]
pub const OP_ACCEPT_TRADE: u8 = 16;    // [my_slot]
pub const OP_DECLINE_TRADE: u8 = 17;   // []
pub const OP_CHALLENGE_DUEL: u8 = 18;  // [peer_idx]
pub const OP_ACCEPT_DUEL: u8 = 19;     // []
pub const OP_DECLINE_DUEL: u8 = 20;    // []

// Mount input bitflags
pub const MFLAG_FWD: u8 = 1 << 0;
pub const MFLAG_BACK: u8 = 1 << 1;
pub const MFLAG_LEFT: u8 = 1 << 2;
pub const MFLAG_RIGHT: u8 = 1 << 3;
pub const MFLAG_JUMP: u8 = 1 << 4;
pub const MFLAG_SNEAK: u8 = 1 << 5;
pub const MFLAG_SPRINT: u8 = 1 << 6;

// === S2C Packet Tags ===
pub const S2C_SYNC_FULL: u8 = 1;
pub const S2C_NEARBY_BARS: u8 = 2;
pub const S2C_OPEN_HEAL_MACHINE: u8 = 3;
pub const S2C_HEAL_PROGRESS: u8 = 4;
pub const S2C_NIGHTFALL_CINEMATIC: u8 = 5;
pub const S2C_TOAST: u8 = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum BarRelation {
    WildAnimal = 0,
    WildHostile = 1,
    OwnBeast = 2,
    AllyBeast = 3,
}

impl BarRelation {
    pub fn from_u8(v: u8) -> Self {
        match v {
            0 => Self::WildAnimal,
            1 => Self::WildHostile,
            2 => Self::OwnBeast,
            _ => Self::AllyBeast,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct NearbyBarInfo {
    pub entity_id: u32,
    pub pos: [f64; 3], // head anchor position in world coords
    pub name: String,
    pub hp: f32,
    pub max_hp: f32,
    pub level: u16,
    pub relation: BarRelation,
    pub element: Element,
    pub shiny: bool,
    /// 0..=100 predicted catch % (0 if not catchable).
    pub catch_pct: u8,
    /// Non-empty when a wild monster is telegraphing/using a special ability.
    pub alert: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PeerSummary {
    pub name: String,
    pub lead_kind: String,
    pub lead_name: String,
    pub lead_level: u16,
    pub lead_shiny: bool,
    pub entity_id: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SyncFullPacket {
    pub party: Vec<BeastEntry>,
    pub pc: Vec<BeastEntry>,
    pub bestiary_count: u16,
    pub caught_ids: Vec<String>,
    pub buffs: TrainerBuffs,
    pub special_cd_pct: u8, // 0 = ready, 1..=100 = remaining cooldown %
    pub riding_slot: Option<u8>,
    pub peers: Vec<String>,
    pub incoming_trade: String, // "" if none, else "PlayerName|BeastName|Lv"
    pub incoming_duel: String,  // "" if none, else "PlayerName"
    pub duel_status: String,    // "" if none, else active duel banner
}

#[derive(Clone, Debug, PartialEq)]
pub struct NightfallPacket {
    pub duration_ticks: u16,
    pub players: Vec<PeerSummary>,
}

// === Low-level binary helpers ===
pub fn put_str(buf: &mut Vec<u8>, s: &str) {
    let bytes = s.as_bytes();
    let len = bytes.len().min(u16::MAX as usize) as u16;
    buf.extend_from_slice(&len.to_le_bytes());
    buf.extend_from_slice(&bytes[..usize::from(len)]);
}

pub fn get_str(data: &[u8], i: &mut usize) -> Option<String> {
    if *i + 2 > data.len() {
        return None;
    }
    let len = u16::from_le_bytes([data[*i], data[*i + 1]]) as usize;
    *i += 2;
    if *i + len > data.len() {
        return None;
    }
    let s = String::from_utf8_lossy(&data[*i..*i + len]).into_owned();
    *i += len;
    Some(s)
}

pub fn put_u8(buf: &mut Vec<u8>, v: u8) {
    buf.push(v);
}

pub fn get_u8(data: &[u8], i: &mut usize) -> Option<u8> {
    let v = *data.get(*i)?;
    *i += 1;
    Some(v)
}

pub fn put_u16(buf: &mut Vec<u8>, v: u16) {
    buf.extend_from_slice(&v.to_le_bytes());
}

pub fn get_u16(data: &[u8], i: &mut usize) -> Option<u16> {
    if *i + 2 > data.len() {
        return None;
    }
    let v = u16::from_le_bytes([data[*i], data[*i + 1]]);
    *i += 2;
    Some(v)
}

pub fn put_u32(buf: &mut Vec<u8>, v: u32) {
    buf.extend_from_slice(&v.to_le_bytes());
}

pub fn get_u32(data: &[u8], i: &mut usize) -> Option<u32> {
    if *i + 4 > data.len() {
        return None;
    }
    let v = u32::from_le_bytes([data[*i], data[*i + 1], data[*i + 2], data[*i + 3]]);
    *i += 4;
    Some(v)
}

pub fn put_f32(buf: &mut Vec<u8>, v: f32) {
    buf.extend_from_slice(&v.to_le_bytes());
}

pub fn get_f32(data: &[u8], i: &mut usize) -> Option<f32> {
    if *i + 4 > data.len() {
        return None;
    }
    let v = f32::from_le_bytes([data[*i], data[*i + 1], data[*i + 2], data[*i + 3]]);
    *i += 4;
    Some(v)
}

pub fn put_f64(buf: &mut Vec<u8>, v: f64) {
    buf.extend_from_slice(&v.to_le_bytes());
}

pub fn get_f64(data: &[u8], i: &mut usize) -> Option<f64> {
    if *i + 8 > data.len() {
        return None;
    }
    let v = f64::from_le_bytes([
        data[*i], data[*i + 1], data[*i + 2], data[*i + 3],
        data[*i + 4], data[*i + 5], data[*i + 6], data[*i + 7],
    ]);
    *i += 8;
    Some(v)
}

fn encode_beast(buf: &mut Vec<u8>, b: &BeastEntry) {
    put_str(buf, &b.kind);
    put_str(buf, &b.name);
    put_u16(buf, b.level);
    put_u32(buf, b.xp);
    put_f32(buf, b.hp);
    put_f32(buf, b.max_hp);
    put_f32(buf, b.atk);
    put_u8(buf, b.order as u8);
    let flags = u8::from(b.active) | (u8::from(b.shiny) << 1);
    put_u8(buf, flags);
    put_u8(buf, b.nature as u8);
    put_str(buf, &b.variant);
}

fn decode_beast(data: &[u8], i: &mut usize) -> Option<BeastEntry> {
    let kind = get_str(data, i)?;
    let name = get_str(data, i)?;
    let level = get_u16(data, i)?;
    let xp = get_u32(data, i)?;
    let hp = get_f32(data, i)?;
    let max_hp = get_f32(data, i)?;
    let atk = get_f32(data, i)?;
    let order = BeastOrder::from_u8(get_u8(data, i)?);
    let flags = get_u8(data, i)?;
    let active = (flags & 1) != 0;
    let shiny = (flags & 2) != 0;
    let nature = Nature::from_u8(get_u8(data, i)?);
    let variant = get_str(data, i)?;
    Some(BeastEntry {
        kind,
        name,
        level,
        xp,
        hp,
        max_hp,
        atk,
        order,
        active,
        shiny,
        nature,
        variant,
    })
}

pub fn encode_sync_full(pkt: &SyncFullPacket) -> Vec<u8> {
    let mut buf = Vec::with_capacity(512);
    put_u8(&mut buf, S2C_SYNC_FULL);
    put_u8(&mut buf, pkt.party.len().min(255) as u8);
    for b in &pkt.party {
        encode_beast(&mut buf, b);
    }
    put_u8(&mut buf, pkt.pc.len().min(255) as u8);
    for b in &pkt.pc {
        encode_beast(&mut buf, b);
    }
    put_u16(&mut buf, pkt.bestiary_count);
    put_u16(&mut buf, pkt.caught_ids.len().min(512) as u16);
    for cid in &pkt.caught_ids {
        put_str(&mut buf, cid);
    }
    put_f32(&mut buf, pkt.buffs.catch_bonus);
    put_f32(&mut buf, pkt.buffs.hp_mult);
    put_f32(&mut buf, pkt.buffs.dmg_mult);
    put_f32(&mut buf, pkt.buffs.speed_mult);
    put_f32(&mut buf, pkt.buffs.xp_mult);
    put_f32(&mut buf, pkt.buffs.ability_mult);
    put_f32(&mut buf, pkt.buffs.cd_mult);
    let bflags = u8::from(pkt.buffs.resistance_aura) | (u8::from(pkt.buffs.show_catch_pct) << 1);
    put_u8(&mut buf, bflags);
    put_u8(&mut buf, pkt.special_cd_pct);
    put_u8(&mut buf, pkt.riding_slot.unwrap_or(255));
    put_u8(&mut buf, pkt.peers.len().min(32) as u8);
    for peer in &pkt.peers {
        put_str(&mut buf, peer);
    }
    put_str(&mut buf, &pkt.incoming_trade);
    put_str(&mut buf, &pkt.incoming_duel);
    put_str(&mut buf, &pkt.duel_status);
    buf
}

pub fn decode_sync_full(data: &[u8]) -> Option<SyncFullPacket> {
    let mut i = 1; // skip packet tag
    let pcount = usize::from(get_u8(data, &mut i)?);
    let mut party = Vec::with_capacity(pcount);
    for _ in 0..pcount {
        party.push(decode_beast(data, &mut i)?);
    }
    let pc_count = usize::from(get_u8(data, &mut i)?);
    let mut pc = Vec::with_capacity(pc_count);
    for _ in 0..pc_count {
        pc.push(decode_beast(data, &mut i)?);
    }
    let bestiary_count = get_u16(data, &mut i)?;
    let cid_count = usize::from(get_u16(data, &mut i)?);
    let mut caught_ids = Vec::with_capacity(cid_count);
    for _ in 0..cid_count {
        caught_ids.push(get_str(data, &mut i)?);
    }
    let catch_bonus = get_f32(data, &mut i)?;
    let hp_mult = get_f32(data, &mut i)?;
    let dmg_mult = get_f32(data, &mut i)?;
    let speed_mult = get_f32(data, &mut i)?;
    let xp_mult = get_f32(data, &mut i)?;
    let ability_mult = get_f32(data, &mut i)?;
    let cd_mult = get_f32(data, &mut i)?;
    let bflags = get_u8(data, &mut i)?;
    let buffs = TrainerBuffs {
        catch_bonus,
        hp_mult,
        dmg_mult,
        speed_mult,
        xp_mult,
        ability_mult,
        cd_mult,
        resistance_aura: (bflags & 1) != 0,
        show_catch_pct: (bflags & 2) != 0,
    };
    let special_cd_pct = get_u8(data, &mut i)?;
    let rslot = get_u8(data, &mut i)?;
    let riding_slot = (rslot != 255).then_some(rslot);
    let peer_cnt = usize::from(get_u8(data, &mut i)?);
    let mut peers = Vec::with_capacity(peer_cnt);
    for _ in 0..peer_cnt {
        peers.push(get_str(data, &mut i)?);
    }
    let incoming_trade = get_str(data, &mut i)?;
    let incoming_duel = get_str(data, &mut i)?;
    let duel_status = get_str(data, &mut i)?;
    Some(SyncFullPacket {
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
    })
}

pub fn encode_nearby_bars(bars: &[NearbyBarInfo]) -> Vec<u8> {
    let mut buf = Vec::with_capacity(64 + bars.len() * 48);
    put_u8(&mut buf, S2C_NEARBY_BARS);
    put_u8(&mut buf, bars.len().min(40) as u8);
    for b in bars.iter().take(40) {
        put_u32(&mut buf, b.entity_id);
        put_f64(&mut buf, b.pos[0]);
        put_f64(&mut buf, b.pos[1]);
        put_f64(&mut buf, b.pos[2]);
        put_str(&mut buf, &b.name);
        put_f32(&mut buf, b.hp);
        put_f32(&mut buf, b.max_hp);
        put_u16(&mut buf, b.level);
        put_u8(&mut buf, b.relation as u8);
        put_u8(&mut buf, b.element as u8);
        put_u8(&mut buf, u8::from(b.shiny));
        put_u8(&mut buf, b.catch_pct);
        put_str(&mut buf, &b.alert);
    }
    buf
}

pub fn decode_nearby_bars(data: &[u8]) -> Option<Vec<NearbyBarInfo>> {
    let mut i = 1;
    let count = usize::from(get_u8(data, &mut i)?);
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        let entity_id = get_u32(data, &mut i)?;
        let x = get_f64(data, &mut i)?;
        let y = get_f64(data, &mut i)?;
        let z = get_f64(data, &mut i)?;
        let name = get_str(data, &mut i)?;
        let hp = get_f32(data, &mut i)?;
        let max_hp = get_f32(data, &mut i)?;
        let level = get_u16(data, &mut i)?;
        let relation = BarRelation::from_u8(get_u8(data, &mut i)?);
        let element = Element::from_u8(get_u8(data, &mut i)?);
        let shiny = get_u8(data, &mut i)? != 0;
        let catch_pct = get_u8(data, &mut i)?;
        let alert = get_str(data, &mut i)?;
        out.push(NearbyBarInfo {
            entity_id,
            pos: [x, y, z],
            name,
            hp,
            max_hp,
            level,
            relation,
            element,
            shiny,
            catch_pct,
            alert,
        });
    }
    Some(out)
}

pub fn encode_nightfall(pkt: &NightfallPacket) -> Vec<u8> {
    let mut buf = Vec::with_capacity(128);
    put_u8(&mut buf, S2C_NIGHTFALL_CINEMATIC);
    put_u16(&mut buf, pkt.duration_ticks);
    put_u8(&mut buf, pkt.players.len().min(12) as u8);
    for p in pkt.players.iter().take(12) {
        put_str(&mut buf, &p.name);
        put_str(&mut buf, &p.lead_kind);
        put_str(&mut buf, &p.lead_name);
        put_u16(&mut buf, p.lead_level);
        put_u8(&mut buf, u8::from(p.lead_shiny));
        put_u32(&mut buf, p.entity_id);
    }
    buf
}

pub fn decode_nightfall(data: &[u8]) -> Option<NightfallPacket> {
    let mut i = 1;
    let duration_ticks = get_u16(data, &mut i)?;
    let cnt = usize::from(get_u8(data, &mut i)?);
    let mut players = Vec::with_capacity(cnt);
    for _ in 0..cnt {
        players.push(PeerSummary {
            name: get_str(data, &mut i)?,
            lead_kind: get_str(data, &mut i)?,
            lead_name: get_str(data, &mut i)?,
            lead_level: get_u16(data, &mut i)?,
            lead_shiny: get_u8(data, &mut i)? != 0,
            entity_id: get_u32(data, &mut i)?,
        });
    }
    Some(NightfallPacket {
        duration_ticks,
        players,
    })
}

pub fn encode_toast(color: u32, title: &str, subtitle: &str) -> Vec<u8> {
    let mut buf = Vec::with_capacity(64);
    put_u8(&mut buf, S2C_TOAST);
    put_u32(&mut buf, color);
    put_str(&mut buf, title);
    put_str(&mut buf, subtitle);
    buf
}

pub fn decode_toast(data: &[u8]) -> Option<(u32, String, String)> {
    let mut i = 1;
    let color = get_u32(data, &mut i)?;
    let title = get_str(data, &mut i)?;
    let subtitle = get_str(data, &mut i)?;
    Some((color, title, subtitle))
}

pub fn encode_mount_input(flags: u8, yaw: f32, pitch: f32) -> Vec<u8> {
    let mut buf = Vec::with_capacity(10);
    put_u8(&mut buf, OP_MOUNT_INPUT);
    put_u8(&mut buf, flags);
    put_f32(&mut buf, yaw);
    put_f32(&mut buf, pitch);
    buf
}

pub fn decode_mount_input(data: &[u8]) -> Option<(u8, f32, f32)> {
    let mut i = 1;
    let flags = get_u8(data, &mut i)?;
    let yaw = get_f32(data, &mut i)?;
    let pitch = get_f32(data, &mut i)?;
    Some((flags, yaw, pitch))
}

pub fn encode_rename(slot: u8, name: &str) -> Vec<u8> {
    let mut buf = Vec::with_capacity(32);
    put_u8(&mut buf, OP_RENAME_BEAST);
    put_u8(&mut buf, slot);
    put_str(&mut buf, name);
    buf
}
