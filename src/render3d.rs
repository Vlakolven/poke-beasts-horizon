//! Custom animated 3D voxel renderers for all 14 brand-new PokeBeasts animals & monsters.
//! Works automatically BOTH in the 3D world AND inside the 3D PokeTech GUI (`DrawContext::entity`)!

use std::sync::Arc;

use mod_api::{
    BlockEntityDrawContext, CubeFace, EntityRenderState, EntityRenderer, EntityRenderers,
};

#[derive(Clone, Copy)]
enum CreatureShape {
    Giraffe,
    ForestBear,
    Lion,
    Tiger,
    Crocodile,
    Shark,
    Eagle,
    Capybara,
    Elephant,
    Penguin,
    ShadowStalker,
    MagmaDrake,
    FrostGolem,
    StormGriffin,
}

struct CreatureRenderer {
    shape: CreatureShape,
}

pub fn register_all(renderers: &mut dyn EntityRenderers) {
    let entries: &[(&str, CreatureShape)] = &[
        ("poke_beasts:giraffe", CreatureShape::Giraffe),
        ("poke_beasts:forest_bear", CreatureShape::ForestBear),
        ("poke_beasts:lion", CreatureShape::Lion),
        ("poke_beasts:tiger", CreatureShape::Tiger),
        ("poke_beasts:crocodile", CreatureShape::Crocodile),
        ("poke_beasts:shark", CreatureShape::Shark),
        ("poke_beasts:eagle", CreatureShape::Eagle),
        ("poke_beasts:capybara", CreatureShape::Capybara),
        ("poke_beasts:elephant", CreatureShape::Elephant),
        ("poke_beasts:penguin", CreatureShape::Penguin),
        ("poke_beasts:shadow_stalker", CreatureShape::ShadowStalker),
        ("poke_beasts:magma_drake", CreatureShape::MagmaDrake),
        ("poke_beasts:frost_golem", CreatureShape::FrostGolem),
        ("poke_beasts:storm_griffin", CreatureShape::StormGriffin),
    ];
    for &(id, shape) in entries {
        renderers.register(id.to_owned(), Arc::new(CreatureRenderer { shape }));
    }
}

fn tex_all(sprite: &str) -> [Option<CubeFace<'_>>; 6] {
    let f = Some(CubeFace::new(sprite).with_uv([0.0, 0.0, 16.0, 16.0]));
    [f; 6]
}

fn tex_head<'a>(body: &'a str, face: &'a str) -> [Option<CubeFace<'a>>; 6] {
    let b = Some(CubeFace::new(body).with_uv([0.0, 0.0, 16.0, 16.0]));
    let f = Some(CubeFace::new(face).with_uv([0.0, 0.0, 16.0, 16.0]));
    // [down, up, north(-Z front!), south(+Z), west(-X), east(+X)]
    [b, b, f, b, b, b]
}

fn draw_box(
    draw: &mut dyn BlockEntityDrawContext,
    from: [f32; 3],
    to: [f32; 3],
    sprite: &str,
    tint: u32,
) {
    draw.cube(from, to, tex_all(sprite), tint);
}

fn draw_head_box(
    draw: &mut dyn BlockEntityDrawContext,
    from: [f32; 3],
    to: [f32; 3],
    body: &str,
    face: &str,
    tint: u32,
) {
    draw.cube(from, to, tex_head(body, face), tint);
}

fn draw_swing_limb(
    draw: &mut dyn BlockEntityDrawContext,
    pivot_texels: [f32; 3],
    angle_deg: f32,
    axis: [f32; 3],
    from: [f32; 3],
    to: [f32; 3],
    sprite: &str,
    tint: u32,
) {
    draw.push();
    let pivot_blocks = [
        pivot_texels[0] / 16.0,
        pivot_texels[1] / 16.0,
        pivot_texels[2] / 16.0,
    ];
    draw.rotate_about(axis, angle_deg, pivot_blocks);
    draw_box(draw, from, to, sprite, tint);
    draw.pop();
}

