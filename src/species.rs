//! Species catalog (82 catchable animals & monsters, including 20 brand-new 3D creatures),
//! elemental type chart, special abilities, mount capabilities, and natures.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Element {
    Beast = 0,
    Water = 1,
    Ice = 2,
    Fire = 3,
    Earth = 4,
    Steel = 5,
    Nature = 6,
    Air = 7,
    Shadow = 8,
    Storm = 9,
}

impl Element {
    pub fn from_u8(v: u8) -> Self {
        match v {
            0 => Self::Beast,
            1 => Self::Water,
            2 => Self::Ice,
            3 => Self::Fire,
            4 => Self::Earth,
            5 => Self::Steel,
            6 => Self::Nature,
            7 => Self::Air,
            8 => Self::Shadow,
            _ => Self::Storm,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Beast => "BESTIA",
            Self::Water => "AGUA",
            Self::Ice => "HIELO",
            Self::Fire => "FUEGO",
            Self::Earth => "TIERRA",
            Self::Steel => "ACERO",
            Self::Nature => "NATURA",
            Self::Air => "AIRE",
            Self::Shadow => "SOMBRA",
            Self::Storm => "RAYO",
        }
    }

    pub fn color(self) -> u32 {
        match self {
            Self::Beast => 0xFFE8_A850,
            Self::Water => 0xFF38_BDF8,
            Self::Ice => 0xFF7D_E8FF,
            Self::Fire => 0xFFFF_6B35,
            Self::Earth => 0xFFB8_7D4B,
            Self::Steel => 0xFFA8_B8CC,
            Self::Nature => 0xFF4A_DE80,
            Self::Air => 0xFFC4_E0FF,
            Self::Shadow => 0xFFC0_84FC,
            Self::Storm => 0xFFFACC15,
        }
    }

