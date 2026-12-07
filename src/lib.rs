//! PokeBeasts v2.0 — Horizon Rust WebAssembly Mod (.hmod)
//!
//! 76+ catchable animals & monsters (including 14 brand-new custom 3D creatures),
//! ground/aquatic/flying mounts, wild monster level scaling & abilities, nightfall
//! multiplayer cinematic, 3D-projected floating health bars, Pokémon-style Healing Machine
//! block, custom weapons & Trainer/Alpha armor sets, and modern PokeTech 3D UI/HUD.

pub mod model;
pub mod net;
pub mod render3d;
pub mod server;
pub mod species;
pub mod ui;

use std::sync::Arc;

use mod_api::{
    AttackEntityEvent, CalculatePlayerTurnEvent, CameraPoseEvent, ClientHost, ClientTickPostEvent,
    ComputeFovEvent, CustomSpawnerTickEvent, EntityInteractEvent, Flow, Hand,
    HearsProjectileImpactsEvent, Hooks, Host, HostSide, IPayloadContext, IPayloadHandler,
    InteractionResult, KeyConflictContext, KeyRegistration, LevelDimension, LevelTickPostEvent,
    LivingDeathEvent, ModifyCustomSpawnersEvent, MovementInputEvent, PayloadBytes,
    PayloadHandleError, PayloadId, PlayerLoggedInEvent, PlayerLoggedOutEvent,
    ProjectileImpactEvent, ProjectileLaunchEvent, RegisterEntityRenderersEvent, Registrar,
    RegistrationContext, RenderGuiPostEvent, RenderHandEvent, RightClickBlockEvent,
    RightClickItemEvent, ScreenCharTypedPreEvent, ScreenKeyPressedPreEvent,
    ScreenMouseButtonPressedPreEvent, ScreenRenderPostEvent, ServerHost, ShaderParamsEvent,
    SpawnerKey,
};

use crate::net::{OP_REQUEST_SYNC, PAYLOAD_C2S, PAYLOAD_S2C};
use crate::server::{init_keys_from_registrar, KEYS};

pub const ID: &str = "poke_beasts";
pub const KEY_OPEN_UI: &str = "open_ui";
pub const KEY_TOGGLE: &str = "toggle_beast";
pub const KEY_ATTACK: &str = "attack_cmd";
pub const KEY_SPECIAL: &str = "special_ability";
pub const KEY_MOUNT: &str = "mount_beast";
pub const KEY_SWAP: &str = "quick_swap";
pub const KEY_MAP: &str = "world_map";
pub const KEY_DUNGEONS_CAM: &str = "dungeons_cam";
pub const KEY_SETTINGS_MENU: &str = "settings_menu";
pub const KEY_COMPENDIUM_MENU: &str = "compendium_menu";
const SPAWNER_KEY: &str = "poke_beasts:wildlife_spawner";

struct C2sHandler;
impl IPayloadHandler for C2sHandler {
    fn handle(
        &self,
        bytes: PayloadBytes,
        ctx: &mut dyn IPayloadContext,
    ) -> Result<(), PayloadHandleError> {
        let Ok(player) = ctx.player() else {
            return Ok(());
        };
        let Ok(host) = ctx.server_host() else {
            return Ok(());
        };
        server::handle_c2s_payload(host, player, &bytes.0);
        Ok(())
    }
}

struct S2cHandler;
impl IPayloadHandler for S2cHandler {
    fn handle(
        &self,
        bytes: PayloadBytes,
        _ctx: &mut dyn IPayloadContext,
    ) -> Result<(), PayloadHandleError> {
        ui::handle_s2c_payload(&bytes.0);
        Ok(())
    }
}

#[derive(Default)]
pub struct PokeBeastsMod;

