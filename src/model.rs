//! Core persistent data models: BeastEntry (party + PC box), Bestiary, Trainer armor buffs,
//! and editable server configuration (`poke_beasts_config.toml`).

use std::collections::HashSet;

use crate::species::{
    find_species, BeastTrait, Element, MountKind, Nature, SpecialAbility, SpeciesInfo,
};

pub const MAX_PARTY: usize = 6;
pub const MAX_PC: usize = 36;
pub const MAX_LEVEL: u16 = 50;
pub const EVOLUTION_LEVEL: u16 = 30;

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
            Self::Attack => 0xFFFF_5C6C,
            Self::Defend => 0xFF38_BDF8,
            Self::Stay => 0xFFFA_CC15,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct BeastEntry {
    pub kind: String,
    pub name: String,        // Custom nickname or species Spanish name
    pub level: u16,
    pub xp: u32,
    pub hp: f32,
    pub max_hp: f32,
    pub atk: f32,
    pub order: BeastOrder,
    pub active: bool,
    pub shiny: bool,
    pub nature: Nature,
    /// Optional preserved visual variant key (e.g., "Color=14", "Variant=minecraft:tabby", "Age=-24000").
    pub variant: String,
    /// Random individual passive characteristic rolled on capture.
    pub trait_kind: BeastTrait,
    /// Random Individual Values (0..=15) rolled per animal/monster.
    pub iv_hp: u8,
    pub iv_atk: u8,
    pub iv_def: u8,
    pub iv_spd: u8,
    /// True once this beast has evolved at Level 30!
    pub evolved: bool,
    /// True when a Mount Saddle is equipped on this PokeBeast.
    pub saddled: bool,
}

impl BeastEntry {
    pub fn from_species(
        info: &SpeciesInfo,
        current_hp: f32,
        level: u16,
        shiny: bool,
        nature: Nature,
        variant: String,
    ) -> Self {
        Self::from_species_rolled(
            info,
            current_hp,
            level,
            shiny,
            nature,
            variant,
            BeastTrait::IronHeart,
            [8, 8, 8, 8],
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn from_species_rolled(
        info: &SpeciesInfo,
        current_hp: f32,
        level: u16,
        shiny: bool,
        nature: Nature,
        variant: String,
        trait_kind: BeastTrait,
        ivs: [u8; 4],
    ) -> Self {
        let lv = level.clamp(1, MAX_LEVEL);
        let evolved = lv >= EVOLUTION_LEVEL;
        let name = if evolved {
            info.evolved_name()
        } else {
            info.name.to_owned()
        };
        let mut e = Self {
            kind: info.id.to_owned(),
            name,
            level: lv,
            xp: 0,
            hp: current_hp.max(1.0),
            max_hp: info.base_hp,
            atk: info.base_atk,
            order: BeastOrder::Defend,
            active: false,
            shiny,
            nature,
            variant,
            trait_kind,
            iv_hp: ivs[0].min(15),
            iv_atk: ivs[1].min(15),
            iv_def: ivs[2].min(15),
            iv_spd: ivs[3].min(15),
            evolved,
            saddled: false,
        };
        e.recalc_stats();
        e.hp = current_hp.clamp(1.0, e.max_hp);
        e
    }

    pub fn iv_total(&self) -> u16 {
        u16::from(self.iv_hp) + u16::from(self.iv_atk) + u16::from(self.iv_def) + u16::from(self.iv_spd)
    }

    pub fn iv_grade(&self) -> &'static str {
        match self.iv_total() {
            54..=60 => "S+",
            46..=53 => "S",
            36..=45 => "A",
            24..=35 => "B",
            _ => "C",
        }
    }

    /// Triggers Level-30 Evolution if eligible, returning the new evolved form name!
    pub fn check_evolution(&mut self) -> Option<String> {
        if self.evolved || self.level < EVOLUTION_LEVEL {
            return None;
        }
        let info = find_species(&self.kind)?;
        let evo_name = info.evolved_name();
        self.evolved = true;
        if self.name == info.name {
            self.name = evo_name.clone();
        }
        self.recalc_stats();
        self.hp = self.max_hp;
        Some(evo_name)
    }

    pub fn xp_to_next(&self) -> u32 {
        50 + u32::from(self.level) * 35
    }

    /// Ascension rank: 0 = Normal, 1 = Alfa (Lv.20+), 2 = Legendario (Lv.35+).
    pub fn rank(&self) -> u8 {
        if self.level >= 35 {
            2
        } else if self.level >= 20 {
            1
        } else {
            0
        }
    }

    pub fn rank_badge(&self) -> &'static str {
        match self.rank() {
            2 => "★LEG",
            1 => "▲ALFA",
            _ => "",
        }
    }