impl EntityRenderer for CreatureRenderer {
    fn submit(
        &self,
        entity: &EntityRenderState,
        draw: &mut dyn BlockEntityDrawContext,
    ) -> Result<(), String> {
        let Some(liv) = entity.living else {
            return Ok(());
        };

        draw.push();

        // Standard living entity transform: rotate so -Z is forward, apply scale & death tip-over
        let body_rot = liv.body_rot;
        draw.rotate_about([0.0, 1.0, 0.0], 180.0 - body_rot, [0.0; 3]);
        if liv.death_time > 0.0 {
            let tip = ((liv.death_time / 20.0).min(1.0)).sqrt() * 90.0;
            draw.rotate_about([0.0, 0.0, 1.0], tip, [0.0; 3]);
        }
        let s = (liv.scale * liv.age_scale).clamp(0.3, 4.0);
        if (s - 1.0).abs() > 0.001 {
            draw.scale([s, s, s]);
        }

        let tint = if liv.has_red_overlay { 0xFF6666 } else { 0xFFFFFF };
        let leg_swing = (liv.walk_animation_pos * 0.6662).cos() * 38.0 * liv.walk_animation_speed;
        let head_yaw = -liv.y_rot.clamp(-60.0, 60.0);
        let head_pitch = liv.x_rot.clamp(-45.0, 45.0);
        let age = entity.age;
        let idle_bob = (age * 0.08).sin() * 0.4;

        match self.shape {
            CreatureShape::Giraffe => {
                let fur = "poke_beasts:block/mob_giraffe_fur";
                let face = "poke_beasts:block/mob_giraffe_face";
                let horn = "poke_beasts:block/mob_bear_fur";
                // 4 tall slender legs (18 texels high!)
                draw_swing_limb(draw, [-4.0, 18.0, -7.0], leg_swing, [1.0, 0.0, 0.0], [-5.5, 0.0, -8.5], [-2.5, 18.0, -5.5], fur, tint);
                draw_swing_limb(draw, [4.0, 18.0, -7.0], -leg_swing, [1.0, 0.0, 0.0], [2.5, 0.0, -8.5], [5.5, 18.0, -5.5], fur, tint);
                draw_swing_limb(draw, [-4.0, 18.0, 7.0], -leg_swing, [1.0, 0.0, 0.0], [-5.5, 0.0, 5.5], [-2.5, 18.0, 8.5], fur, tint);
                draw_swing_limb(draw, [4.0, 18.0, 7.0], leg_swing, [1.0, 0.0, 0.0], [2.5, 0.0, 5.5], [5.5, 18.0, 8.5], fur, tint);
                // Spotted body
                draw_box(draw, [-6.0, 16.0, -10.0], [6.0, 27.0, 10.0], fur, tint);
                // Long graceful neck
                draw_box(draw, [-3.0, 25.0, -12.0], [3.0, 46.0, -6.0], fur, tint);
                // Head + snout + ossicone horns
                draw.push();
                draw.rotate_about([0.0, 1.0, 0.0], head_yaw, [0.0, 45.0 / 16.0, -9.0 / 16.0]);
                draw.rotate_about([1.0, 0.0, 0.0], head_pitch * 0.5, [0.0, 45.0 / 16.0, -9.0 / 16.0]);
                draw_head_box(draw, [-3.5, 44.0, -14.0], [3.5, 50.0, -6.0], fur, face, tint);
                draw_box(draw, [-2.5, 44.5, -18.5], [2.5, 48.0, -14.0], fur, tint);
                draw_box(draw, [-2.8, 50.0, -9.5], [-1.3, 53.5, -8.0], horn, tint);
                draw_box(draw, [1.3, 50.0, -9.5], [2.8, 53.5, -8.0], horn, tint);
                draw.pop();
                // Swishing tail
                draw_swing_limb(draw, [0.0, 24.0, 10.0], (age * 0.14).sin() * 18.0, [0.0, 0.0, 1.0], [-1.0, 14.0, 10.0], [1.0, 24.0, 12.0], horn, tint);
            }

            CreatureShape::ForestBear => {
                let fur = "poke_beasts:block/mob_bear_fur";
                let face = "poke_beasts:block/mob_bear_face";
                // Bulky thick legs
                draw_swing_limb(draw, [-5.5, 10.0, -7.0], leg_swing, [1.0, 0.0, 0.0], [-8.0, 0.0, -9.5], [-3.0, 10.0, -4.5], fur, tint);
                draw_swing_limb(draw, [5.5, 10.0, -7.0], -leg_swing, [1.0, 0.0, 0.0], [3.0, 0.0, -9.5], [8.0, 10.0, -4.5], fur, tint);
                draw_swing_limb(draw, [-5.5, 10.0, 8.0], -leg_swing, [1.0, 0.0, 0.0], [-8.0, 0.0, 5.5], [-3.0, 10.0, 10.5], fur, tint);
                draw_swing_limb(draw, [5.5, 10.0, 8.0], leg_swing, [1.0, 0.0, 0.0], [3.0, 0.0, 5.5], [8.0, 10.0, 10.5], fur, tint);
                // Heavy bear torso & hump
                draw_box(draw, [-8.5, 8.0, -11.0], [8.5, 22.0, 12.0], fur, tint);
                draw_box(draw, [-7.5, 21.0, -9.5], [7.5, 24.5, 1.0], fur, tint);
                // Head + snout + round ears
                draw.push();
                draw.rotate_about([0.0, 1.0, 0.0], head_yaw, [0.0, 17.0 / 16.0, -11.0 / 16.0]);
                draw.rotate_about([1.0, 0.0, 0.0], head_pitch * 0.5, [0.0, 17.0 / 16.0, -11.0 / 16.0]);
                draw_head_box(draw, [-5.5, 12.0, -19.0], [5.5, 21.5, -10.5], fur, face, tint);
                draw_box(draw, [-3.0, 12.5, -23.0], [3.0, 16.5, -19.0], face, tint);
                draw_box(draw, [-6.0, 21.0, -14.0], [-3.5, 23.5, -11.5], fur, tint);
                draw_box(draw, [3.5, 21.0, -14.0], [6.0, 23.5, -11.5], fur, tint);
                draw.pop();
            }

            CreatureShape::Lion => {
                let fur = "poke_beasts:block/mob_lion_fur";
                let mane = "poke_beasts:block/mob_lion_mane";
                let face = "poke_beasts:block/mob_lion_face";
                draw_swing_limb(draw, [-4.0, 10.0, -6.5], leg_swing, [1.0, 0.0, 0.0], [-5.8, 0.0, -8.3], [-2.2, 10.0, -4.7], fur, tint);
                draw_swing_limb(draw, [4.0, 10.0, -6.5], -leg_swing, [1.0, 0.0, 0.0], [2.2, 0.0, -8.3], [5.8, 10.0, -4.7], fur, tint);
                draw_swing_limb(draw, [-4.0, 10.0, 7.0], -leg_swing, [1.0, 0.0, 0.0], [-5.8, 0.0, 5.2], [-2.2, 10.0, 8.8], fur, tint);
                draw_swing_limb(draw, [4.0, 10.0, 7.0], leg_swing, [1.0, 0.0, 0.0], [2.2, 0.0, 5.2], [5.8, 10.0, 8.8], fur, tint);
                draw_box(draw, [-5.5, 9.0, -9.5], [5.5, 18.0, 9.5], fur, tint);
                // Royal shaggy mane + face
                draw.push();
                draw.rotate_about([0.0, 1.0, 0.0], head_yaw, [0.0, 15.0 / 16.0, -9.5 / 16.0]);
                draw.rotate_about([1.0, 0.0, 0.0], head_pitch * 0.5, [0.0, 15.0 / 16.0, -9.5 / 16.0]);
                draw_box(draw, [-7.2, 10.0, -14.0], [7.2, 23.0, -7.5], mane, tint);
                draw_head_box(draw, [-4.5, 12.0, -17.5], [4.5, 20.0, -12.0], fur, face, tint);
                draw_box(draw, [-2.5, 12.5, -20.5], [2.5, 16.0, -17.5], fur, tint);
                draw.pop();
                // Tail with dark tuft
                draw_swing_limb(draw, [0.0, 16.0, 9.5], (age * 0.16).sin() * 20.0, [0.0, 1.0, 0.0], [-1.0, 11.0, 9.5], [1.0, 13.0, 19.0], fur, tint);
                draw_swing_limb(draw, [0.0, 16.0, 9.5], (age * 0.16).sin() * 20.0, [0.0, 1.0, 0.0], [-2.0, 10.0, 18.5], [2.0, 14.0, 22.0], mane, tint);
            }

            CreatureShape::Tiger => {
                let fur = "poke_beasts:block/mob_tiger_fur";
                let face = "poke_beasts:block/mob_tiger_face";
                draw_swing_limb(draw, [-4.0, 10.0, -7.0], leg_swing * 1.15, [1.0, 0.0, 0.0], [-5.8, 0.0, -8.8], [-2.2, 10.0, -5.2], fur, tint);
                draw_swing_limb(draw, [4.0, 10.0, -7.0], -leg_swing * 1.15, [1.0, 0.0, 0.0], [2.2, 0.0, -8.8], [5.8, 10.0, -5.2], fur, tint);
                draw_swing_limb(draw, [-4.0, 10.0, 7.5], -leg_swing * 1.15, [1.0, 0.0, 0.0], [-5.8, 0.0, 5.7], [-2.2, 10.0, 9.3], fur, tint);
                draw_swing_limb(draw, [4.0, 10.0, 7.5], leg_swing * 1.15, [1.0, 0.0, 0.0], [2.2, 0.0, 5.7], [5.8, 10.0, 9.3], fur, tint);
                draw_box(draw, [-5.2, 9.0, -10.5], [5.2, 17.5, 10.5], fur, tint);
                draw.push();
                draw.rotate_about([0.0, 1.0, 0.0], head_yaw, [0.0, 15.0 / 16.0, -10.5 / 16.0]);
                draw.rotate_about([1.0, 0.0, 0.0], head_pitch * 0.5, [0.0, 15.0 / 16.0, -10.5 / 16.0]);
                draw_head_box(draw, [-4.5, 11.5, -18.0], [4.5, 19.5, -10.0], fur, face, tint);
                draw_box(draw, [-2.5, 12.0, -21.0], [2.5, 15.5, -18.0], fur, tint);
                draw_box(draw, [-4.5, 19.5, -13.0], [-2.5, 22.0, -11.0], fur, tint);
                draw_box(draw, [2.5, 19.5, -13.0], [4.5, 22.0, -11.0], fur, tint);
                draw.pop();
                draw_swing_limb(draw, [0.0, 15.0, 10.5], (age * 0.18).sin() * 22.0, [0.0, 1.0, 0.0], [-1.2, 12.5, 10.5], [1.2, 15.0, 23.0], fur, tint);
            }

            CreatureShape::Crocodile => {
                let sc = "poke_beasts:block/mob_croc_scales";
                let face = "poke_beasts:block/mob_croc_face";
                // Splayed low legs
                draw_swing_limb(draw, [-6.0, 4.5, -7.0], leg_swing, [1.0, 0.0, 0.0], [-9.5, 0.0, -9.0], [-5.5, 5.0, -5.0], sc, tint);
                draw_swing_limb(draw, [6.0, 4.5, -7.0], -leg_swing, [1.0, 0.0, 0.0], [5.5, 0.0, -9.0], [9.5, 5.0, -5.0], sc, tint);
                draw_swing_limb(draw, [-6.0, 4.5, 8.0], -leg_swing, [1.0, 0.0, 0.0], [-9.5, 0.0, 6.0], [-5.5, 5.0, 10.0], sc, tint);
                draw_swing_limb(draw, [6.0, 4.5, 8.0], leg_swing, [1.0, 0.0, 0.0], [5.5, 0.0, 6.0], [9.5, 5.0, 10.0], sc, tint);
                // Long armored body + back ridges
                draw_box(draw, [-6.5, 3.0, -12.0], [6.5, 10.5, 12.0], sc, tint);
                draw_box(draw, [-3.0, 10.5, -9.0], [3.0, 12.2, 9.0], sc, tint);
                // Head + long snapping jaws
                draw.push();
                draw.rotate_about([0.0, 1.0, 0.0], head_yaw * 0.6, [0.0, 7.0 / 16.0, -12.0 / 16.0]);
                draw_head_box(draw, [-5.5, 3.5, -18.0], [5.5, 10.0, -11.5], sc, face, tint);
                draw_box(draw, [-4.0, 6.0, -28.0], [4.0, 9.0, -18.0], sc, tint);
                let jaw = ((age * 0.12).sin().max(0.0)) * 12.0;
                draw_swing_limb(draw, [0.0, 5.5, -18.0], jaw, [1.0, 0.0, 0.0], [-3.8, 3.5, -27.5], [3.8, 6.0, -18.0], sc, tint);
                draw.pop();
                // Sweeping scaly tail
                let twag = (age * 0.16).sin() * 18.0;
                draw_swing_limb(draw, [0.0, 6.0, 12.0], twag, [0.0, 1.0, 0.0], [-4.5, 3.5, 12.0], [4.5, 9.0, 23.0], sc, tint);
                draw_swing_limb(draw, [0.0, 6.0, 12.0], twag * 1.4, [0.0, 1.0, 0.0], [-2.5, 4.0, 22.0], [2.5, 8.0, 32.0], sc, tint);
            }

            CreatureShape::Shark => {
                let skin = "poke_beasts:block/mob_shark_skin";
                let face = "poke_beasts:block/mob_shark_face";
                let swim = (age * 0.24).sin() * 16.0;
                // Sleek aquatic body hovered nicely
                draw_box(draw, [-6.0, 4.0 + idle_bob, -12.0], [6.0, 14.0 + idle_bob, 10.0], skin, tint);
                // Nose/Head + fierce jaws
                draw_head_box(draw, [-5.0, 5.0 + idle_bob, -20.0], [5.0, 13.0 + idle_bob, -12.0], skin, face, tint);
                draw_box(draw, [-3.8, 7.5 + idle_bob, -25.0], [3.8, 11.5 + idle_bob, -20.0], skin, tint);
                // Tall iconic dorsal fin
                draw_box(draw, [-1.2, 14.0 + idle_bob, -3.0], [1.2, 23.0 + idle_bob, 4.0], skin, tint);
                // Wide pectoral fins
                draw_box(draw, [-15.0, 6.0 + idle_bob, -6.0], [-6.0, 8.0 + idle_bob, 2.0], skin, tint);
                draw_box(draw, [6.0, 6.0 + idle_bob, -6.0], [15.0, 8.0 + idle_bob, 2.0], skin, tint);
                // Sweeping tail + vertical forked fin
                draw_swing_limb(draw, [0.0, 9.0 + idle_bob, 10.0], swim, [0.0, 1.0, 0.0], [-3.8, 5.5 + idle_bob, 10.0], [3.8, 12.5 + idle_bob, 21.0], skin, tint);
                draw_swing_limb(draw, [0.0, 9.0 + idle_bob, 10.0], swim * 1.4, [0.0, 1.0, 0.0], [-1.0, 2.0 + idle_bob, 20.0], [1.0, 17.5 + idle_bob, 26.0], skin, tint);
            }

            CreatureShape::Eagle => {
                let fea = "poke_beasts:block/mob_eagle_feathers";
                let face = "poke_beasts:block/mob_eagle_face";
                let ivory = "poke_beasts:block/mob_ivory";
                let flap = (age * 0.42).sin() * 40.0;
                // Talons
                draw_box(draw, [-3.5, 0.0, -1.5], [-1.5, 6.0, 1.5], ivory, tint);
                draw_box(draw, [1.5, 0.0, -1.5], [3.5, 6.0, 1.5], ivory, tint);
                // Majestic chest & body
                draw_box(draw, [-5.0, 6.0 + idle_bob, -7.0], [5.0, 15.0 + idle_bob, 7.0], fea, tint);
                // White eagle head + golden beak
                draw.push();
                draw.rotate_about([0.0, 1.0, 0.0], head_yaw, [0.0, 15.0 / 16.0, -6.0 / 16.0]);
                draw_head_box(draw, [-3.8, 13.0 + idle_bob, -12.5], [3.8, 20.5 + idle_bob, -5.0], face, face, tint);
                draw_box(draw, [-1.6, 14.5 + idle_bob, -16.5], [1.6, 17.5 + idle_bob, -12.5], ivory, tint);
                draw.pop();
                // Massive flapping wings!
                draw_swing_limb(draw, [-5.0, 13.0 + idle_bob, -1.0], flap, [0.0, 0.0, 1.0], [-24.0, 12.0 + idle_bob, -5.0], [-5.0, 14.2 + idle_bob, 5.0], fea, tint);
                draw_swing_limb(draw, [5.0, 13.0 + idle_bob, -1.0], -flap, [0.0, 0.0, 1.0], [5.0, 12.0 + idle_bob, -5.0], [24.0, 14.2 + idle_bob, 5.0], fea, tint);
                // Fanned tail
                draw_box(draw, [-4.5, 9.0 + idle_bob, 7.0], [4.5, 11.2 + idle_bob, 16.0], face, tint);
            }

            CreatureShape::Capybara => {
                let fur = "poke_beasts:block/mob_capy_fur";
                let face = "poke_beasts:block/mob_capy_face";
                draw_swing_limb(draw, [-4.0, 5.0, -5.5], leg_swing, [1.0, 0.0, 0.0], [-5.5, 0.0, -7.0], [-2.5, 5.0, -4.0], fur, tint);
                draw_swing_limb(draw, [4.0, 5.0, -5.5], -leg_swing, [1.0, 0.0, 0.0], [2.5, 0.0, -7.0], [5.5, 5.0, -4.0], fur, tint);
                draw_swing_limb(draw, [-4.0, 5.0, 5.5], -leg_swing, [1.0, 0.0, 0.0], [-5.5, 0.0, 4.0], [-2.5, 5.0, 7.0], fur, tint);
                draw_swing_limb(draw, [4.0, 5.0, 5.5], leg_swing, [1.0, 0.0, 0.0], [2.5, 0.0, 4.0], [5.5, 5.0, 7.0], fur, tint);
                // Chunky lovable loaf body
                draw_box(draw, [-6.0, 4.5, -8.5], [6.0, 14.0, 8.5], fur, tint);
                // Iconic chill boxy head
                draw.push();
                draw.rotate_about([0.0, 1.0, 0.0], head_yaw, [0.0, 11.0 / 16.0, -8.5 / 16.0]);
                draw_head_box(draw, [-4.2, 8.5, -17.5], [4.2, 15.5, -8.0], fur, face, tint);
                draw_box(draw, [-4.6, 15.0, -10.5], [-2.8, 17.0, -8.8], fur, tint);
                draw_box(draw, [2.8, 15.0, -10.5], [4.6, 17.0, -8.8], fur, tint);
                draw.pop();
            }

            CreatureShape::Elephant => {
                let skin = "poke_beasts:block/mob_elephant_skin";
                let face = "poke_beasts:block/mob_elephant_face";
                let ivory = "poke_beasts:block/mob_ivory";
                // 4 massive pillar legs
                draw_swing_limb(draw, [-8.0, 14.0, -10.0], leg_swing * 0.7, [1.0, 0.0, 0.0], [-11.5, 0.0, -13.5], [-4.5, 14.0, -6.5], skin, tint);
                draw_swing_limb(draw, [8.0, 14.0, -10.0], -leg_swing * 0.7, [1.0, 0.0, 0.0], [4.5, 0.0, -13.5], [11.5, 14.0, -6.5], skin, tint);
                draw_swing_limb(draw, [-8.0, 14.0, 10.0], -leg_swing * 0.7, [1.0, 0.0, 0.0], [-11.5, 0.0, 6.5], [-4.5, 14.0, 13.5], skin, tint);
                draw_swing_limb(draw, [8.0, 14.0, 10.0], leg_swing * 0.7, [1.0, 0.0, 0.0], [4.5, 0.0, 6.5], [11.5, 14.0, 13.5], skin, tint);
                // Massive body
                draw_box(draw, [-12.0, 13.0, -15.0], [12.0, 32.0, 15.0], skin, tint);
                // Head + HUGE flapping ears + swinging trunk + ivory tusks!
                draw.push();
                draw.rotate_about([0.0, 1.0, 0.0], head_yaw * 0.5, [0.0, 24.0 / 16.0, -15.0 / 16.0]);
                draw_head_box(draw, [-8.5, 17.0, -26.0], [8.5, 33.0, -14.0], skin, face, tint);
                let ear_flap = (age * 0.12).sin() * 14.0;
                draw_swing_limb(draw, [-8.5, 25.0, -17.0], ear_flap, [0.0, 1.0, 0.0], [-20.0, 17.0, -19.0], [-8.5, 32.0, -16.5], skin, tint);
                draw_swing_limb(draw, [8.5, 25.0, -17.0], -ear_flap, [0.0, 1.0, 0.0], [8.5, 17.0, -19.0], [20.0, 32.0, -16.5], skin, tint);
                let trunk_sw = (age * 0.10).sin() * 14.0;
                draw_swing_limb(draw, [0.0, 22.0, -26.0], trunk_sw, [1.0, 0.0, 0.0], [-2.5, 6.0, -30.5], [2.5, 22.5, -25.5], skin, tint);
                // Twin ivory tusks
                draw_box(draw, [-6.5, 16.0, -34.0], [-4.2, 18.5, -25.0], ivory, tint);
                draw_box(draw, [4.2, 16.0, -34.0], [6.5, 18.5, -25.0], ivory, tint);
                draw.pop();
            }

            CreatureShape::Penguin => {
                let body = "poke_beasts:block/mob_penguin_body";
                let face = "poke_beasts:block/mob_penguin_face";
                let beak = "poke_beasts:block/mob_tiger_fur";
                let waddle = (liv.walk_animation_pos * 0.8).cos() * 12.0 * liv.walk_animation_speed;
                draw.rotate_about([0.0, 0.0, 1.0], waddle, [0.0; 3]);
                // Orange webbed feet
                draw_box(draw, [-4.0, 0.0, -4.5], [-1.0, 2.0, 1.5], beak, tint);
                draw_box(draw, [1.0, 0.0, -4.5], [4.0, 2.0, 1.5], beak, tint);
                // Tuxedo upright body
                draw_box(draw, [-5.0, 2.0, -4.5], [5.0, 15.0, 4.5], body, tint);
                // Flippers
                draw_swing_limb(draw, [-5.0, 13.0, 0.0], 14.0 + (age * 0.15).sin() * 8.0, [0.0, 0.0, 1.0], [-6.8, 5.0, -2.5], [-5.0, 13.5, 2.5], body, tint);
                draw_swing_limb(draw, [5.0, 13.0, 0.0], -14.0 - (age * 0.15).sin() * 8.0, [0.0, 0.0, 1.0], [5.0, 5.0, -2.5], [6.8, 13.5, 2.5], body, tint);
                // Head + orange beak
                draw.push();
                draw.rotate_about([0.0, 1.0, 0.0], head_yaw, [0.0, 15.0 / 16.0, 0.0]);
                draw_head_box(draw, [-4.0, 15.0, -4.0], [4.0, 22.0, 4.0], body, face, tint);
                draw_box(draw, [-1.5, 16.5, -7.2], [1.5, 18.5, -4.0], beak, tint);
                draw.pop();
            }

            // === 4 BRAND-NEW CUSTOM 3D MONSTERS ===
            CreatureShape::ShadowStalker => {
                let body = "poke_beasts:block/mob_shadow_body";
                let face = "poke_beasts:block/mob_shadow_face";
                // Tall dark void legs
                draw_swing_limb(draw, [-3.5, 16.0, 0.0], leg_swing, [1.0, 0.0, 0.0], [-5.5, 0.0, -2.0], [-1.5, 16.0, 2.0], body, tint);
                draw_swing_limb(draw, [3.5, 16.0, 0.0], -leg_swing, [1.0, 0.0, 0.0], [1.5, 0.0, -2.0], [5.5, 16.0, 2.0], body, tint);
                // Slender torso + floating void shoulder crystals
                draw_box(draw, [-5.0, 15.0, -3.5], [5.0, 31.0, 3.5], body, tint);
                let float_y = (age * 0.18).sin() * 1.5;
                draw_box(draw, [-10.0, 27.0 + float_y, -2.5], [-6.5, 34.0 + float_y, 2.5], face, tint);
                draw_box(draw, [6.5, 27.0 - float_y, -2.5], [10.0, 34.0 - float_y, 2.5], face, tint);
                // Long slashing arms
                draw_swing_limb(draw, [-6.5, 29.0, 0.0], -leg_swing * 0.9 - 25.0, [1.0, 0.0, 0.0], [-8.5, 10.0, -2.0], [-5.0, 29.0, 2.0], body, tint);
                draw_swing_limb(draw, [6.5, 29.0, 0.0], leg_swing * 0.9 - 25.0, [1.0, 0.0, 0.0], [5.0, 10.0, -2.0], [8.5, 29.0, 2.0], body, tint);
                // Glowing neon-purple eyes head
                draw.push();
                draw.set_light(0x00F0_00F0);
                draw.rotate_about([0.0, 1.0, 0.0], head_yaw, [0.0, 31.0 / 16.0, 0.0]);
                draw_head_box(draw, [-4.5, 31.0, -4.5], [4.5, 40.0, 4.5], body, face, tint);
                draw.pop();
            }

            CreatureShape::MagmaDrake => {
                let sc = "poke_beasts:block/mob_magma_scales";
                let face = "poke_beasts:block/mob_magma_face";
                let flap = (age * 0.35).sin() * 38.0;
                draw.set_light(0x00F0_00F0);
                // Legs
                draw_swing_limb(draw, [-5.0, 9.0, -5.0], leg_swing, [1.0, 0.0, 0.0], [-7.0, 0.0, -7.0], [-3.0, 9.0, -3.0], sc, tint);
                draw_swing_limb(draw, [5.0, 9.0, -5.0], -leg_swing, [1.0, 0.0, 0.0], [3.0, 0.0, -7.0], [7.0, 9.0, -3.0], sc, tint);
                draw_swing_limb(draw, [-5.0, 9.0, 7.0], -leg_swing, [1.0, 0.0, 0.0], [-7.0, 0.0, 5.0], [-3.0, 9.0, 9.0], sc, tint);
                draw_swing_limb(draw, [5.0, 9.0, 7.0], leg_swing, [1.0, 0.0, 0.0], [3.0, 0.0, 5.0], [7.0, 9.0, 9.0], sc, tint);
                // Dragon body + neck
                draw_box(draw, [-6.5, 8.0 + idle_bob, -10.0], [6.5, 19.0 + idle_bob, 10.0], sc, tint);
                draw_box(draw, [-3.5, 17.0 + idle_bob, -15.0], [3.5, 27.0 + idle_bob, -8.0], sc, tint);
                // Horned fiery head
                draw.push();
                draw.rotate_about([0.0, 1.0, 0.0], head_yaw, [0.0, 24.0 / 16.0, -12.0 / 16.0]);
                draw_head_box(draw, [-4.5, 22.0 + idle_bob, -22.0], [4.5, 30.0 + idle_bob, -13.0], sc, face, tint);
                draw_box(draw, [-3.0, 22.5 + idle_bob, -27.5], [3.0, 26.5 + idle_bob, -22.0], sc, tint);
                draw_box(draw, [-4.2, 30.0 + idle_bob, -15.0], [-2.5, 35.0 + idle_bob, -13.0], face, tint);
                draw_box(draw, [2.5, 30.0 + idle_bob, -15.0], [4.2, 35.0 + idle_bob, -13.0], face, tint);
                draw.pop();
                // Massive fiery dragon wings!
                draw_swing_limb(draw, [-6.5, 17.5 + idle_bob, -2.0], flap, [0.0, 0.0, 1.0], [-28.0, 16.5 + idle_bob, -7.0], [-6.5, 19.0 + idle_bob, 7.0], face, tint);
                draw_swing_limb(draw, [6.5, 17.5 + idle_bob, -2.0], -flap, [0.0, 0.0, 1.0], [6.5, 16.5 + idle_bob, -7.0], [28.0, 19.0 + idle_bob, 7.0], face, tint);
                // Fiery dragon tail
                draw_swing_limb(draw, [0.0, 13.0 + idle_bob, 10.0], (age * 0.16).sin() * 18.0, [0.0, 1.0, 0.0], [-2.5, 10.5 + idle_bob, 10.0], [2.5, 15.5 + idle_bob, 27.0], sc, tint);
            }

            CreatureShape::FrostGolem => {
                let ice = "poke_beasts:block/mob_frost_crystal";
                let face = "poke_beasts:block/mob_frost_face";
                // Heavy crystal legs
                draw_swing_limb(draw, [-6.0, 14.0, 0.0], leg_swing * 0.7, [1.0, 0.0, 0.0], [-9.5, 0.0, -3.5], [-2.5, 14.0, 3.5], ice, tint);
                draw_swing_limb(draw, [6.0, 14.0, 0.0], -leg_swing * 0.7, [1.0, 0.0, 0.0], [2.5, 0.0, -3.5], [9.5, 14.0, 3.5], ice, tint);
                // Broad crystalline chest + jagged shoulder spikes
                draw_box(draw, [-11.0, 13.0, -6.5], [11.0, 33.0, 6.5], ice, tint);
                draw_box(draw, [-15.0, 30.0, -4.5], [-9.0, 39.0, 4.5], face, tint);
                draw_box(draw, [9.0, 30.0, -4.5], [15.0, 39.0, 4.5], face, tint);
                // Massive slam-fists
                draw_swing_limb(draw, [-13.5, 30.0, 0.0], -leg_swing, [1.0, 0.0, 0.0], [-17.5, 8.0, -4.0], [-11.0, 30.0, 4.0], ice, tint);
                draw_swing_limb(draw, [13.5, 30.0, 0.0], leg_swing, [1.0, 0.0, 0.0], [11.0, 8.0, -4.0], [17.5, 30.0, 4.0], ice, tint);
                // Glowing ice head
                draw.push();
                draw.set_light(0x00F0_00F0);
                draw.rotate_about([0.0, 1.0, 0.0], head_yaw, [0.0, 33.0 / 16.0, 0.0]);
                draw_head_box(draw, [-5.5, 33.0, -5.5], [5.5, 43.0, 5.5], ice, face, tint);
                draw.pop();
            }

            CreatureShape::StormGriffin => {
                let fea = "poke_beasts:block/mob_storm_feathers";
                let face = "poke_beasts:block/mob_storm_face";
                let gold = "poke_beasts:block/mob_lion_fur";
                let flap = (age * 0.38).sin() * 42.0;
                // Agile beast legs
                draw_swing_limb(draw, [-4.5, 10.0, -7.0], leg_swing, [1.0, 0.0, 0.0], [-6.5, 0.0, -9.0], [-2.5, 10.0, -5.0], gold, tint);
                draw_swing_limb(draw, [4.5, 10.0, -7.0], -leg_swing, [1.0, 0.0, 0.0], [2.5, 0.0, -9.0], [6.5, 10.0, -5.0], gold, tint);
                draw_swing_limb(draw, [-4.5, 10.0, 7.0], -leg_swing, [1.0, 0.0, 0.0], [-6.5, 0.0, 5.0], [-2.5, 10.0, 9.0], gold, tint);
                draw_swing_limb(draw, [4.5, 10.0, 7.0], leg_swing, [1.0, 0.0, 0.0], [2.5, 0.0, 5.0], [6.5, 10.0, 9.0], gold, tint);
                // Griffin armored storm body
                draw_box(draw, [-6.0, 9.5 + idle_bob, -10.5], [6.0, 19.5 + idle_bob, 10.5], fea, tint);
                // Glowing thunder eagle head + golden beak & crest
                draw.push();
                draw.set_light(0x00F0_00F0);
                draw.rotate_about([0.0, 1.0, 0.0], head_yaw, [0.0, 18.0 / 16.0, -10.5 / 16.0]);
                draw_head_box(draw, [-4.5, 15.0 + idle_bob, -18.5], [4.5, 24.0 + idle_bob, -10.0], fea, face, tint);
                draw_box(draw, [-2.0, 16.0 + idle_bob, -23.0], [2.0, 19.5 + idle_bob, -18.5], gold, tint);
                draw_box(draw, [-1.5, 24.0 + idle_bob, -16.0], [1.5, 28.0 + idle_bob, -11.0], gold, tint);
                draw.pop();
                // Massive storm wings!
                draw_swing_limb(draw, [-6.0, 18.0 + idle_bob, -2.0], flap, [0.0, 0.0, 1.0], [-28.0, 17.0 + idle_bob, -6.5], [-6.0, 19.5 + idle_bob, 6.5], fea, tint);
                draw_swing_limb(draw, [6.0, 18.0 + idle_bob, -2.0], -flap, [0.0, 0.0, 1.0], [6.0, 17.0 + idle_bob, -6.5], [28.0, 19.5 + idle_bob, 6.5], fea, tint);
                // Tufted lion tail
                draw_swing_limb(draw, [0.0, 16.0 + idle_bob, 10.5], (age * 0.20).sin() * 20.0, [0.0, 1.0, 0.0], [-1.2, 13.0 + idle_bob, 10.5], [1.2, 15.5 + idle_bob, 23.0], gold, tint);
            }
        }

        draw.pop();
        Ok(())
    }
}