#[mod_api::horizon_mod]
impl Hooks for PokeBeastsMod {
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
        r.register_key_mapping(
            KeyRegistration::new(KEY_SPECIAL, "key.keyboard.h")
                .label("key.poke_beasts.special_ability")
                .context(KeyConflictContext::InGame),
        );
        r.register_key_mapping(
            KeyRegistration::new(KEY_MOUNT, "key.keyboard.m")
                .label("key.poke_beasts.mount_beast")
                .context(KeyConflictContext::InGame),
        );
        r.register_key_mapping(
            KeyRegistration::new(KEY_SWAP, "key.keyboard.x")
                .label("key.poke_beasts.quick_swap")
                .context(KeyConflictContext::InGame),
        );
        r.register_key_mapping(
            KeyRegistration::new(KEY_MAP, "key.keyboard.n")
                .label("key.poke_beasts.world_map")
                .context(KeyConflictContext::InGame),
        );
        r.register_key_mapping(
            KeyRegistration::new(KEY_DUNGEONS_CAM, "key.keyboard.k")
                .label("key.poke_beasts.dungeons_cam")
                .context(KeyConflictContext::InGame),
        );
        r.register_key_mapping(
            KeyRegistration::new(KEY_SETTINGS_MENU, "key.keyboard.o")
                .label("key.poke_beasts.settings_menu")
                .context(KeyConflictContext::InGame),
        );
        r.register_key_mapping(
            KeyRegistration::new(KEY_COMPENDIUM_MENU, "key.keyboard.j")
                .label("key.poke_beasts.compendium_menu")
                .context(KeyConflictContext::InGame),
        );

        let mut payloads = r.payload_handlers();
        let mut reg = payloads.registrar("3");
        reg.play_to_server(PayloadId(PAYLOAD_C2S.into()), Arc::new(C2sHandler));
        reg.play_to_client(PayloadId(PAYLOAD_S2C.into()), Some(Arc::new(S2cHandler)));