    pub fn recalc_stats(&mut self) {
        if let Some(info) = find_species(&self.kind) {
            let lv_bonus = f32::from(self.level.saturating_sub(1));
            let shiny_mult = if self.shiny { 1.15 } else { 1.0 };
            let rank_mult = match self.rank() {
                2 => 1.25,
                1 => 1.12,
                _ => 1.0,
            };
            let evo_hp_mult = if self.evolved { 1.30 } else { 1.0 };
            let evo_atk_mult = if self.evolved { 1.28 } else { 1.0 };
            let iv_hp_mult = 0.90 + f32::from(self.iv_hp.min(15)) * 0.015;
            let iv_atk_mult = 0.90 + f32::from(self.iv_atk.min(15)) * 0.015;
            self.max_hp = ((info.base_hp + lv_bonus * 2.8)
                * self.nature.hp_mult()
                * self.trait_kind.hp_mult()
                * iv_hp_mult
                * shiny_mult
                * rank_mult
                * evo_hp_mult)
                .round();
            self.atk = (info.base_atk + lv_bonus * 0.72)
                * self.nature.atk_mult()
                * self.trait_kind.atk_mult()
                * iv_atk_mult
                * shiny_mult
                * rank_mult
                * evo_atk_mult;
            if self.hp > self.max_hp {
                self.hp = self.max_hp;
            }
        }
    }

    pub fn add_xp(&mut self, amount: u32) -> bool {
        if self.level >= MAX_LEVEL {
            return false;
        }
        self.xp = self.xp.saturating_add(amount);
        let mut leveled = false;
        while self.level < MAX_LEVEL && self.xp >= self.xp_to_next() {
            self.xp -= self.xp_to_next();
            self.level += 1;
            self.recalc_stats();
            self.hp = (self.hp + 4.0).min(self.max_hp);
            leveled = true;
        }
        leveled
    }

    pub fn element(&self) -> Element {
        find_species(&self.kind).map_or(Element::Beast, |s| s.element)
    }

    pub fn ability(&self) -> SpecialAbility {
        find_species(&self.kind).map_or(SpecialAbility::FeralBite, |s| s.ability)
    }

    pub fn mount_kind(&self) -> MountKind {
        find_species(&self.kind).map_or(MountKind::Ground, |s| s.mount)
    }

    pub fn is_fainted(&self) -> bool {
        self.hp <= 1.05
    }

    /// Clean single-line text record for disk persistence (`|` separated, sanitized).
    pub fn serialize_line(&self) -> String {
        let clean_name = self.name.replace(['|', '\n', '\r'], " ");
        let clean_var = self.variant.replace(['|', '\n', '\r'], "");
        format!(
            "{}|{}|{}|{}|{:.1}|{:.1}|{:.2}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
            self.kind,
            clean_name,
            self.level,
            self.xp,
            self.hp,
            self.max_hp,
            self.atk,
            self.order as u8,
            u8::from(self.shiny),
            self.nature as u8,
            clean_var,
            self.trait_kind as u8,
            self.iv_hp,
            self.iv_atk,
            self.iv_def,
            self.iv_spd,
            u8::from(self.evolved),
            u8::from(self.saddled),
        )
    }