    /// Elemental effectiveness multiplier (1.5x super effective, 0.75x resisted, 1.0x neutral).
    pub fn multiplier_against(self, defender: Element) -> f32 {
        use Element::*;
        match (self, defender) {
            (Water, Fire | Earth)
            | (Fire, Ice | Nature | Steel)
            | (Ice, Air | Nature | Earth)
            | (Nature, Water | Earth)
            | (Earth, Fire | Steel | Storm)
            | (Storm, Water | Air)
            | (Air, Nature | Beast)
            | (Steel, Ice | Shadow)
            | (Shadow, Beast | Shadow)
            | (Beast, Shadow) => 1.5,
            (Fire, Water | Earth)
            | (Water, Nature | Ice)
            | (Ice, Fire | Steel)
            | (Nature, Fire | Air)
            | (Storm, Earth | Nature)
            | (Beast, Steel) => 0.75,
            _ => 1.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum MountKind {
    Ground = 0,
    FastGround = 1,
    Aquatic = 2,
    Flying = 3,
}

impl MountKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Ground => "Terrestre",
            Self::FastGround => "Veloz",
            Self::Aquatic => "Acuática",
            Self::Flying => "Voladora",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum StatusKind {
    Burn = 0,     // Quemado: daño de fuego por tick + llamas
    Freeze = 1,   // Congelado: lentitud extrema + copos de nieve
    Paralyze = 2, // Paralizado: aturdimiento eléctrico + chispas
    Bleed = 3,    // Sangrado: daño crítico continuo
}

impl StatusKind {
    pub const ALL: [StatusKind; 4] = [Self::Burn, Self::Freeze, Self::Paralyze, Self::Bleed];

    pub fn bit(self) -> u8 {
        1u8 << (self as u8)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Burn => "QUEM",
            Self::Freeze => "CONG",
            Self::Paralyze => "PARA",
            Self::Bleed => "SANG",
        }
    }

    pub fn color(self) -> u32 {
        match self {
            Self::Burn => 0xFF_FF6A2B,
            Self::Freeze => 0xFF_64E2FF,
            Self::Paralyze => 0xFF_FFD84A,
            Self::Bleed => 0xFF_E63956,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum SpecialAbility {
    FeralBite = 0,     // Lobo, Zorro, Tigre, Gato, Ocelote: veloz + sangrado
    SeismicSlam = 1,   // Oso Polar, Oso de Bosque, Elefante, Gólem: golpe AoE + knockback + lentitud
    RoyalRoar = 2,     // León, Jirafa, Caballo, Cabra, Ravager: rugido buff Fuerza + empuje
    VenomSwarm = 3,    // Abeja, Araña, Pez Globo, Bruja: veneno AoE
    FrostNova = 4,     // Gólem de Nieve, Coloso Helado, Pingüino, Stray: congelación AoE
    AegisShell = 5,    // Tortuga, Armadillo, Shulker: escudo Resistencia para dueño y bestia
    ZenHeal = 6,       // Capibara, Champiñaca, Vaca, Oveja, Allay: cura en área a dueño y aliados
    TidalSurge = 7,    // Tiburón, Cocodrilo, Ajolote, Delfín, Peces, Guardián: embestida acuática
    SkyDive = 8,       // Águila Real, Loro, Murciélago, Fantasma: picada aérea AoE
    ShadowBlink = 9,   // Acechador Sombrío, Enderman, Wither Skeleton, Warden: golpe sombrío + ceguera
    MagmaBreath = 10,  // Draco de Magma, Blaze, Ghast, Strider, Magma Cube: aliento ígneo AoE
    StormBolt = 11,    // Grifo de Tormenta, Creeper, Esqueleto, Pillager: descarga eléctrica en cadena
    FlameDash = 12,    // Embestida ígnea + Quemadura
    FrostFang = 13,    // Colmillo helado + Congelación
    ThunderClap = 14,  // Trueno aturdidor + Parálisis
    RazorClaw = 15,    // Garra cortante + Sangrado
    Earthquake = 16,   // Temblor terrestre AoE + empuje
    AquaJet = 17,      // Chorro acuático veloz
    GaleSlash = 18,    // Tajo huracanado AoE
    VoidPulse = 19,    // Pulso abisal sombrío + parálisis
}

impl SpecialAbility {
    pub fn name(self) -> &'static str {
        match self {
            Self::FeralBite => "Mordida Feroz",
            Self::SeismicSlam => "Golpe Sísmico",
            Self::RoyalRoar => "Rugido Real",
            Self::VenomSwarm => "Enjambre Tóxico",
            Self::FrostNova => "Tormenta Glacial",
            Self::AegisShell => "Escudo Égida",
            Self::ZenHeal => "Aura Curativa",
            Self::TidalSurge => "Frenesí Marino",
            Self::SkyDive => "Picada Celestial",
            Self::ShadowBlink => "Paso Sombrío",
            Self::MagmaBreath => "Aliento de Magma",
            Self::StormBolt => "Descarga Eléctrica",
            Self::FlameDash => "Embestida Ígnea",
            Self::FrostFang => "Colmillo Helado",
            Self::ThunderClap => "Trueno Aturdidor",
            Self::RazorClaw => "Garra Cortante",
            Self::Earthquake => "Terremoto",
            Self::AquaJet => "Chorro Acuático",
            Self::GaleSlash => "Tajo Huracán",
            Self::VoidPulse => "Pulso Abisal",
        }
    }

    pub fn cooldown_ticks(self) -> u64 {
        match self {
            Self::FeralBite | Self::TidalSurge | Self::SkyDive | Self::RazorClaw | Self::AquaJet => 120,
            Self::FlameDash | Self::FrostFang | Self::GaleSlash => 140,
            Self::VenomSwarm | Self::FrostNova | Self::StormBolt | Self::ThunderClap => 170,
            Self::SeismicSlam | Self::ShadowBlink | Self::MagmaBreath | Self::Earthquake | Self::VoidPulse => 190,
            Self::RoyalRoar | Self::AegisShell | Self::ZenHeal => 220,
        }
    }

    /// Optional combat status inflicted on hit: (StatusKind, chance 0.0..=1.0).
    pub fn status_effect(self) -> Option<(StatusKind, f32)> {
        match self {
            Self::MagmaBreath | Self::FlameDash => Some((StatusKind::Burn, 0.85)),
            Self::FrostNova | Self::FrostFang => Some((StatusKind::Freeze, 0.85)),
            Self::StormBolt | Self::ThunderClap | Self::VoidPulse => Some((StatusKind::Paralyze, 0.80)),
            Self::FeralBite | Self::RazorClaw | Self::VenomSwarm => Some((StatusKind::Bleed, 0.85)),
            _ => None,
        }
    }

    /// 3D attack animation kind: 0=Lunge/Bite, 1=Slash/Wing, 2=Slam, 3=Breath/Roar.
    pub fn anim_kind(self) -> u8 {
        match self {
            Self::FeralBite | Self::TidalSurge | Self::FlameDash | Self::FrostFang | Self::AquaJet => 0,
            Self::SkyDive | Self::ShadowBlink | Self::RazorClaw | Self::GaleSlash => 1,
            Self::SeismicSlam | Self::Earthquake | Self::ThunderClap => 2,
            Self::RoyalRoar | Self::VenomSwarm | Self::FrostNova | Self::AegisShell
            | Self::ZenHeal | Self::MagmaBreath | Self::StormBolt | Self::VoidPulse => 3,
        }
    }

    pub fn color(self) -> u32 {
        match self {
            Self::MagmaBreath | Self::FlameDash => 0xFF_FF6A2B,
            Self::FrostNova | Self::FrostFang => 0xFF_64E2FF,
            Self::StormBolt | Self::ThunderClap => 0xFF_FFD84A,
            Self::FeralBite | Self::RazorClaw | Self::VenomSwarm => 0xFF_E63956,
            Self::TidalSurge | Self::AquaJet => 0xFF_38BDF8,
            Self::SkyDive | Self::GaleSlash => 0xFF_93C5FD,
            Self::ShadowBlink | Self::VoidPulse => 0xFF_A855F7,
            Self::SeismicSlam | Self::Earthquake => 0xFF_D97706,
            Self::ZenHeal => 0xFF_4ADE80,
            Self::AegisShell => 0xFF_94A3B8,
            Self::RoyalRoar => 0xFF_FBBF24,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Nature {
    Balanced = 0, // Equilibrada
    Brave = 1,    // Valiente (+15% ATQ)
    Sturdy = 2,   // Firme (+15% HP)
    Swift = 3,    // Veloz (+15% VEL)
    Fierce = 4,   // Feroz (+12% ATQ, +10% Hab)
    Guardian = 5, // Guardián (+12% HP, -10% daño recibido)
}

impl Nature {
    pub fn from_u8(v: u8) -> Self {
        match v % 6 {
            0 => Self::Balanced,
            1 => Self::Brave,
            2 => Self::Sturdy,
            3 => Self::Swift,
            4 => Self::Fierce,
            _ => Self::Guardian,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Balanced => "Equilibrada",
            Self::Brave => "Valiente (+ATQ)",
            Self::Sturdy => "Firme (+HP)",
            Self::Swift => "Veloz (+VEL)",
            Self::Fierce => "Feroz (+HAB)",
            Self::Guardian => "Guardián (+DEF)",
        }
    }

    pub fn atk_mult(self) -> f32 {
        match self {
            Self::Brave => 1.15,
            Self::Fierce => 1.12,
            _ => 1.0,
        }
    }

    pub fn hp_mult(self) -> f32 {
        match self {
            Self::Sturdy => 1.15,
            Self::Guardian => 1.12,
            _ => 1.0,
        }
    }

    pub fn speed_mult(self) -> f32 {
        match self {
            Self::Swift => 1.15,
            _ => 1.0,
        }
    }
}

/// Random individual passive characteristic rolled on every captured animal/monster!
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum BeastTrait {
    IronHeart = 0,     // Corazón Férreo (+12% DEF/HP)
    NaturalHunter = 1, // Cazador Nato (+15% ATQ)
    SwiftSpirit = 2,   // Espíritu Veloz (+15% VEL)
    Regenerator = 3,   // Regenerador (Cura pasiva +2 HP)
    ElementalFury = 4, // Furia Elemental (+18% Daño Hab.)
    ThickHide = 5,     // Piel Dura (+14% HP)
    LuckyStar = 6,     // Estrella Afortunada (+25% XP)
    AlphaAura = 7,     // Aura Suprema (+8% ATQ y HP)
}

impl BeastTrait {
    pub fn from_u8(v: u8) -> Self {
        match v % 8 {
            0 => Self::IronHeart,
            1 => Self::NaturalHunter,
            2 => Self::SwiftSpirit,
            3 => Self::Regenerator,
            4 => Self::ElementalFury,
            5 => Self::ThickHide,
            6 => Self::LuckyStar,
            _ => Self::AlphaAura,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::IronHeart => "Corazón Férreo",
            Self::NaturalHunter => "Cazador Nato",
            Self::SwiftSpirit => "Espíritu Veloz",
            Self::Regenerator => "Regenerador",
            Self::ElementalFury => "Furia Elemental",
            Self::ThickHide => "Piel Dura",
            Self::LuckyStar => "Estrella Afortunada",
            Self::AlphaAura => "Aura Suprema",
        }
    }

    pub fn desc(self) -> &'static str {
        match self {
            Self::IronHeart => "+12% Resistencia",
            Self::NaturalHunter => "+15% Ataque físico",
            Self::SwiftSpirit => "+15% Velocidad",
            Self::Regenerator => "Cura lenta en combate",
            Self::ElementalFury => "+18% Daño habilidades",
            Self::ThickHide => "+14% Vida máxima",
            Self::LuckyStar => "+25% XP al combatir",
            Self::AlphaAura => "+8% Todas las stats",
        }
    }

    pub fn hp_mult(self) -> f32 {
        match self {
            Self::ThickHide => 1.14,
            Self::IronHeart => 1.12,
            Self::AlphaAura => 1.08,
            _ => 1.0,
        }
    }

    pub fn atk_mult(self) -> f32 {
        match self {
            Self::NaturalHunter => 1.15,
            Self::AlphaAura => 1.08,
            _ => 1.0,
        }
    }

    pub fn ability_mult(self) -> f32 {
        match self {
            Self::ElementalFury => 1.18,
            Self::AlphaAura => 1.08,
            _ => 1.0,
        }
    }

    pub fn speed_mult(self) -> f32 {
        match self {
            Self::SwiftSpirit => 1.15,
            Self::AlphaAura => 1.08,
            _ => 1.0,
        }
    }

    pub fn xp_mult(self) -> f32 {
        match self {
            Self::LuckyStar => 1.25,
            _ => 1.0,
        }
    }
}

pub struct SpeciesInfo {
    pub id: &'static str,
    pub name: &'static str,
    pub base_hp: f32,
    pub base_atk: f32,
    pub gui_scale: f32,
    pub element: Element,
    pub ability: SpecialAbility,
    pub mount: MountKind,
    pub is_monster: bool,
    pub is_ranged: bool,
    pub is_custom: bool,
    /// Base catch rate at full HP with standard Capture Ball (0.10 .. 0.70).
    pub catch_rate: f32,
}

impl SpeciesInfo {
    /// Unique Level-30 Evolution form name for EVERY capturable species (all 82!).
    pub fn evolved_name(&self) -> String {
        let custom = match self.id {
            "poke_beasts:giraffe" => Some("Jirafa Solar"),
            "poke_beasts:forest_bear" => Some("Oso Guardián Ancestral"),
            "poke_beasts:lion" => Some("León Emperador Solar"),
            "poke_beasts:tiger" => Some("Tigre Sagrado"),
            "poke_beasts:crocodile" => Some("Cocodrilo Leviatán"),
            "poke_beasts:shark" => Some("Tiburón Megalodón"),
            "poke_beasts:eagle" => Some("Águila Soberana"),
            "poke_beasts:capybara" => Some("Capibara Zen Emperador"),
            "poke_beasts:elephant" => Some("Elefante Coloso Real"),
            "poke_beasts:penguin" => Some("Pingüino Monarca Glacial"),
            "poke_beasts:gorilla" => Some("Gorila Titán Espalda-Plata"),
            "poke_beasts:rhino" => Some("Rinoceronte Acorazado"),
            "poke_beasts:orca" => Some("Orca Abisal Suprema"),
            "poke_beasts:arctic_fox" => Some("Zorro Ártico Nueve-Colas"),
            "poke_beasts:phoenix" => Some("Fénix Inmortal Celestial"),
            "poke_beasts:shadow_stalker" => Some("Espectro Soberano Abisal"),
            "poke_beasts:magma_drake" => Some("Draco Volcánico Prime"),
            "poke_beasts:frost_golem" => Some("Coloso Glacial Eterno"),
            "poke_beasts:storm_griffin" => Some("Grifo de la Tempestad"),
            "poke_beasts:crystal_dragon" => Some("Dragón de Cristal Astral"),
            "minecraft:wolf" => Some("Lobo Fenrir"),
            "minecraft:cat" => Some("Pantera Real"),
            "minecraft:ocelot" => Some("Jaguar Dorado"),
            "minecraft:fox" => Some("Zorro Espíritu"),
            "minecraft:chicken" => Some("Gallo Celestial"),
            "minecraft:cow" => Some("Toro Colosal"),
            "minecraft:sheep" => Some("Carnero Dorado"),
            "minecraft:pig" => Some("Jabalí Imperial"),
            "minecraft:horse" => Some("Pegaso Real"),
            "minecraft:polar_bear" => Some("Oso Polar Titán"),
            "minecraft:creeper" => Some("Creeper Supernova"),
            "minecraft:zombie" => Some("Señor No-Muerto"),
            "minecraft:skeleton" => Some("Arquero Espectral"),
            "minecraft:spider" => Some("Arácnido Abisal"),
            "minecraft:enderman" => Some("Monarca del Vacío"),
            "minecraft:blaze" => Some("Señor de la Llama"),
            "minecraft:warden" => Some("Guardián Primordial"),
            _ => None,
        };
        if let Some(n) = custom {
            return n.to_owned();
        }
        let suffix = match self.element {
            Element::Fire => "Ígneo",
            Element::Water => "Abisal",
            Element::Ice => "Glacial",
            Element::Nature => "Ancestral",
            Element::Earth => "Titán",
            Element::Storm => "Tormenta",
            Element::Air => "Celestial",
            Element::Steel => "Acorazado",
            Element::Shadow => "Sombrío",
            Element::Beast => "Supremo",
        };
        format!("{} {}", self.name, suffix)
    }

    /// 4-move combat kit for this species: Slot 0 is its signature ability, Slots 1..3 are
    /// distinct elemental/role abilities.
    pub fn moveset(&self) -> [SpecialAbility; 4] {
        use Element::*;
        use SpecialAbility::*;
        let pool: [SpecialAbility; 6] = match self.element {
            Fire => [MagmaBreath, FlameDash, RazorClaw, RoyalRoar, Earthquake, AegisShell],
            Water => [TidalSurge, AquaJet, FrostFang, ZenHeal, AegisShell, GaleSlash],
            Ice => [FrostNova, FrostFang, SeismicSlam, AegisShell, GaleSlash, RazorClaw],
            Nature => [VenomSwarm, ZenHeal, RazorClaw, Earthquake, AegisShell, FeralBite],
            Earth => [SeismicSlam, Earthquake, AegisShell, RoyalRoar, FeralBite, RazorClaw],
            Storm => [StormBolt, ThunderClap, GaleSlash, SkyDive, RazorClaw, RoyalRoar],
            Air => [SkyDive, GaleSlash, ThunderClap, RazorClaw, ZenHeal, RoyalRoar],
            Steel => [AegisShell, SeismicSlam, RazorClaw, ThunderClap, RoyalRoar, Earthquake],
            Shadow => [ShadowBlink, VoidPulse, FeralBite, VenomSwarm, RazorClaw, GaleSlash],
            Beast => [FeralBite, RazorClaw, RoyalRoar, SeismicSlam, FlameDash, ZenHeal],
        };
        let mut out = [self.ability; 4];
        let mut idx = 1usize;
        for cand in pool {
            if idx >= 4 {
                break;
            }
            if !out[..idx].contains(&cand) {
                out[idx] = cand;
                idx += 1;
            }
        }
        out
    }

    /// True if this species triggers the Nearby Rare/Boss Radar when spotted in the wild.
    pub fn is_rare(&self) -> bool {
        self.catch_rate <= 0.24 || (self.is_custom && self.is_monster)
    }
}

macro_rules! sp {
    ($id:expr, $name:expr, $hp:expr, $atk:expr, $sc:expr, $el:ident, $ab:ident, $mt:ident, $mon:expr, $rng:expr, $cus:expr, $cr:expr) => {
        SpeciesInfo {
            id: $id,
            name: $name,
            base_hp: $hp,
            base_atk: $atk,
            gui_scale: $sc,
            element: Element::$el,
            ability: SpecialAbility::$ab,
            mount: MountKind::$mt,
            is_monster: $mon,
            is_ranged: $rng,
            is_custom: $cus,
            catch_rate: $cr,
        }
    };
}

pub const SPECIES: &[SpeciesInfo] = &[
    // === 15 BRAND-NEW CUSTOM 3D ANIMALS ===
    sp!("poke_beasts:giraffe", "Jirafa", 38.0, 7.0, 14.0, Nature, RoyalRoar, FastGround, false, false, true, 0.35),
    sp!("poke_beasts:forest_bear", "Oso de Bosque", 46.0, 8.5, 17.0, Earth, SeismicSlam, Ground, false, false, true, 0.30),
    sp!("poke_beasts:lion", "León", 36.0, 9.0, 20.0, Beast, RoyalRoar, FastGround, false, false, true, 0.30),
    sp!("poke_beasts:tiger", "Tigre", 34.0, 9.5, 20.0, Beast, FeralBite, FastGround, false, false, true, 0.30),
    sp!("poke_beasts:crocodile", "Cocodrilo", 40.0, 8.5, 20.0, Water, TidalSurge, Aquatic, false, false, true, 0.32),
    sp!("poke_beasts:shark", "Tiburón", 42.0, 9.5, 18.0, Water, TidalSurge, Aquatic, false, false, true, 0.28),
    sp!("poke_beasts:eagle", "Águila Real", 26.0, 7.5, 26.0, Air, SkyDive, Flying, false, true, true, 0.34),
    sp!("poke_beasts:capybara", "Capibara", 30.0, 5.5, 25.0, Nature, ZenHeal, Aquatic, false, false, true, 0.45),
    sp!("poke_beasts:elephant", "Elefante", 64.0, 10.5, 12.0, Earth, SeismicSlam, Ground, false, false, true, 0.24),
    sp!("poke_beasts:penguin", "Pingüino", 24.0, 6.0, 28.0, Ice, FrostNova, Aquatic, false, true, true, 0.48),
    sp!("poke_beasts:gorilla", "Gorila", 52.0, 10.5, 16.0, Earth, SeismicSlam, Ground, false, false, true, 0.26),
    sp!("poke_beasts:rhino", "Rinoceronte", 58.0, 10.0, 15.0, Steel, SeismicSlam, FastGround, false, false, true, 0.24),
    sp!("poke_beasts:orca", "Orca", 50.0, 10.5, 15.0, Water, TidalSurge, Aquatic, false, false, true, 0.24),
    sp!("poke_beasts:arctic_fox", "Zorro Ártico", 26.0, 7.5, 28.0, Ice, FrostNova, FastGround, false, false, true, 0.36),
    sp!("poke_beasts:phoenix", "Fénix", 48.0, 11.0, 18.0, Fire, MagmaBreath, Flying, false, true, true, 0.16),

    // === 5 BRAND-NEW CUSTOM 3D MONSTERS ===
    sp!("poke_beasts:shadow_stalker", "Acechador Sombrío", 46.0, 10.0, 16.0, Shadow, ShadowBlink, FastGround, true, false, true, 0.18),
    sp!("poke_beasts:magma_drake", "Draco de Magma", 56.0, 11.0, 15.0, Fire, MagmaBreath, Flying, true, true, true, 0.15),
    sp!("poke_beasts:frost_golem", "Coloso Helado", 68.0, 11.5, 13.0, Ice, FrostNova, Ground, true, true, true, 0.15),
    sp!("poke_beasts:storm_griffin", "Grifo de Tormenta", 52.0, 10.5, 16.0, Storm, StormBolt, Flying, true, true, true, 0.16),
    sp!("poke_beasts:crystal_dragon", "Dragón de Cristal", 74.0, 13.0, 13.0, Ice, FrostNova, Flying, true, true, true, 0.12),

    // === 38 VANILLA ANIMALS (incl. Polar Bear, Fish, Bats, Dolphins, Allays, Golems!) ===
    sp!("minecraft:wolf", "Lobo", 22.0, 6.0, 28.0, Beast, FeralBite, FastGround, false, false, false, 0.50),
    sp!("minecraft:fox", "Zorro", 18.0, 5.5, 30.0, Beast, FeralBite, FastGround, false, false, false, 0.50),
    sp!("minecraft:polar_bear", "Oso Polar", 38.0, 8.0, 18.0, Ice, SeismicSlam, Ground, false, false, false, 0.34),
    sp!("minecraft:panda", "Panda", 30.0, 7.0, 20.0, Nature, SeismicSlam, Ground, false, false, false, 0.38),
    sp!("minecraft:cat", "Gato", 16.0, 5.0, 32.0, Beast, FeralBite, FastGround, false, false, false, 0.55),
    sp!("minecraft:ocelot", "Ocelote", 18.0, 5.5, 30.0, Beast, FeralBite, FastGround, false, false, false, 0.45),
    sp!("minecraft:horse", "Caballo", 32.0, 6.5, 16.0, Beast, RoyalRoar, FastGround, false, false, false, 0.45),
    sp!("minecraft:donkey", "Burro", 28.0, 6.0, 18.0, Earth, RoyalRoar, FastGround, false, false, false, 0.50),
    sp!("minecraft:mule", "Mula", 30.0, 6.2, 17.0, Earth, RoyalRoar, FastGround, false, false, false, 0.48),
    sp!("minecraft:llama", "Llama", 26.0, 6.0, 17.0, Air, RoyalRoar, Ground, false, true, false, 0.48),
    sp!("minecraft:camel", "Camello", 38.0, 7.0, 14.0, Earth, RoyalRoar, FastGround, false, false, false, 0.40),
    sp!("minecraft:goat", "Cabra", 22.0, 7.0, 24.0, Earth, RoyalRoar, FastGround, false, false, false, 0.48),
    sp!("minecraft:cow", "Vaca", 24.0, 5.2, 20.0, Nature, ZenHeal, Ground, false, false, false, 0.60),
    sp!("minecraft:mooshroom", "Champiñaca", 28.0, 6.0, 20.0, Nature, ZenHeal, Ground, false, false, false, 0.42),
    sp!("minecraft:sheep", "Oveja", 20.0, 4.8, 22.0, Nature, ZenHeal, Ground, false, false, false, 0.62),
    sp!("minecraft:pig", "Cerdo", 20.0, 5.0, 25.0, Beast, FeralBite, FastGround, false, false, false, 0.62),
    sp!("minecraft:chicken", "Gallina", 14.0, 4.2, 36.0, Air, SkyDive, Flying, false, false, false, 0.68),
    sp!("minecraft:rabbit", "Conejo", 14.0, 4.5, 38.0, Beast, FeralBite, FastGround, false, false, false, 0.60),
    sp!("minecraft:bee", "Abeja", 16.0, 6.0, 34.0, Nature, VenomSwarm, Flying, false, true, false, 0.52),
    sp!("minecraft:frog", "Rana", 18.0, 5.2, 36.0, Water, TidalSurge, Aquatic, false, false, false, 0.56),
    sp!("minecraft:turtle", "Tortuga", 36.0, 5.5, 24.0, Water, AegisShell, Aquatic, false, false, false, 0.45),
    sp!("minecraft:axolotl", "Ajolote", 22.0, 6.2, 34.0, Water, TidalSurge, Aquatic, false, true, false, 0.48),
    sp!("minecraft:parrot", "Loro", 16.0, 5.0, 36.0, Air, SkyDive, Flying, false, true, false, 0.54),
    sp!("minecraft:armadillo", "Armadillo", 28.0, 5.5, 32.0, Earth, AegisShell, Ground, false, false, false, 0.52),
    sp!("minecraft:sniffer", "Sniffer", 42.0, 7.5, 13.0, Nature, SeismicSlam, Ground, false, false, false, 0.34),
    sp!("minecraft:iron_golem", "Gólem de Hierro", 68.0, 11.5, 13.0, Steel, SeismicSlam, Ground, false, false, false, 0.22),
    sp!("minecraft:snow_golem", "Gólem de Nieve", 24.0, 6.0, 18.0, Ice, FrostNova, Ground, false, true, false, 0.55),
    sp!("minecraft:cod", "Bacalao", 14.0, 4.5, 36.0, Water, TidalSurge, Aquatic, false, true, false, 0.65),
    sp!("minecraft:salmon", "Salmón", 16.0, 5.0, 34.0, Water, TidalSurge, Aquatic, false, true, false, 0.62),
    sp!("minecraft:tropical_fish", "Pez Tropical", 14.0, 4.8, 38.0, Water, ZenHeal, Aquatic, false, true, false, 0.65),
    sp!("minecraft:pufferfish", "Pez Globo", 18.0, 6.2, 34.0, Water, VenomSwarm, Aquatic, false, true, false, 0.52),
    sp!("minecraft:dolphin", "Delfín", 30.0, 7.0, 22.0, Water, TidalSurge, Aquatic, false, true, false, 0.40),
    sp!("minecraft:squid", "Calamar", 20.0, 5.0, 22.0, Water, ShadowBlink, Aquatic, false, true, false, 0.55),
    sp!("minecraft:glow_squid", "Calamar Brillante", 22.0, 5.5, 22.0, Water, ZenHeal, Aquatic, false, true, false, 0.50),
    sp!("minecraft:bat", "Murciélago", 16.0, 5.2, 34.0, Shadow, SkyDive, Flying, false, true, false, 0.54),
    sp!("minecraft:allay", "Allay", 24.0, 5.5, 34.0, Air, ZenHeal, Flying, false, true, false, 0.42),
    sp!("minecraft:strider", "Strider", 30.0, 6.5, 20.0, Fire, MagmaBreath, Ground, false, false, false, 0.42),
    sp!("minecraft:happy_ghast", "Ghast Feliz", 44.0, 7.5, 10.0, Air, SkyDive, Flying, false, true, false, 0.35),

    // === 24 VANILLA HOSTILE MONSTERS (all catchable — best with Dark Ball or Master Ball!) ===
    sp!("minecraft:zombie", "Zombi", 26.0, 6.5, 22.0, Shadow, FeralBite, Ground, true, false, false, 0.28),
    sp!("minecraft:husk", "Zombi Momificado", 28.0, 7.0, 22.0, Earth, FeralBite, Ground, true, false, false, 0.26),
    sp!("minecraft:drowned", "Ahogado", 26.0, 6.8, 22.0, Water, TidalSurge, Aquatic, true, true, false, 0.26),
    sp!("minecraft:skeleton", "Esqueleto", 24.0, 7.2, 22.0, Shadow, StormBolt, Ground, true, true, false, 0.26),
    sp!("minecraft:stray", "Esqueleto Glacial", 24.0, 7.2, 22.0, Ice, FrostNova, Ground, true, true, false, 0.24),
    sp!("minecraft:bogged", "Esqueleto Pantanoso", 24.0, 7.2, 22.0, Nature, VenomSwarm, Ground, true, true, false, 0.24),
    sp!("minecraft:creeper", "Creeper", 26.0, 9.0, 22.0, Storm, StormBolt, Ground, true, false, false, 0.22),
    sp!("minecraft:spider", "Araña", 22.0, 6.5, 24.0, Nature, VenomSwarm, FastGround, true, false, false, 0.28),
    sp!("minecraft:cave_spider", "Araña de Cueva", 20.0, 7.0, 28.0, Nature, VenomSwarm, FastGround, true, false, false, 0.25),
    sp!("minecraft:enderman", "Enderman", 44.0, 9.5, 15.0, Shadow, ShadowBlink, FastGround, true, false, false, 0.18),
    sp!("minecraft:witch", "Bruja", 30.0, 7.5, 20.0, Shadow, VenomSwarm, Ground, true, true, false, 0.22),
    sp!("minecraft:slime", "Slime", 24.0, 6.0, 24.0, Nature, SeismicSlam, Ground, true, false, false, 0.30),
    sp!("minecraft:magma_cube", "Cubo de Magma", 28.0, 7.5, 24.0, Fire, MagmaBreath, Ground, true, false, false, 0.24),
    sp!("minecraft:blaze", "Blaze", 32.0, 8.8, 20.0, Fire, MagmaBreath, Flying, true, true, false, 0.20),
    sp!("minecraft:ghast", "Ghast", 38.0, 9.5, 10.0, Fire, MagmaBreath, Flying, true, true, false, 0.18),
    sp!("minecraft:phantom", "Fantasma", 26.0, 8.0, 24.0, Shadow, SkyDive, Flying, true, false, false, 0.22),
    sp!("minecraft:pillager", "Saqueador", 28.0, 7.5, 22.0, Steel, StormBolt, Ground, true, true, false, 0.24),
    sp!("minecraft:vindicator", "Vindicador", 34.0, 9.5, 22.0, Steel, FeralBite, FastGround, true, false, false, 0.20),
    sp!("minecraft:evoker", "Invocador", 34.0, 9.0, 22.0, Shadow, ShadowBlink, Ground, true, true, false, 0.18),
    sp!("minecraft:ravager", "Devastador", 72.0, 12.0, 12.0, Steel, SeismicSlam, FastGround, true, false, false, 0.14),
    sp!("minecraft:wither_skeleton", "Esqueleto Wither", 36.0, 9.5, 18.0, Shadow, ShadowBlink, Ground, true, false, false, 0.18),
    sp!("minecraft:hoglin", "Hoglin", 42.0, 9.0, 18.0, Fire, RoyalRoar, FastGround, true, false, false, 0.22),
    sp!("minecraft:guardian", "Guardián", 36.0, 8.5, 22.0, Water, TidalSurge, Aquatic, true, true, false, 0.20),
    sp!("minecraft:warden", "Warden", 95.0, 14.5, 12.0, Shadow, SeismicSlam, Ground, true, true, false, 0.08),
];

pub fn find_species(kind: &str) -> Option<&'static SpeciesInfo> {
    SPECIES.iter().find(|s| s.id == kind)
}

pub fn is_hostile_mob(kind: &str) -> bool {
    if let Some(sp) = find_species(kind) {
        return sp.is_monster;
    }
    matches!(
        kind,
        "minecraft:vex"
            | "minecraft:silverfish"
            | "minecraft:endermite"
            | "minecraft:piglin_brute"
            | "minecraft:zoglin"
            | "minecraft:zombified_piglin"
            | "minecraft:elder_guardian"
            | "minecraft:shulker"
            | "minecraft:breeze"
            | "minecraft:creaking"
    )
}

/// Wild hostile mob element lookup for elemental chart against enemies.
pub fn element_of(kind: &str) -> Element {
    find_species(kind).map_or(Element::Shadow, |s| s.element)
}

/// Capture probability in `[0.05, 1.0]` based on species base rate, remaining HP ratio,
/// ball multiplier, night/monster Dark Ball bonus, and Trainer Cap bonus.
pub fn compute_catch_chance(
    info: &SpeciesInfo,
    hp: f32,
    max_hp: f32,
    ball_kind: u8, // 0=Capture, 1=Great, 2=Master, 3=Dark
    is_night: bool,
    trainer_catch_bonus: f32,
) -> f32 {
    if ball_kind == 2 {
        return 1.0; // Master Ball always 100%!
    }
    let hp_ratio = (hp / max_hp.max(1.0)).clamp(0.0, 1.0);
    // Weakening target up to 1 HP multiplies catch rate by up to 2.4x!
    let weaken_mult = 1.0 + (1.0 - hp_ratio) * 1.4;
    let ball_mult = match ball_kind {
        1 => 1.70,
        3 => {
            if info.is_monster || is_night {
                2.25
            } else {
                1.10
            }
        }
        _ => 1.0,
    };
    let raw = info.catch_rate * weaken_mult * ball_mult + trainer_catch_bonus;
    raw.clamp(0.06, 0.98)
}