        init_keys_from_registrar(r);
    }

    fn register_entity_renderers(&self, _ctx: &RegistrationContext, event: &mut RegisterEntityRenderersEvent<'_>) {
        render3d::register_all(event.renderers);
    }

    fn modify_custom_spawners(&self, _host: &dyn Host, event: &mut ModifyCustomSpawnersEvent<'_>) {
        if let Some(key) = SpawnerKey::new(SPAWNER_KEY) {
            event.spawners.add(key);
        }
    }

    fn custom_spawner_tick(&self, host: &mut dyn ServerHost, event: &mut CustomSpawnerTickEvent<'_>) {
        if event.key.as_str() == SPAWNER_KEY {
            server::on_custom_spawner_tick(host, event.dimension, event.spawn_enemies);
        }
    }

    fn player_logged_in(&self, host: &mut dyn ServerHost, event: &mut PlayerLoggedInEvent<'_>) {
        server::on_player_logged_in(host, event.player);
    }

    fn player_logged_out(&self, host: &mut dyn ServerHost, event: &mut PlayerLoggedOutEvent<'_>) {
        server::on_player_logged_out(host, event.player);
    }

    // Required by Horizon so `projectile_impact` is dispatched for thrown Capture Balls.
    fn hears_projectile_impacts(&self, _host: &dyn Host, event: &mut HearsProjectileImpactsEvent) {
        event.hears = true;
    }

    fn projectile_launch(&self, host: &mut dyn ServerHost, event: &mut ProjectileLaunchEvent<'_>) {
        server::on_projectile_launch(host, event.player, event.entity, event.kind);
    }

    fn projectile_impact(&self, host: &mut dyn ServerHost, event: &mut ProjectileImpactEvent<'_>) -> Flow {
        if server::on_projectile_impact(
            host,
            event.dimension,
            event.projectile,
            event.kind,
            event.owner,
            event.entity,
            event.at,
        ) {
            // Discard projectile so cancelling impact neither hurts the mob nor flies through it.
            if let Some(proj) = host.entity(event.projectile) {
                let _ = proj.discard(host);
            }
            return Flow::Cancel;
        }
        Flow::Continue
    }

    fn entity_interact(&self, host: HostSide, event: &mut EntityInteractEvent<'_>) -> Option<InteractionResult> {
        let HostSide::Server(shost) = host else {
            return None;
        };
        let keys = KEYS.get().copied()?;
        if event.hand != Hand::Main {
            return None;
        }
        // Right-clicking a Camp Nurse, Camp Merchant, or your own deployed PokeBeast works with any/empty hand!
        if let Some(target) = shost.entity(event.entity as u32)
            && let Some(t_pos) = target.position(shost)
            && let Some(player) = shost
                .players()
                .server_players()
                .into_iter()
                .filter_map(|p| {
                    let pp = p.entity().position(shost)?;
                    let d2 = server::dist_sq(pp, t_pos);
                    (d2 <= 49.0).then_some((d2, p))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, p)| p)
        {
            if server::on_interact_camp_npc(shost, player, target) {
                return Some(InteractionResult::SuccessServer);
            }
            let holding_consumable = event.stack.as_ref().is_some_and(|st| {
                let it = st.item();
                it == keys.xp_candy || server::is_affinity_treat(&keys, it)
            });
            if !holding_consumable && server::on_interact_own_beast(shost, player, target) {
                return Some(InteractionResult::SuccessServer);
            }
        }
        let stack = event.stack?;
        let item = stack.item();

        // Allow right-clicking your deployed beast with XP Candy or Affinity Treats!
        if item == keys.xp_candy || server::is_affinity_treat(&keys, item) {
            let target = shost.entity(event.entity as u32)?;
            let t_pos = target.position(shost)?;
            let player = shost
                .players()
                .server_players()
                .into_iter()
                .filter_map(|p| {
                    let pp = p.entity().position(shost)?;
                    let d2 = server::dist_sq(pp, t_pos);
                    (d2 <= 49.0).then_some((d2, p))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, p)| p)?;
            if server::on_right_click_custom_item(shost, player, item) {
                return Some(InteractionResult::SuccessServer);
            }
        }
        None
    }

    fn right_click_block(&self, host: HostSide, event: &mut RightClickBlockEvent<'_>) -> Flow {
        let HostSide::Server(shost) = host else {
            return Flow::Continue;
        };
        let Some(keys) = KEYS.get().copied() else {
            return Flow::Continue;
        };
        if event.click.hand != Hand::Main {
            return Flow::Continue;
        }
        let Some(player) = shost.player(event.click.player) else {
            return Flow::Continue;
        };
        let Some(level) = player.entity().level(shost) else {
            return Flow::Continue;
        };
        if let Some(state) = level.block_state(shost, event.click.pos)
            && state.block() == keys.healing_machine_block
        {
            let dim = match event.click.dimension {
                LevelDimension::Overworld => "minecraft:overworld",
                LevelDimension::Nether => "minecraft:the_nether",
                LevelDimension::End => "minecraft:the_end",
                LevelDimension::Custom(_) => "minecraft:overworld",
            };
            server::on_right_click_healing_machine(shost, player, event.click.pos, dim);
            *event.cancellation_result = InteractionResult::SuccessServer;
            return Flow::Cancel;
        }
        Flow::Continue
    }

    fn right_click_item(&self, host: HostSide, event: &mut RightClickItemEvent<'_>) -> Flow {
        if event.click.hand != Hand::Main {
            return Flow::Continue;
        }
        let item = event.click.stack.item();
        match host {
            HostSide::Client(chost) => {
                if let Some(keys) = KEYS.get().copied()
                    && (item == keys.whistle || item == keys.recipe_book)
                {
                    if item == keys.recipe_book {
                        ui::open_recipes_tab();
                    } else {
                        ui::set_screen_mode(ui::ScreenMode::Main);
                    }
                    let _ = chost.mod_screen_open(ID);
                    let _ = chost.send_payload_to_server(
                        &PayloadId(PAYLOAD_C2S.into()),
                        PayloadBytes(vec![OP_REQUEST_SYNC]),
                    );
                    *event.cancellation_result = InteractionResult::Success;
                    return Flow::Cancel;
                }
            }
            HostSide::Server(shost) => {
                if let Some(keys) = KEYS.get().copied() {
                    if item == keys.whistle || item == keys.recipe_book {
                        *event.cancellation_result = InteractionResult::SuccessServer;
                        return Flow::Cancel;
                    }
                    if let Some(player) = shost.player(event.click.player)
                        && server::on_right_click_custom_item(shost, player, item)
                    {
                        *event.cancellation_result = InteractionResult::SuccessServer;
                        return Flow::Cancel;
                    }
                }
            }
        }
        Flow::Continue
    }

    fn attack_entity(&self, host: &mut dyn ServerHost, event: &mut AttackEntityEvent<'_>) -> Flow {
        if server::on_attack_entity(host, event.entity as u32) {
            return Flow::Cancel;
        }
        Flow::Continue
    }

    fn living_death(&self, host: &mut dyn ServerHost, event: &mut LivingDeathEvent<'_>) -> Flow {
        if server::on_living_death(host, event.entity) {
            return Flow::Cancel;
        }
        Flow::Continue
    }

    fn level_tick_post(&self, host: HostSide, event: &mut LevelTickPostEvent) {
        let HostSide::Server(shost) = host else {
            return;
        };
        server::on_level_tick_post(shost, event.level);
    }

    fn client_tick_post(&self, host: &mut dyn ClientHost, _event: &mut ClientTickPostEvent) {
        ui::on_client_tick(host);
    }

    fn camera_pose(&self, host: &dyn ClientHost, event: &mut CameraPoseEvent<'_>) {
        ui::on_camera_pose(host, event);
    }

    fn compute_fov(&self, _host: &dyn ClientHost, event: &mut ComputeFovEvent) {
        ui::on_compute_fov(event);
    }

    fn render_hand(&self, _host: &dyn ClientHost, _event: &mut RenderHandEvent<'_, '_>) -> Flow {
        if ui::should_hide_first_person_hand() {
            Flow::Cancel
        } else {
            Flow::Continue
        }
    }

    fn movement_input(&self, host: &dyn ClientHost, event: &mut MovementInputEvent) {
        ui::on_movement_input(host, event);
    }

    fn calculate_player_turn(&self, _host: &dyn ClientHost, event: &mut CalculatePlayerTurnEvent) {
        ui::on_calculate_player_turn(event);
    }

    fn shader_params(&self, host: &dyn ClientHost, event: &mut ShaderParamsEvent<'_>) {
        ui::on_shader_params(host, event);
    }

    fn render_gui_post(&self, host: &dyn ClientHost, event: &mut RenderGuiPostEvent<'_>) {
        ui::render_hud_post(host, event.draw);
    }

    fn screen_render_post(&self, host: &dyn ClientHost, event: &mut ScreenRenderPostEvent<'_>) {
        if host.mod_screen() == Some(ID) {
            ui::render_screen_post(host, event.draw, event.screen.mouse);
        }
    }

    fn screen_mouse_button_pressed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenMouseButtonPressedPreEvent<'_>,
    ) -> Flow {
        if host.mod_screen() == Some(ID)
            && ui::on_screen_mouse_pressed(event.screen.mouse, event.button)
        {
            return Flow::Cancel;
        }
        Flow::Continue
    }

    fn screen_key_pressed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenKeyPressedPreEvent<'_>,
    ) -> Flow {
        if host.mod_screen() == Some(ID) && ui::on_screen_key_pressed(event.key) {
            return Flow::Cancel;
        }
        Flow::Continue
    }

    fn screen_char_typed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenCharTypedPreEvent<'_>,
    ) -> Flow {
        if host.mod_screen() == Some(ID) && ui::on_screen_char_typed(event.c) {
            return Flow::Cancel;
        }
        Flow::Continue
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{BeastEntry, BeastOrder, ServerConfig, TrainerBuffs};
    use crate::net::{
        decode_capture_cinematic, decode_nearby_bars, decode_nightfall, decode_sync_full,
        decode_vs_banner, encode_capture_cinematic, encode_nearby_bars, encode_nightfall,
        encode_sync_full, encode_vs_banner, BarRelation, CaptureCinematicPacket, NearbyBarInfo,
        NightfallPacket, PeerSummary, SyncFullPacket, VsBannerPacket,
    };
    use crate::species::{compute_catch_chance, find_species, Element, Nature, SPECIES};

    #[test]
    fn species_catalog_has_82_and_20_custom_3d_creatures() {
        assert_eq!(SPECIES.len(), 82);
        let custom_cnt = SPECIES.iter().filter(|s| s.is_custom).count();
        assert_eq!(custom_cnt, 20);
        assert!(find_species("poke_beasts:giraffe").is_some());
        assert!(find_species("poke_beasts:shark").is_some());
        assert!(find_species("poke_beasts:gorilla").is_some());
        assert!(find_species("poke_beasts:rhino").is_some());
        assert!(find_species("poke_beasts:orca").is_some());
        assert!(find_species("poke_beasts:arctic_fox").is_some());
        assert!(find_species("poke_beasts:phoenix").is_some());
        assert!(find_species("poke_beasts:crystal_dragon").is_some());
    }

    #[test]
    fn catch_chance_scales_with_hp_ball_and_trainer_cap() {
        let lion = find_species("poke_beasts:lion").unwrap();
        let full_hp = compute_catch_chance(lion, 36.0, 36.0, 0, false, 0.0);
        let low_hp = compute_catch_chance(lion, 1.0, 36.0, 0, false, 0.0);
        let master = compute_catch_chance(lion, 36.0, 36.0, 2, false, 0.0);
        assert!(low_hp > full_hp * 2.0);
        assert!((master - 1.0).abs() < 1e-6);

        let stalker = find_species("poke_beasts:shadow_stalker").unwrap();
        let std_ball = compute_catch_chance(stalker, 20.0, 46.0, 0, true, 0.0);
        let dark_ball = compute_catch_chance(stalker, 20.0, 46.0, 3, true, 0.15);
        assert!(dark_ball > std_ball * 1.8);
    }

    #[test]
    fn beast_persistence_and_leveling_roundtrip() {
        let info = find_species("poke_beasts:magma_drake").unwrap();
        let mut b = BeastEntry::from_species(info, 56.0, 19, true, Nature::Brave, "Baby=1".into());
        assert_eq!(b.rank(), 0);
        assert!(b.add_xp(1000));
        assert!(b.level >= 20);
        assert_eq!(b.rank(), 1);
        let line = b.serialize_line();
        let back = BeastEntry::parse_line(&line).expect("parse v2 line");
        assert_eq!(back.kind, b.kind);
        assert_eq!(back.shiny, true);
        assert_eq!(back.nature, Nature::Brave);
        assert_eq!(back.variant, "Baby=1");
        // Backwards compatibility with v1.0.0 8-field records
        let v1 = BeastEntry::parse_line("minecraft:wolf|Lobo|5|20|18.0|28.0|8.20|1").unwrap();
        assert_eq!(v1.level, 5);
        assert_eq!(v1.order, BeastOrder::Defend);
    }

    #[test]
    fn wire_codec_roundtrips_sync_bars_and_nightfall() {
        let info = find_species("poke_beasts:giraffe").unwrap();
        let b = BeastEntry::from_species(info, 30.0, 12, true, Nature::Swift, String::new());
        let pkt = SyncFullPacket {
            party: vec![b.clone()],
            pc: vec![b],
            bestiary_count: 14,
            caught_ids: vec!["poke_beasts:giraffe".into(), "minecraft:wolf".into()],
            buffs: TrainerBuffs {
                catch_bonus: 0.15,
                hp_mult: 1.35,
                dmg_mult: 1.35,
                speed_mult: 1.35,
                xp_mult: 1.35,
                ability_mult: 1.25,
                cd_mult: 0.80,
                resistance_aura: true,
                show_catch_pct: true,
            },
            special_cd_pct: 42,
            riding_slot: Some(0),
            peers: vec!["Pareja".into()],
            incoming_trade: "Pareja|Tigre|15".into(),
            incoming_duel: String::new(),
            duel_status: String::new(),
        };
        let bytes = encode_sync_full(&pkt);
        let decoded = decode_sync_full(&bytes).expect("decode sync");
        assert_eq!(decoded.party.len(), 1);
        assert_eq!(decoded.pc.len(), 1);
        assert_eq!(decoded.riding_slot, Some(0));
        assert_eq!(decoded.buffs.resistance_aura, true);

        let bars = vec![NearbyBarInfo {
            entity_id: 99,
            pos: [10.5, 65.2, -30.1],
            name: "Coloso Helado".into(),
            hp: 40.0,
            max_hp: 90.0,
            level: 18,
            relation: BarRelation::WildBoss,
            element: Element::Ice,
            shiny: false,
            is_rare: true,
            rank: 3,
            catch_pct: 64,
            alert: "! Tormenta Glacial".into(),
            status_mask: 0b0101,
        }];
        let b_out = decode_nearby_bars(&encode_nearby_bars(&bars)).expect("decode bars");
        assert_eq!(b_out, bars);

        let nf = NightfallPacket {
            duration_ticks: 96,
            scared_mode: true,
            players: vec![PeerSummary {
                name: "Manukex".into(),
                lead_kind: String::new(),
                lead_name: "Espada en mano".into(),
                lead_level: 0,
                lead_shiny: false,
                entity_id: 500,
                stance: 1,
                huddled: true,
            }],
        };
        let nf_out = decode_nightfall(&encode_nightfall(&nf)).expect("decode nightfall");
        assert_eq!(nf_out, nf);

        let cap = CaptureCinematicPacket {
            entity_id: 77,
            pos: [1.0, 64.0, 2.0],
            target_kind: "poke_beasts:phoenix".into(),
            target_name: "Fénix".into(),
            ball_kind: 2,
            stage: 2,
            shakes: 3,
            slot_or_pc: 4,
            shiny: true,
        };
        assert_eq!(decode_capture_cinematic(&encode_capture_cinematic(&cap)).unwrap(), cap);

        let vs = VsBannerPacket {
            left_player: "Manukex".into(),
            left_kind: "poke_beasts:lion".into(),
            left_beast: "Simba".into(),
            right_player: "Pareja".into(),
            right_kind: "poke_beasts:phoenix".into(),
            right_beast: "Fénix".into(),
        };
        assert_eq!(decode_vs_banner(&encode_vs_banner(&vs)).unwrap(), vs);
    }

    #[test]
    fn server_config_toml_roundtrip() {
        let mut cfg = ServerConfig::default();
        cfg.xp_multiplier = 2.5;
        cfg.allow_hostile_capture = false;
        let back = ServerConfig::parse_toml(&cfg.to_toml());
        assert!((back.xp_multiplier - 2.5).abs() < 1e-4);
        assert!(!back.allow_hostile_capture);
    }

    #[test]
    fn capture_ball_mapping_and_custom_body_envelope() {
        use crate::server::{ball_kind_of_thrown, custom_body_hit};
        assert_eq!(ball_kind_of_thrown("poke_beasts:thrown_capture_ball"), Some(0));
        assert_eq!(ball_kind_of_thrown("poke_beasts:thrown_great_ball"), Some(1));
        assert_eq!(ball_kind_of_thrown("poke_beasts:thrown_master_ball"), Some(2));
        assert_eq!(ball_kind_of_thrown("poke_beasts:thrown_dark_ball"), Some(3));
        assert_eq!(ball_kind_of_thrown("minecraft:snowball"), None);

        // Gorilla chest/head shot (y + 1.65) sits above wolf template hitbox (0.85) but inside custom 3D body.
        assert!(custom_body_hit([10.4, 65.65, 20.3], [10.0, 64.0, 20.0], "poke_beasts:gorilla"));
        assert!(custom_body_hit([10.0, 66.8, 20.0], [10.0, 64.0, 20.0], "poke_beasts:giraffe"));
        // Clear misses do not match.
        assert!(!custom_body_hit([13.0, 65.0, 20.0], [10.0, 64.0, 20.0], "poke_beasts:gorilla"));
        assert!(!custom_body_hit([10.0, 67.5, 20.0], [10.0, 64.0, 20.0], "poke_beasts:gorilla"));
    }

    #[test]
    fn v33_movesets_attack_anim_and_shop() {
        use crate::net::{decode_attack_anim, encode_attack_anim, AttackAnimPacket};
        use crate::server::SHOP_OFFERS;
        use crate::species::SPECIES;

        // Every single species has 4 distinct abilities in its moveset, with slot 0 == signature ability
        for sp in SPECIES {
            let ms = sp.moveset();
            assert_eq!(ms[0], sp.ability, "slot 0 mismatch for {}", sp.id);
            for i in 0..4 {
                for j in (i + 1)..4 {
                    assert_ne!(ms[i], ms[j], "duplicate move in {} moveset", sp.id);
                }
            }
        }

        // AttackAnimPacket wire roundtrip
        let pkt = AttackAnimPacket {
            entity_id: 4242,
            anim_kind: 2,
            duration_ticks: 14,
        };
        assert_eq!(decode_attack_anim(&encode_attack_anim(&pkt)).unwrap(), pkt);

        // Shop catalog non-empty and all offers have positive counts
        assert_eq!(SHOP_OFFERS.len(), 12);
        for offer in &SHOP_OFFERS {
            assert!(offer.cost_count > 0 && offer.give_count > 0);
        }
    }

    #[test]
    fn v34_traits_ivs_lv30_evolutions_and_world_map() {
        use crate::model::{BeastEntry, EVOLUTION_LEVEL};
        use crate::net::{decode_world_map, encode_world_map, MapBlip, WorldMapPacket};
        use crate::species::{BeastTrait, Nature, SPECIES};

        // All 82 species have non-empty unique Lv.30 evolution names and evolve cleanly at Lv.30!
        for sp in SPECIES {
            let evo_name = sp.evolved_name();
            assert!(!evo_name.is_empty() && evo_name != sp.name, "bad evo name for {}", sp.id);
        }
        let lion = crate::species::find_species("poke_beasts:lion").unwrap();
        let mut entry = BeastEntry::from_species_rolled(
            lion,
            40.0,
            29,
            false,
            Nature::Brave,
            String::new(),
            BeastTrait::ElementalFury,
            [15, 14, 12, 13],
        );
        assert!(!entry.evolved);
        assert_eq!(entry.iv_grade(), "S+");
        let hp_before = entry.max_hp;
        entry.level = EVOLUTION_LEVEL;
        let evo = entry.check_evolution();
        assert_eq!(evo.as_deref(), Some("León Emperador Solar"));
        assert!(entry.evolved);
        assert!(entry.max_hp > hp_before * 1.25);

        // Save-file roundtrip preserves trait, IVs, evolved and saddled state
        entry.saddled = true;
        let line = entry.serialize_line();
        let back = BeastEntry::parse_line(&line).expect("parse v34 line");
        assert_eq!(back.trait_kind, BeastTrait::ElementalFury);
        assert_eq!([back.iv_hp, back.iv_atk, back.iv_def, back.iv_spd], [15, 14, 12, 13]);
        assert!(back.evolved);
        assert!(back.saddled);

        // WorldMapPacket wire roundtrip
        let map = WorldMapPacket {
            player_x: 120,
            player_y: 68,
            player_z: -45,
            player_yaw: 90.0,
            blips: vec![MapBlip {
                x: 145,
                y: 64,
                z: -30,
                kind: 2,
                name: "Dragón de Cristal".into(),
            }],
        };
        assert_eq!(decode_world_map(&encode_world_map(&map)).unwrap(), map);
    }

    #[test]
    fn v342_mount_speeds_calibrated_and_passable_blocks() {
        use crate::server::{is_passable_non_solid, mount_base_speed};
        use crate::species::MountKind;

        let elephant = mount_base_speed("poke_beasts:elephant", MountKind::Ground, false);
        let bear = mount_base_speed("poke_beasts:bear", MountKind::Ground, false);
        let tiger = mount_base_speed("poke_beasts:tiger", MountKind::FastGround, false);
        let dragon = mount_base_speed("poke_beasts:crystal_dragon", MountKind::Flying, false);
        let shark_land = mount_base_speed("poke_beasts:shark", MountKind::Aquatic, false);
        let shark_water = mount_base_speed("poke_beasts:shark", MountKind::Aquatic, true);

        // Reasonable non-wall-clipping bounds & thematic hierarchy
        for v in [elephant, bear, tiger, dragon, shark_land, shark_water] {
            assert!((0.16..=0.40).contains(&v), "speed {v} out of safe bounds");
        }
        assert!(elephant < bear);
        assert!(bear < tiger);
        assert!(tiger < dragon);
        assert!(shark_land < shark_water);

        // Passable vs solid blocks for safe deploy & camera pullback
        assert!(is_passable_non_solid("minecraft:air"));
        assert!(is_passable_non_solid("minecraft:short_grass"));
        assert!(!is_passable_non_solid("minecraft:stone"));
        assert!(!is_passable_non_solid("minecraft:oak_fence"));
        assert!(!is_passable_non_solid("minecraft:chest"));
    }

    #[test]
    fn v350_dungeons_movement_remapping() {
        use crate::ui::remap_dungeons_movement;

        // Same yaw -> unchanged
        let (f0, s0) = remap_dungeons_movement(1.0, 0.0, 45.0, 45.0);
        assert!((f0 - 1.0).abs() < 1e-5 && s0.abs() < 1e-5);

        // Camera yaw 90 deg (-X), player yaw 0 deg (+Z): W maps to strafe -1 (-X)
        let (f1, s1) = remap_dungeons_movement(1.0, 0.0, 90.0, 0.0);
        assert!(f1.abs() < 1e-5 && (s1 + 1.0).abs() < 1e-5);

        // Camera yaw 90 deg (-X), player yaw 0 deg (+Z): A (+1 strafe) maps to forward +1 (+Z)
        let (f2, s2) = remap_dungeons_movement(0.0, 1.0, 90.0, 0.0);
        assert!((f2 - 1.0).abs() < 1e-5 && s2.abs() < 1e-5);

        // Opposite yaw (180 deg difference): W maps to -1 forward
        let (f3, s3) = remap_dungeons_movement(1.0, 0.0, 225.0, 45.0);
        assert!((f3 + 1.0).abs() < 1e-5 && s3.abs() < 1e-5);
    }

    #[test]
    fn v360_dungeons_wasd_facing_and_shortest_angle() {
        use crate::ui::{dungeons_wasd_facing_yaw, shortest_angle_step};

        // Pressing W with camera yaw 45 deg faces 45 deg
        let y_w = dungeons_wasd_facing_yaw(1.0, 0.0, 45.0);
        assert!((y_w - 45.0).abs() < 1e-3, "got {y_w}");

        // Pressing S with camera yaw 45 deg faces -135 deg (opposite)
        let y_s = dungeons_wasd_facing_yaw(-1.0, 0.0, 45.0);
        assert!((y_s + 135.0).abs() < 1e-3, "got {y_s}");

        // Shortest-arc wrap across -180 / +180 boundary
        let stepped = shortest_angle_step(170.0, -170.0, 0.5);
        assert!((stepped - 180.0).abs() < 1e-3, "got {stepped}");
    }
}