    /// Backwards compatible with v1 (8 fields), v2/v3 (11 fields), and v3.4 (17 fields)!
    pub fn parse_line(line: &str) -> Option<Self> {
        let p: Vec<&str> = line.trim().split('|').collect();
        if p.len() < 8 {
            return None;
        }
        let kind = p[0].to_owned();
        let name = p[1].to_owned();
        let level = p[2].parse::<u16>().ok()?.clamp(1, MAX_LEVEL);
        let xp = p[3].parse::<u32>().ok()?;
        let hp = p[4].parse::<f32>().ok()?;
        let max_hp = p[5].parse::<f32>().ok()?.max(1.0);
        let atk = p[6].parse::<f32>().ok()?.max(1.0);
        let order = BeastOrder::from_u8(p[7].parse::<u8>().ok()?);
        let shiny = p.get(8).and_then(|s| s.parse::<u8>().ok()).unwrap_or(0) != 0;
        let nature = Nature::from_u8(p.get(9).and_then(|s| s.parse::<u8>().ok()).unwrap_or(0));
        let variant = p.get(10).map(|s| (*s).to_owned()).unwrap_or_default();
        // Deterministic fallback seed for legacy saves so old beasts get varied traits/IVs!
        let seed: u64 = kind
            .bytes()
            .chain(name.bytes())
            .fold(0x517C_C1B7u64, |acc, b| acc.wrapping_mul(31).wrapping_add(u64::from(b)));
        let trait_kind = BeastTrait::from_u8(
            p.get(11)
                .and_then(|s| s.parse::<u8>().ok())
                .unwrap_or((seed & 7) as u8),
        );
        let iv_hp = p.get(12).and_then(|s| s.parse::<u8>().ok()).unwrap_or(((seed >> 3) & 15) as u8).min(15);
        let iv_atk = p.get(13).and_then(|s| s.parse::<u8>().ok()).unwrap_or(((seed >> 7) & 15) as u8).min(15);
        let iv_def = p.get(14).and_then(|s| s.parse::<u8>().ok()).unwrap_or(((seed >> 11) & 15) as u8).min(15);
        let iv_spd = p.get(15).and_then(|s| s.parse::<u8>().ok()).unwrap_or(((seed >> 15) & 15) as u8).min(15);
        let evolved = p
            .get(16)
            .and_then(|s| s.parse::<u8>().ok())
            .map_or(level >= EVOLUTION_LEVEL, |v| v != 0);
        let saddled = p.get(17).and_then(|s| s.parse::<u8>().ok()).unwrap_or(0) != 0;
        let mut entry = Self {
            kind,
            name,
            level,
            xp,
            hp: hp.clamp(1.0, max_hp),
            max_hp,
            atk,
            order,
            active: false,
            shiny,
            nature,
            variant,
            trait_kind,
            iv_hp,
            iv_atk,
            iv_def,
            iv_spd,
            evolved,
            saddled,
        };
        entry.recalc_stats();
        Some(entry)
    }
}

/// Passive stat bonuses granted to a trainer's beasts by wearing Trainer Elite or Alpha Champion gear.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TrainerBuffs {
    pub catch_bonus: f32,    // +0.15 from Trainer Cap
    pub hp_mult: f32,        // 1.0 + 0.20 (Trainer Jacket) or +0.35 (Alpha Chest)
    pub dmg_mult: f32,       // 1.0 + 0.35 (Alpha Chest)
    pub speed_mult: f32,     // 1.0 + 0.20 (Trainer Pants) or +0.35 (Alpha Legs)
    pub xp_mult: f32,        // 1.0 + 0.20 (Trainer Boots) or +0.35 (Alpha Boots)
    pub ability_mult: f32,   // 1.0 + 0.25 (Alpha Crown)
    pub cd_mult: f32,        // 1.0 - 0.20 (Alpha Crown)
    pub resistance_aura: bool, // Alpha Boots
    pub show_catch_pct: bool,  // Trainer Cap or Alpha Crown
}

impl TrainerBuffs {
    pub fn base() -> Self {
        Self {
            catch_bonus: 0.0,
            hp_mult: 1.0,
            dmg_mult: 1.0,
            speed_mult: 1.0,
            xp_mult: 1.0,
            ability_mult: 1.0,
            cd_mult: 1.0,
            resistance_aura: false,
            show_catch_pct: false,
        }
    }

    pub fn summary_badges(&self) -> Vec<String> {
        let mut out = Vec::new();
        if self.dmg_mult > 1.01 {
            out.push(format!("+{}% ATQ", ((self.dmg_mult - 1.0) * 100.0).round() as i32));
        }
        if self.hp_mult > 1.01 {
            out.push(format!("+{}% HP", ((self.hp_mult - 1.0) * 100.0).round() as i32));
        }
        if self.speed_mult > 1.01 {
            out.push(format!("+{}% VEL", ((self.speed_mult - 1.0) * 100.0).round() as i32));
        }
        if self.xp_mult > 1.01 {
            out.push(format!("+{}% XP", ((self.xp_mult - 1.0) * 100.0).round() as i32));
        }
        if self.catch_bonus > 0.01 {
            out.push(format!("+{}% CAP", (self.catch_bonus * 100.0).round() as i32));
        }
        if self.ability_mult > 1.01 {
            out.push(format!("+{}% HAB", ((self.ability_mult - 1.0) * 100.0).round() as i32));
        }
        out
    }
}

/// Editable per-server config saved in `horizon-mod-data/poke_beasts/poke_beasts_config.toml`.
#[derive(Clone, Debug)]
pub struct ServerConfig {
    pub xp_multiplier: f32,
    pub allow_hostile_capture: bool,
    pub wild_monster_scaling: bool,
    pub wild_monster_abilities: bool,
    pub nightfall_cinematic: bool,
    pub shiny_chance: f32,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            xp_multiplier: 1.0,
            allow_hostile_capture: true,
            wild_monster_scaling: true,
            wild_monster_abilities: true,
            nightfall_cinematic: true,
            shiny_chance: 0.06,
        }
    }
}

impl ServerConfig {
    pub fn to_toml(&self) -> String {
        format!(
            "# Configuracion del servidor PokeBeasts v2.0\n\
             xp_multiplier = {:.2}\n\
             allow_hostile_capture = {}\n\
             wild_monster_scaling = {}\n\
             wild_monster_abilities = {}\n\
             nightfall_cinematic = {}\n\
             shiny_chance = {:.3}\n",
            self.xp_multiplier,
            self.allow_hostile_capture,
            self.wild_monster_scaling,
            self.wild_monster_abilities,
            self.nightfall_cinematic,
            self.shiny_chance,
        )
    }

    pub fn parse_toml(raw: &str) -> Self {
        let mut cfg = Self::default();
        for line in raw.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let (k, v) = (k.trim(), v.trim());
            match k {
                "xp_multiplier" => {
                    if let Ok(x) = v.parse::<f32>() {
                        cfg.xp_multiplier = x.clamp(0.1, 10.0);
                    }
                }
                "allow_hostile_capture" => {
                    if let Ok(b) = v.parse::<bool>() {
                        cfg.allow_hostile_capture = b;
                    }
                }
                "wild_monster_scaling" => {
                    if let Ok(b) = v.parse::<bool>() {
                        cfg.wild_monster_scaling = b;
                    }
                }
                "wild_monster_abilities" => {
                    if let Ok(b) = v.parse::<bool>() {
                        cfg.wild_monster_abilities = b;
                    }
                }
                "nightfall_cinematic" => {
                    if let Ok(b) = v.parse::<bool>() {
                        cfg.nightfall_cinematic = b;
                    }
                }
                "shiny_chance" => {
                    if let Ok(x) = v.parse::<f32>() {
                        cfg.shiny_chance = x.clamp(0.0, 1.0);
                    }
                }
                _ => {}
            }
        }
        cfg
    }
}

pub fn serialize_bestiary(set: &HashSet<String>) -> String {
    let mut list: Vec<&String> = set.iter().collect();
    list.sort();
    list.iter().map(|s| s.as_str()).collect::<Vec<_>>().join("\n")
}

pub fn parse_bestiary(raw: &str) -> HashSet<String> {
    raw.lines()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect()
}
