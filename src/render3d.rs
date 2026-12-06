//! Upgraded multi-part articulated 3D voxel renderers for all 20 custom PokeBeasts creatures.
//! Works automatically BOTH in the 3D world AND inside the 3D GUI (`DrawContext::entity`).
//! Features 32x32 shaded textures, 2-segment flexible flapping wings, sculpted hooves/paws/claws,
//! articulated snouts/jaws/ears/manes, chest breathing, orbiting runes, and Shiny/Boss tinting!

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
    Gorilla,
    Rhino,
    Orca,
    ArcticFox,
    Phoenix,
    ShadowStalker,
    MagmaDrake,
    FrostGolem,
    StormGriffin,
    CrystalDragon,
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
        ("poke_beasts:gorilla", CreatureShape::Gorilla),
        ("poke_beasts:rhino", CreatureShape::Rhino),
        ("poke_beasts:orca", CreatureShape::Orca),
        ("poke_beasts:arctic_fox", CreatureShape::ArcticFox),
        ("poke_beasts:phoenix", CreatureShape::Phoenix),
        ("poke_beasts:shadow_stalker", CreatureShape::ShadowStalker),
        ("poke_beasts:magma_drake", CreatureShape::MagmaDrake),
        ("poke_beasts:frost_golem", CreatureShape::FrostGolem),
        ("poke_beasts:storm_griffin", CreatureShape::StormGriffin),
        ("poke_beasts:crystal_dragon", CreatureShape::CrystalDragon),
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
    let pivot = [pivot_texels[0] / 16.0, pivot_texels[1] / 16.0, pivot_texels[2] / 16.0];
    draw.rotate_about(axis, angle_deg, pivot);
    draw_box(draw, from, to, sprite, tint);
    draw.pop();
}

/// Sculpted leg with articulated hoof / paw / claw at the base!
#[allow(clippy::too_many_arguments)]
fn draw_leg_foot(
    draw: &mut dyn BlockEntityDrawContext,
    pivot: [f32; 3],
    swing_deg: f32,
    from: [f32; 3],
    to: [f32; 3],
    foot_h: f32,
    leg_tex: &str,
    foot_tex: &str,
    tint: u32,
) {
    draw.push();
    let p = [pivot[0] / 16.0, pivot[1] / 16.0, pivot[2] / 16.0];
    draw.rotate_about([1.0, 0.0, 0.0], swing_deg, p);
    draw_box(draw, [from[0], from[1] + foot_h, from[2]], to, leg_tex, tint);
    // Slightly flared paw/hoof base
    draw_box(
        draw,
        [from[0] - 0.3, from[1], from[2] - 0.5],
        [to[0] + 0.3, from[1] + foot_h, to[2] + 0.2],
        foot_tex,
        tint,
    );
    draw.pop();
}

/// Organic 2-segment wing with shoulder beat + phase-delayed flexible outer feather/membrane tip!
#[allow(clippy::too_many_arguments)]
fn draw_wing_2seg(
    draw: &mut dyn BlockEntityDrawContext,
    shoulder: [f32; 3],
    side: f32, // -1.0 = left (-X), +1.0 = right (+X)
    age: f32,
    speed: f32,
    inner_span: f32,
    outer_span: f32,
    chord: f32,
    inner_tex: &str,
    tip_tex: &str,
    tint: u32,
) {
    let phase = age * speed;
    let inner_ang = phase.sin() * 38.0 * (-side);
    let outer_ang = (phase - 0.75).sin() * 28.0 * (-side);

    draw.push();
    let sp = [shoulder[0] / 16.0, shoulder[1] / 16.0, shoulder[2] / 16.0];
    draw.rotate_about([0.0, 0.0, 1.0], inner_ang, sp);

    let (ix0, ix1) = if side < 0.0 {
        (shoulder[0] - inner_span, shoulder[0])
    } else {
        (shoulder[0], shoulder[0] + inner_span)
    };
    // Leading bone ridge + inner wing web
    draw_box(
        draw,
        [ix0, shoulder[1] - 0.8, shoulder[2] - chord * 0.5],
        [ix1, shoulder[1] + 1.2, shoulder[2] + chord * 0.5],
        inner_tex,
        tint,
    );

    // Outer articulated feather/membrane tip pivoting at the elbow!
    let elbow_x = if side < 0.0 { ix0 } else { ix1 };
    let ep = [elbow_x / 16.0, shoulder[1] / 16.0, shoulder[2] / 16.0];
    draw.rotate_about([0.0, 0.0, 1.0], outer_ang, ep);
    let (ox0, ox1) = if side < 0.0 {
        (elbow_x - outer_span, elbow_x)
    } else {
        (elbow_x, elbow_x + outer_span)
    };
    draw_box(
        draw,
        [ox0, shoulder[1] - 0.5, shoulder[2] - chord * 0.36],
        [ox1, shoulder[1] + 0.9, shoulder[2] + chord * 0.44],
        tip_tex,
        tint,
    );
    draw.pop();
}

/// Floating orbiting rune / crystal shard around mythical monsters!
fn draw_orbit_shard(
    draw: &mut dyn BlockEntityDrawContext,
    center: [f32; 3],
    radius: f32,
    angle: f32,
    bob: f32,
    sz: f32,
    tex: &str,
    tint: u32,
) {
    let x = center[0] + angle.cos() * radius;
    let y = center[1] + bob;
    let z = center[2] + angle.sin() * radius;
    draw.push();
    draw.rotate_about([0.0, 1.0, 0.0], angle.to_degrees() * 1.5, [x / 16.0, y / 16.0, z / 16.0]);
    draw_box(draw, [x - sz, y - sz * 1.4, z - sz], [x + sz, y + sz * 1.4, z + sz], tex, tint);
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

        let tint = if liv.has_red_overlay {
            0xFF6666
        } else {
            crate::ui::entity_tint_override(entity.id).unwrap_or(0xFFFFFF)
        };
        let leg_swing = (liv.walk_animation_pos * 0.6662).cos() * 38.0 * liv.walk_animation_speed;
        let head_yaw = -liv.y_rot.clamp(-60.0, 60.0);
        let head_pitch = liv.x_rot.clamp(-45.0, 45.0);
        let age = entity.age;
        let idle_bob = (age * 0.08).sin() * 0.42;
        let breath = (age * 0.11).sin() * 0.28;
        let wing_speed = 0.34 + liv.walk_animation_speed * 0.24;

        let hoof = "poke_beasts:block/mob_dark_hoof";
        let belly = "poke_beasts:block/mob_white_belly";
        let ivory = "poke_beasts:block/mob_ivory";
        let gold_flame = "poke_beasts:block/mob_gold_flame";

        match self.shape {
            CreatureShape::Giraffe => {
                let fur = "poke_beasts:block/mob_giraffe_fur";
                let face = "poke_beasts:block/mob_giraffe_face";
                let mane = "poke_beasts:block/mob_bear_fur";
                // 4 graceful legs with sculpted dark hooves
                draw_leg_foot(draw, [-4.0, 18.0, -7.0], leg_swing, [-5.4, 0.0, -8.4], [-2.6, 18.0, -5.6], 2.5, fur, hoof, tint);
                draw_leg_foot(draw, [4.0, 18.0, -7.0], -leg_swing, [2.6, 0.0, -8.4], [5.4, 18.0, -5.6], 2.5, fur, hoof, tint);
                draw_leg_foot(draw, [-4.0, 18.0, 7.0], -leg_swing, [-5.4, 0.0, 5.6], [-2.6, 18.0, 8.4], 2.5, fur, hoof, tint);
                draw_leg_foot(draw, [4.0, 18.0, 7.0], leg_swing, [2.6, 0.0, 5.6], [5.4, 18.0, 8.4], 2.5, fur, hoof, tint);
                // Sloped giraffe torso + pale belly + shoulder withers
                draw_box(draw, [-5.8, 16.5, -10.5], [5.8, 27.5 + breath, 10.0], fur, tint);
                draw_box(draw, [-4.6, 15.8, -8.0], [4.6, 17.5, 8.0], belly, tint);
                draw_box(draw, [-4.8, 25.5, -10.5], [4.8, 29.0, -4.0], fur, tint);
                // Tall arched neck + brown dorsal mane ridge!
                draw_box(draw, [-2.8, 26.0, -12.2], [2.8, 46.5, -6.2], fur, tint);
                draw_box(draw, [-1.0, 27.5, -6.5], [1.0, 46.0, -4.8], mane, tint);
                // Sculpted head + snout + ears + dark-tipped ossicones!
                draw.push();
                draw.rotate_about([0.0, 1.0, 0.0], head_yaw, [0.0, 45.0 / 16.0, -9.0 / 16.0]);
                draw.rotate_about([1.0, 0.0, 0.0], head_pitch * 0.5, [0.0, 45.0 / 16.0, -9.0 / 16.0]);
                draw_head_box(draw, [-3.4, 44.0, -14.2], [3.4, 50.2, -6.0], fur, face, tint);
                draw_box(draw, [-2.4, 44.5, -19.0], [2.4, 48.0, -14.2], fur, tint);
                draw_box(draw, [-1.6, 45.0, -19.5], [1.6, 46.8, -18.5], hoof, tint);
                // Ossicone horns with tufted tips + ears
                draw_box(draw, [-2.7, 50.2, -9.4], [-1.3, 53.5, -8.0], fur, tint);
                draw_box(draw, [-2.9, 53.0, -9.6], [-1.1, 54.4, -7.8], hoof, tint);
                draw_box(draw, [1.3, 50.2, -9.4], [2.7, 53.5, -8.0], fur, tint);
                draw_box(draw, [1.1, 53.0, -9.6], [2.9, 54.4, -7.8], hoof, tint);
                draw_box(draw, [-6.2, 48.0, -8.8], [-3.4, 49.8, -7.2], fur, tint);
                draw_box(draw, [3.4, 48.0, -8.8], [6.2, 49.8, -7.2], fur, tint);
                draw.pop();
                // Swishing tufted tail
                draw_swing_limb(draw, [0.0, 24.0, 10.0], (age * 0.14).sin() * 18.0, [0.0, 0.0, 1.0], [-0.9, 14.5, 10.0], [0.9, 24.0, 11.6], fur, tint);
                draw_swing_limb(draw, [0.0, 24.0, 10.0], (age * 0.14).sin() * 18.0, [0.0, 0.0, 1.0], [-1.6, 12.0, 9.6], [1.6, 15.0, 12.2], hoof, tint);
            }

            CreatureShape::ForestBear => {
                let fur = "poke_beasts:block/mob_bear_fur";
                let face = "poke_beasts:block/mob_bear_face";
                // Thick clawed paws
                draw_leg_foot(draw, [-5.5, 10.0, -7.0], leg_swing, [-8.0, 0.0, -9.5], [-3.0, 10.5, -4.5], 2.2, fur, hoof, tint);
                draw_leg_foot(draw, [5.5, 10.0, -7.0], -leg_swing, [3.0, 0.0, -9.5], [8.0, 10.5, -4.5], 2.2, fur, hoof, tint);
                draw_leg_foot(draw, [-5.5, 10.0, 8.0], -leg_swing, [-8.0, 0.0, 5.5], [-3.0, 10.5, 10.5], 2.2, fur, hoof, tint);
                draw_leg_foot(draw, [5.5, 10.0, 8.0], leg_swing, [3.0, 0.0, 5.5], [8.0, 10.5, 10.5], 2.2, fur, hoof, tint);
                // Muscular bear torso, shoulder hump & cute stubby tail
                draw_box(draw, [-8.6, 8.2, -11.5], [8.6, 22.5 + breath, 12.0], fur, tint);
                draw_box(draw, [-7.2, 21.5 + breath, -9.8], [7.2, 25.0 + breath, 1.2], fur, tint);
                draw_box(draw, [-2.5, 15.0, 11.5], [2.5, 19.0, 14.2], fur, tint);
                // Sculpted head + lighter muzzle + black nose + round ears!
                draw.push();
                draw.rotate_about([0.0, 1.0, 0.0], head_yaw, [0.0, 17.0 / 16.0, -11.0 / 16.0]);
                draw.rotate_about([1.0, 0.0, 0.0], head_pitch * 0.5, [0.0, 17.0 / 16.0, -11.0 / 16.0]);
                draw_head_box(draw, [-5.6, 12.0, -19.2], [5.6, 21.8, -10.5], fur, face, tint);
                draw_box(draw, [-3.1, 12.6, -23.4], [3.1, 16.8, -19.2], ivory, tint);
                draw_box(draw, [-1.8, 15.2, -24.2], [1.8, 17.2, -22.8], hoof, tint);
                draw_box(draw, [-6.2, 21.2, -14.2], [-3.4, 24.0, -11.6], fur, tint);
                draw_box(draw, [3.4, 21.2, -14.2], [6.2, 24.0, -11.6], fur, tint);
                draw.pop();
            }

            CreatureShape::Lion => {
                let fur = "poke_beasts:block/mob_lion_fur";
                let mane = "poke_beasts:block/mob_lion_mane";
                let face = "poke_beasts:block/mob_lion_face";
                draw_leg_foot(draw, [-4.0, 10.0, -6.5], leg_swing, [-5.8, 0.0, -8.3], [-2.2, 10.5, -4.7], 2.0, fur, ivory, tint);
                draw_leg_foot(draw, [4.0, 10.0, -6.5], -leg_swing, [2.2, 0.0, -8.3], [5.8, 10.5, -4.7], 2.0, fur, ivory, tint);
                draw_leg_foot(draw, [-4.0, 10.0, 7.0], -leg_swing, [-5.8, 0.0, 5.2], [-2.2, 10.5, 8.8], 2.0, fur, ivory, tint);
                draw_leg_foot(draw, [4.0, 10.0, 7.0], leg_swing, [2.2, 0.0, 5.2], [5.8, 10.5, 8.8], 2.0, fur, ivory, tint);
                // Lithe royal lion body + pale underbelly
                draw_box(draw, [-5.6, 9.2, -9.8], [5.6, 18.4 + breath, 9.8], fur, tint);
                draw_box(draw, [-4.4, 8.6, -7.5], [4.4, 10.2, 7.5], belly, tint);
                // Layered 2-tier shaggy royal mane + sculpted face + muzzle + round ears!
                draw.push();
                draw.rotate_about([0.0, 1.0, 0.0], head_yaw, [0.0, 15.0 / 16.0, -9.5 / 16.0]);
                draw.rotate_about([1.0, 0.0, 0.0], head_pitch * 0.5, [0.0, 15.0 / 16.0, -9.5 / 16.0]);
                draw_box(draw, [-7.8, 9.5, -13.6], [7.8, 23.6, -7.0], mane, tint);
                draw_box(draw, [-6.4, 11.2, -15.4], [6.4, 22.0, -12.4], mane, tint);
                draw_head_box(draw, [-4.5, 12.2, -18.2], [4.5, 20.2, -12.2], fur, face, tint);
                draw_box(draw, [-2.6, 12.6, -21.4], [2.6, 16.2, -18.2], ivory, tint);
                draw_box(draw, [-1.5, 15.0, -22.0], [1.5, 16.6, -20.8], hoof, tint);
                draw_box(draw, [-5.2, 20.4, -14.8], [-3.0, 22.8, -12.8], fur, tint);
                draw_box(draw, [3.0, 20.4, -14.8], [5.2, 22.8, -12.8], fur, tint);
                draw.pop();
                // Swishing tail with bushy dark mane tuft
                let tw = (age * 0.16).sin() * 20.0;
                draw_swing_limb(draw, [0.0, 16.0, 9.8], tw, [0.0, 1.0, 0.0], [-0.9, 11.5, 9.8], [0.9, 13.4, 19.5], fur, tint);
                draw_swing_limb(draw, [0.0, 16.0, 9.8], tw * 1.25, [0.0, 1.0, 0.0], [-2.2, 10.2, 19.0], [2.2, 14.4, 23.2], mane, tint);
            }

            CreatureShape::Tiger => {
                let fur = "poke_beasts:block/mob_tiger_fur";
                let face = "poke_beasts:block/mob_tiger_face";
                draw_leg_foot(draw, [-4.0, 10.0, -7.0], leg_swing * 1.15, [-5.8, 0.0, -8.8], [-2.2, 10.4, -5.2], 2.0, fur, belly, tint);
                draw_leg_foot(draw, [4.0, 10.0, -7.0], -leg_swing * 1.15, [2.2, 0.0, -8.8], [5.8, 10.4, -5.2], 2.0, fur, belly, tint);
                draw_leg_foot(draw, [-4.0, 10.0, 7.5], -leg_swing * 1.15, [-5.8, 0.0, 5.7], [-2.2, 10.4, 9.3], 2.0, fur, belly, tint);
                draw_leg_foot(draw, [4.0, 10.0, 7.5], leg_swing * 1.15, [2.2, 0.0, 5.7], [5.8, 10.4, 9.3], 2.0, fur, belly, tint);
                draw_box(draw, [-5.3, 9.2, -10.6], [5.3, 17.8 + breath, 10.6], fur, tint);
                draw_box(draw, [-4.0, 8.6, -8.5], [4.0, 10.2, 8.5], belly, tint);
                // Sculpted feline head + white cheek ruffs + ears + muzzle
                draw.push();
                draw.rotate_about([0.0, 1.0, 0.0], head_yaw, [0.0, 15.0 / 16.0, -10.5 / 16.0]);
                draw.rotate_about([1.0, 0.0, 0.0], head_pitch * 0.5, [0.0, 15.0 / 16.0, -10.5 / 16.0]);
                draw_head_box(draw, [-4.6, 11.6, -18.2], [4.6, 19.6, -10.0], fur, face, tint);
                draw_box(draw, [-5.6, 12.2, -16.8], [5.6, 15.2, -12.2], belly, tint);
                draw_box(draw, [-2.5, 12.0, -21.4], [2.5, 15.6, -18.2], belly, tint);
                draw_box(draw, [-1.4, 14.5, -22.0], [1.4, 15.9, -20.8], hoof, tint);
                draw_box(draw, [-4.8, 19.6, -13.2], [-2.6, 22.2, -11.0], fur, tint);
                draw_box(draw, [2.6, 19.6, -13.2], [4.8, 22.2, -11.0], fur, tint);
                draw.pop();
                let tw = (age * 0.18).sin() * 22.0;
                draw_swing_limb(draw, [0.0, 15.0, 10.6], tw, [0.0, 1.0, 0.0], [-1.2, 12.6, 10.6], [1.2, 15.0, 21.0], fur, tint);
                draw_swing_limb(draw, [0.0, 15.0, 10.6], tw * 1.4, [0.0, 1.0, 0.0], [-1.0, 13.0, 20.5], [1.0, 15.0, 26.5], hoof, tint);
            }

            CreatureShape::Crocodile => {
                let sc = "poke_beasts:block/mob_croc_scales";
                let face = "poke_beasts:block/mob_croc_face";
                draw_leg_foot(draw, [-6.0, 4.5, -7.0], leg_swing, [-9.5, 0.0, -9.0], [-5.5, 5.0, -5.0], 1.5, sc, hoof, tint);
                draw_leg_foot(draw, [6.0, 4.5, -7.0], -leg_swing, [5.5, 0.0, -9.0], [9.5, 5.0, -5.0], 1.5, sc, hoof, tint);
                draw_leg_foot(draw, [-6.0, 4.5, 8.0], -leg_swing, [-9.5, 0.0, 6.0], [-5.5, 5.0, 10.0], 1.5, sc, hoof, tint);
                draw_leg_foot(draw, [6.0, 4.5, 8.0], leg_swing, [5.5, 0.0, 6.0], [9.5, 5.0, 10.0], 1.5, sc, hoof, tint);
                // Armored scaly body + serrated individual dorsal scutes!
                draw_box(draw, [-6.6, 3.0, -12.0], [6.6, 10.6 + breath * 0.5, 12.0], sc, tint);
                draw_box(draw, [-5.2, 2.5, -10.0], [5.2, 4.0, 10.0], ivory, tint);
                for z in [-8.0_f32, -3.5, 1.0, 5.5, 9.5] {
                    draw_box(draw, [-3.2, 10.6, z - 1.2], [-1.2, 12.6, z + 1.2], sc, tint);
                    draw_box(draw, [1.2, 10.6, z - 1.2], [3.2, 12.6, z + 1.2], sc, tint);
                }
                // Head + raised brow ridges + snapping jaws with ivory teeth!
                draw.push();
                draw.rotate_about([0.0, 1.0, 0.0], head_yaw * 0.6, [0.0, 7.0 / 16.0, -12.0 / 16.0]);
                draw_head_box(draw, [-5.5, 3.5, -18.2], [5.5, 10.2, -11.5], sc, face, tint);
                draw_box(draw, [-4.2, 6.2, -29.0], [4.2, 9.2, -18.2], sc, tint);
                // Visible white teeth along upper jaw
                draw_box(draw, [-3.8, 5.4, -27.5], [-3.0, 6.3, -20.0], ivory, tint);
                draw_box(draw, [3.0, 5.4, -27.5], [3.8, 6.3, -20.0], ivory, tint);
                let jaw = ((age * 0.12).sin().max(0.0)) * 13.0;
                draw_swing_limb(draw, [0.0, 5.5, -18.0], jaw, [1.0, 0.0, 0.0], [-3.8, 3.4, -28.2], [3.8, 6.0, -18.0], sc, tint);
                draw.pop();
                // 2-segment sweeping armored tail
                let twag = (age * 0.16).sin() * 18.0;
                draw_swing_limb(draw, [0.0, 6.0, 12.0], twag, [0.0, 1.0, 0.0], [-4.6, 3.5, 12.0], [4.6, 9.2, 23.0], sc, tint);
                draw_swing_limb(draw, [0.0, 6.0, 12.0], twag * 1.45, [0.0, 1.0, 0.0], [-2.4, 4.0, 22.0], [2.4, 8.2, 34.0], sc, tint);
            }

            CreatureShape::Shark => {
                let skin = "poke_beasts:block/mob_shark_skin";
                let face = "poke_beasts:block/mob_shark_face";
                let swim = (age * 0.24).sin() * 16.0;
                // Hydrodynamic sleek shark body + white underside
                draw_box(draw, [-6.0, 4.4 + idle_bob, -12.0], [6.0, 14.2 + idle_bob, 10.0], skin, tint);
                draw_box(draw, [-4.8, 3.8 + idle_bob, -11.0], [4.8, 6.2 + idle_bob, 8.5], belly, tint);
                // Sculpted pointed snout + toothy lower jaw
                draw_head_box(draw, [-5.0, 5.2 + idle_bob, -20.0], [5.0, 13.2 + idle_bob, -12.0], skin, face, tint);
                draw_box(draw, [-3.6, 8.0 + idle_bob, -26.0], [3.6, 11.8 + idle_bob, -20.0], skin, tint);
                draw_box(draw, [-3.0, 5.4 + idle_bob, -23.5], [3.0, 7.6 + idle_bob, -19.5], belly, tint);
                // Tall swept dorsal fin (2-step silhouette!)
                draw_box(draw, [-1.2, 14.2 + idle_bob, -4.0], [1.2, 21.5 + idle_bob, 3.0], skin, tint);
                draw_box(draw, [-1.0, 20.5 + idle_bob, -1.0], [1.0, 25.0 + idle_bob, 4.8], skin, tint);
                // Swept pectoral + pelvic fins
                draw_swing_limb(draw, [-6.0, 7.0 + idle_bob, -4.0], -12.0, [0.0, 0.0, 1.0], [-16.5, 5.8 + idle_bob, -6.5], [-6.0, 7.6 + idle_bob, 2.0], skin, tint);
                draw_swing_limb(draw, [6.0, 7.0 + idle_bob, -4.0], 12.0, [0.0, 0.0, 1.0], [6.0, 5.8 + idle_bob, -6.5], [16.5, 7.6 + idle_bob, 2.0], skin, tint);
                // 2-segment sweeping crescent tail fin!
                draw_swing_limb(draw, [0.0, 9.0 + idle_bob, 10.0], swim, [0.0, 1.0, 0.0], [-3.8, 5.8 + idle_bob, 10.0], [3.8, 12.4 + idle_bob, 21.0], skin, tint);
                draw_swing_limb(draw, [0.0, 9.0 + idle_bob, 10.0], swim * 1.45, [0.0, 1.0, 0.0], [-1.0, 9.0 + idle_bob, 20.0], [1.0, 19.5 + idle_bob, 26.5], skin, tint);
                draw_swing_limb(draw, [0.0, 9.0 + idle_bob, 10.0], swim * 1.45, [0.0, 1.0, 0.0], [-1.0, 1.8 + idle_bob, 20.5], [1.0, 9.5 + idle_bob, 25.5], skin, tint);
            }

            CreatureShape::Eagle => {
                let fea = "poke_beasts:block/mob_eagle_feathers";
                let face = "poke_beasts:block/mob_eagle_face";
                // Sculpted golden talons
                draw_box(draw, [-3.4, 0.0, -2.5], [-1.4, 6.0, 1.5], gold_flame, tint);
                draw_box(draw, [1.4, 0.0, -2.5], [3.4, 6.0, 1.5], gold_flame, tint);
                // Streamlined raptor torso + feathered neck ruff
                draw_box(draw, [-5.0, 6.0 + idle_bob, -7.2], [5.0, 15.2 + idle_bob, 7.2], fea, tint);
                draw_box(draw, [-4.2, 12.5 + idle_bob, -8.5], [4.2, 16.5 + idle_bob, -3.0], face, tint);
                // White bald-eagle head + curved hooked golden beak + brow crest!
                draw.push();
                draw.rotate_about([0.0, 1.0, 0.0], head_yaw, [0.0, 15.0 / 16.0, -6.0 / 16.0]);
                draw_head_box(draw, [-3.8, 13.4 + idle_bob, -12.8], [3.8, 20.8 + idle_bob, -5.0], face, face, tint);
                draw_box(draw, [-1.6, 15.0 + idle_bob, -16.8], [1.6, 18.0 + idle_bob, -12.8], gold_flame, tint);
                draw_box(draw, [-1.2, 13.8 + idle_bob, -17.4], [1.2, 16.2 + idle_bob, -15.4], gold_flame, tint);
                draw.pop();
                // 2-segment flexible soaring wings!
                draw_wing_2seg(draw, [-5.0, 13.5 + idle_bob, -1.0], -1.0, age, wing_speed + 0.08, 11.5, 11.0, 9.5, fea, hoof, tint);
                draw_wing_2seg(draw, [5.0, 13.5 + idle_bob, -1.0], 1.0, age, wing_speed + 0.08, 11.5, 11.0, 9.5, fea, hoof, tint);
                // Layered fanned white tail
                draw_box(draw, [-4.8, 9.0 + idle_bob, 7.2], [4.8, 11.0 + idle_bob, 16.5], face, tint);
            }

            CreatureShape::Capybara => {
                let fur = "poke_beasts:block/mob_capy_fur";
                let face = "poke_beasts:block/mob_capy_face";
                draw_leg_foot(draw, [-4.0, 5.0, -5.5], leg_swing, [-5.5, 0.0, -7.0], [-2.5, 5.2, -4.0], 1.4, fur, hoof, tint);
                draw_leg_foot(draw, [4.0, 5.0, -5.5], -leg_swing, [2.5, 0.0, -7.0], [5.5, 5.2, -4.0], 1.4, fur, hoof, tint);
                draw_leg_foot(draw, [-4.0, 5.0, 5.5], -leg_swing, [-5.5, 0.0, 4.0], [-2.5, 5.2, 7.0], 1.4, fur, hoof, tint);
                draw_leg_foot(draw, [4.0, 5.0, 5.5], leg_swing, [2.5, 0.0, 4.0], [5.5, 5.2, 7.0], 1.4, fur, hoof, tint);
                // Chunky lovable chill loaf body with breathing belly!
                draw_box(draw, [-6.2, 4.5, -8.8], [6.2, 14.4 + breath, 8.8], fur, tint);
                draw_box(draw, [-5.0, 13.5 + breath, -7.0], [5.0, 15.2 + breath, 7.0], fur, tint);
                draw.push();
                draw.rotate_about([0.0, 1.0, 0.0], head_yaw, [0.0, 11.0 / 16.0, -8.5 / 16.0]);
                draw_head_box(draw, [-4.3, 8.6, -17.8], [4.3, 15.8, -8.0], fur, face, tint);
                draw_box(draw, [-2.2, 10.6, -18.5], [2.2, 12.8, -17.4], hoof, tint);
                draw_box(draw, [-4.8, 15.2, -10.8], [-2.8, 17.4, -8.8], fur, tint);
                draw_box(draw, [2.8, 15.2, -10.8], [4.8, 17.4, -8.8], fur, tint);
                draw.pop();
            }

            CreatureShape::Elephant => {
                let skin = "poke_beasts:block/mob_elephant_skin";
                let face = "poke_beasts:block/mob_elephant_face";
                // 4 massive pillar legs with ivory toenails
                draw_leg_foot(draw, [-8.0, 14.0, -10.0], leg_swing * 0.7, [-11.5, 0.0, -13.5], [-4.5, 14.2, -6.5], 2.2, skin, ivory, tint);
                draw_leg_foot(draw, [8.0, 14.0, -10.0], -leg_swing * 0.7, [4.5, 0.0, -13.5], [11.5, 14.2, -6.5], 2.2, skin, ivory, tint);
                draw_leg_foot(draw, [-8.0, 14.0, 10.0], -leg_swing * 0.7, [-11.5, 0.0, 6.5], [-4.5, 14.2, 13.5], 2.2, skin, ivory, tint);
                draw_leg_foot(draw, [8.0, 14.0, 10.0], leg_swing * 0.7, [4.5, 0.0, 6.5], [11.5, 14.2, 13.5], 2.2, skin, ivory, tint);
                // Massive rounded back + tufted tail
                draw_box(draw, [-12.0, 13.0, -15.0], [12.0, 32.2 + breath, 15.0], skin, tint);
                draw_box(draw, [-9.5, 31.5 + breath, -12.0], [9.5, 34.0 + breath, 11.0], skin, tint);
                draw_swing_limb(draw, [0.0, 26.0, 15.0], (age * 0.14).sin() * 14.0, [0.0, 0.0, 1.0], [-1.0, 14.0, 15.0], [1.0, 26.0, 16.8], skin, tint);
                // Head + giant flapping ears + 2-segment swaying trunk + curved ivory tusks!
                draw.push();
                draw.rotate_about([0.0, 1.0, 0.0], head_yaw * 0.5, [0.0, 24.0 / 16.0, -15.0 / 16.0]);
                draw_head_box(draw, [-8.6, 17.0, -26.0], [8.6, 33.4, -14.0], skin, face, tint);
                let ear_flap = (age * 0.12).sin() * 16.0;
                draw_swing_limb(draw, [-8.6, 25.0, -17.0], ear_flap, [0.0, 1.0, 0.0], [-21.0, 16.5, -19.2], [-8.6, 32.5, -16.6], skin, tint);
                draw_swing_limb(draw, [8.6, 25.0, -17.0], -ear_flap, [0.0, 1.0, 0.0], [8.6, 16.5, -19.2], [21.0, 32.5, -16.6], skin, tint);
                let tr1 = (age * 0.10).sin() * 14.0;
                draw.push();
                draw.rotate_about([1.0, 0.0, 0.0], tr1, [0.0, 22.0 / 16.0, -26.0 / 16.0]);
                draw_box(draw, [-2.6, 13.0, -30.8], [2.6, 22.5, -25.5], skin, tint);
                draw.rotate_about([1.0, 0.0, 0.0], tr1 * 0.8 + 14.0, [0.0, 13.0 / 16.0, -28.0 / 16.0]);
                draw_box(draw, [-2.0, 5.2, -30.2], [2.0, 13.5, -26.0], skin, tint);
                draw.pop();
                // Curved 2-part ivory tusks!
                draw_box(draw, [-6.6, 16.0, -33.0], [-4.2, 18.6, -25.0], ivory, tint);
                draw_box(draw, [-6.2, 18.0, -36.5], [-4.4, 21.0, -32.2], ivory, tint);
                draw_box(draw, [4.2, 16.0, -33.0], [6.6, 18.6, -25.0], ivory, tint);
                draw_box(draw, [4.4, 18.0, -36.5], [6.2, 21.0, -32.2], ivory, tint);
                draw.pop();
            }

            CreatureShape::Penguin => {
                let body = "poke_beasts:block/mob_penguin_body";
                let face = "poke_beasts:block/mob_penguin_face";
                let waddle = (liv.walk_animation_pos * 0.8).cos() * 13.0 * liv.walk_animation_speed;
                draw.rotate_about([0.0, 0.0, 1.0], waddle, [0.0; 3]);
                draw_box(draw, [-4.2, 0.0, -4.8], [-1.0, 2.0, 1.5], gold_flame, tint);
                draw_box(draw, [1.0, 0.0, -4.8], [4.2, 2.0, 1.5], gold_flame, tint);
                draw_box(draw, [-5.2, 2.0, -4.6], [5.2, 15.2 + breath * 0.5, 4.6], body, tint);
                draw_box(draw, [-3.8, 3.0, -5.0], [3.8, 13.8, -4.2], belly, tint);
                draw_swing_limb(draw, [-5.2, 13.2, 0.0], 14.0 + (age * 0.16).sin() * 10.0, [0.0, 0.0, 1.0], [-7.0, 4.8, -2.5], [-5.2, 13.8, 2.5], body, tint);
                draw_swing_limb(draw, [5.2, 13.2, 0.0], -14.0 - (age * 0.16).sin() * 10.0, [0.0, 0.0, 1.0], [5.2, 4.8, -2.5], [7.0, 13.8, 2.5], body, tint);
                draw.push();
                draw.rotate_about([0.0, 1.0, 0.0], head_yaw, [0.0, 15.0 / 16.0, 0.0]);
                draw_head_box(draw, [-4.2, 15.0, -4.2], [4.2, 22.2, 4.2], body, face, tint);
                draw_box(draw, [-1.6, 16.4, -7.6], [1.6, 18.4, -4.2], gold_flame, tint);
                draw.pop();
            }

            CreatureShape::Gorilla => {
                let fur = "poke_beasts:block/mob_gorilla_fur";
                let back = "poke_beasts:block/mob_gorilla_silver";
                let face = "poke_beasts:block/mob_gorilla_face";
                draw_leg_foot(draw, [-5.0, 9.0, 5.0], leg_swing, [-7.6, 0.0, 2.4], [-2.4, 9.2, 7.6], 2.0, fur, hoof, tint);
                draw_leg_foot(draw, [5.0, 9.0, 5.0], -leg_swing, [2.4, 0.0, 2.4], [7.6, 9.2, 7.6], 2.0, fur, hoof, tint);
                draw_box(draw, [-8.8, 7.5, -6.2], [8.8, 23.0 + breath, 8.2], fur, tint);
                draw_box(draw, [-7.6, 13.5, 1.0], [7.6, 23.8 + breath, 8.8], back, tint);
                // Muscular pectorals
                draw_box(draw, [-7.2, 14.5, -7.2], [7.2, 21.0, -5.8], fur, tint);
                let arm_beat = if liv.walk_animation_speed < 0.05 { (age * 0.24).sin().abs() * 16.0 } else { 0.0 };
                draw_leg_foot(draw, [-10.0, 20.5, -3.5], -leg_swing * 0.9 - arm_beat, [-13.8, 0.0, -7.0], [-7.6, 21.5, -1.0], 3.2, fur, hoof, tint);
                draw_leg_foot(draw, [10.0, 20.5, -3.5], leg_swing * 0.9 - arm_beat, [7.6, 0.0, -7.0], [13.8, 21.5, -1.0], 3.2, fur, hoof, tint);
                draw.push();
                draw.rotate_about([0.0, 1.0, 0.0], head_yaw, [0.0, 22.0 / 16.0, -4.0 / 16.0]);
                draw_head_box(draw, [-5.2, 21.0, -10.8], [5.2, 30.2, -1.5], fur, face, tint);
                draw_box(draw, [-3.6, 29.8, -8.8], [3.6, 33.0, -2.5], fur, tint);
                draw_box(draw, [-6.2, 24.5, -6.8], [-5.0, 27.2, -4.8], fur, tint);
                draw_box(draw, [5.0, 24.5, -6.8], [6.2, 27.2, -4.8], fur, tint);
                draw.pop();
            }

            CreatureShape::Rhino => {
                let hide = "poke_beasts:block/mob_rhino_hide";
                let face = "poke_beasts:block/mob_rhino_face";
                draw_leg_foot(draw, [-6.0, 10.0, -8.0], leg_swing * 0.85, [-8.8, 0.0, -10.8], [-3.2, 10.2, -5.2], 2.2, hide, hoof, tint);
                draw_leg_foot(draw, [6.0, 10.0, -8.0], -leg_swing * 0.85, [3.2, 0.0, -10.8], [8.8, 10.2, -5.2], 2.2, hide, hoof, tint);
                draw_leg_foot(draw, [-6.0, 10.0, 8.5], -leg_swing * 0.85, [-8.8, 0.0, 5.7], [-3.2, 10.2, 11.3], 2.2, hide, hoof, tint);
                draw_leg_foot(draw, [6.0, 10.0, 8.5], leg_swing * 0.85, [3.2, 0.0, 5.7], [8.8, 10.2, 11.3], 2.2, hide, hoof, tint);
                // Layered heavy armor plates
                draw_box(draw, [-9.0, 9.0, -12.2], [9.0, 24.8 + breath, 12.6], hide, tint);
                draw_box(draw, [-9.8, 12.0, -9.8], [9.8, 26.0 + breath, -2.2], hide, tint);
                draw_box(draw, [-9.6, 12.0, 2.0], [9.6, 25.0 + breath, 9.8], hide, tint);
                draw_swing_limb(draw, [0.0, 20.0, 12.6], (age * 0.16).sin() * 14.0, [0.0, 0.0, 1.0], [-0.9, 12.0, 12.6], [0.9, 20.0, 14.2], hide, tint);
                // Armored head + sweeping curved twin horns!
                draw.push();
                draw.rotate_about([0.0, 1.0, 0.0], head_yaw * 0.55, [0.0, 18.0 / 16.0, -12.0 / 16.0]);
                draw_head_box(draw, [-6.2, 12.0, -23.2], [6.2, 23.2, -11.5], hide, face, tint);
                draw_box(draw, [-4.6, 12.5, -28.4], [4.6, 18.8, -22.5], hide, tint);
                // Tapered 2-part curved main horn + rear horn
                draw_box(draw, [-2.0, 18.6, -28.8], [2.0, 25.0, -25.0], ivory, tint);
                draw_box(draw, [-1.2, 24.5, -29.8], [1.2, 30.2, -26.5], ivory, tint);
                draw_box(draw, [-1.4, 19.0, -24.2], [1.4, 24.5, -21.5], ivory, tint);
                draw_box(draw, [-6.6, 22.8, -14.8], [-4.2, 27.0, -12.5], hide, tint);
                draw_box(draw, [4.2, 22.8, -14.8], [6.6, 27.0, -12.5], hide, tint);
                draw.pop();
            }

            CreatureShape::Orca => {
                let skin = "poke_beasts:block/mob_orca_skin";
                let face = "poke_beasts:block/mob_orca_face";
                let swim = (age * 0.22).sin() * 14.0;
                draw_box(draw, [-7.6, 4.4 + idle_bob, -15.0], [7.6, 16.8 + idle_bob, 11.0], skin, tint);
                draw_box(draw, [-6.0, 3.6 + idle_bob, -13.0], [6.0, 6.8 + idle_bob, 9.0], belly, tint);
                draw_head_box(draw, [-6.4, 5.2 + idle_bob, -25.5], [6.4, 15.2 + idle_bob, -14.5], skin, face, tint);
                // Iconic white eye patches on both sides of head!
                draw_box(draw, [-6.8, 10.6 + idle_bob, -21.5], [-6.0, 13.0 + idle_bob, -16.5], belly, tint);
                draw_box(draw, [6.0, 10.6 + idle_bob, -21.5], [6.8, 13.0 + idle_bob, -16.5], belly, tint);
                // Towering swept dorsal fin
                draw_box(draw, [-1.4, 16.8 + idle_bob, -4.5], [1.4, 26.0 + idle_bob, 3.0], skin, tint);
                draw_box(draw, [-1.1, 25.0 + idle_bob, -1.5], [1.1, 31.8 + idle_bob, 4.5], skin, tint);
                draw_swing_limb(draw, [-7.6, 6.5 + idle_bob, -4.0], -10.0, [0.0, 0.0, 1.0], [-19.0, 5.2 + idle_bob, -7.8], [-7.6, 7.6 + idle_bob, 2.8], skin, tint);
                draw_swing_limb(draw, [7.6, 6.5 + idle_bob, -4.0], 10.0, [0.0, 0.0, 1.0], [7.6, 5.2 + idle_bob, -7.8], [19.0, 7.6 + idle_bob, 2.8], skin, tint);
                draw_swing_limb(draw, [0.0, 10.0 + idle_bob, 11.0], swim, [1.0, 0.0, 0.0], [-4.5, 6.5 + idle_bob, 11.0], [4.5, 13.5 + idle_bob, 24.5], skin, tint);
                draw_swing_limb(draw, [0.0, 10.0 + idle_bob, 11.0], swim * 1.4, [1.0, 0.0, 0.0], [-15.0, 8.8 + idle_bob, 23.5], [15.0, 11.2 + idle_bob, 31.0], skin, tint);
            }

            CreatureShape::ArcticFox => {
                let fur = "poke_beasts:block/mob_arctic_fox_fur";
                let face = "poke_beasts:block/mob_arctic_fox_face";
                draw_leg_foot(draw, [-3.0, 7.0, -5.5], leg_swing * 1.2, [-4.2, 0.0, -6.7], [-1.8, 7.2, -4.3], 1.6, fur, hoof, tint);
                draw_leg_foot(draw, [3.0, 7.0, -5.5], -leg_swing * 1.2, [1.8, 0.0, -6.7], [4.2, 7.2, -4.3], 1.6, fur, hoof, tint);
                draw_leg_foot(draw, [-3.0, 7.0, 5.5], -leg_swing * 1.2, [-4.2, 0.0, 4.3], [-1.8, 7.2, 6.7], 1.6, fur, hoof, tint);
                draw_leg_foot(draw, [3.0, 7.0, 5.5], leg_swing * 1.2, [1.8, 0.0, 4.3], [4.2, 7.2, 6.7], 1.6, fur, hoof, tint);
                draw_box(draw, [-4.4, 6.5, -7.6], [4.4, 13.4 + breath, 7.6], fur, tint);
                draw_box(draw, [-4.8, 7.5, -8.4], [4.8, 12.6, -4.0], belly, tint);
                draw.push();
                draw.rotate_about([0.0, 1.0, 0.0], head_yaw, [0.0, 11.0 / 16.0, -7.5 / 16.0]);
                draw_head_box(draw, [-4.1, 8.6, -14.8], [4.1, 14.8, -7.0], fur, face, tint);
                draw_box(draw, [-2.0, 8.8, -18.8], [2.0, 11.6, -14.8], fur, tint);
                draw_box(draw, [-1.0, 10.6, -19.4], [1.0, 11.8, -18.4], hoof, tint);
                draw_box(draw, [-4.4, 14.8, -10.2], [-2.0, 18.6, -8.2], fur, tint);
                draw_box(draw, [2.0, 14.8, -10.2], [4.4, 18.6, -8.2], fur, tint);
                draw.pop();
                let tw = (age * 0.20).sin() * 22.0;
                draw_swing_limb(draw, [0.0, 10.5, 7.6], tw, [0.0, 1.0, 0.0], [-2.8, 8.0, 7.6], [2.8, 13.4, 17.5], fur, tint);
                draw_swing_limb(draw, [0.0, 10.5, 7.6], tw * 1.35, [0.0, 1.0, 0.0], [-2.0, 8.8, 17.0], [2.0, 12.6, 22.5], belly, tint);
            }

            CreatureShape::Phoenix => {
                let fea = "poke_beasts:block/mob_phoenix_feathers";
                let face = "poke_beasts:block/mob_phoenix_face";
                draw.set_light(0x00F0_00F0);
                draw_box(draw, [-3.0, 0.0, -2.0], [-1.2, 6.0, 1.5], gold_flame, tint);
                draw_box(draw, [1.2, 0.0, -2.0], [3.0, 6.0, 1.5], gold_flame, tint);
                draw_box(draw, [-5.2, 7.0 + idle_bob, -8.0], [5.2, 16.6 + idle_bob, 8.0], fea, tint);
                draw_box(draw, [-3.8, 8.5 + idle_bob, -8.8], [3.8, 15.0 + idle_bob, -6.5], gold_flame, tint);
                draw.push();
                draw.rotate_about([0.0, 1.0, 0.0], head_yaw, [0.0, 17.0 / 16.0, -7.0 / 16.0]);
                draw_head_box(draw, [-3.8, 15.0 + idle_bob, -14.2], [3.8, 22.2 + idle_bob, -6.5], fea, face, tint);
                draw_box(draw, [-1.5, 16.0 + idle_bob, -18.5], [1.5, 19.0 + idle_bob, -14.2], gold_flame, tint);
                // Twin royal flame crown plumes!
                draw_box(draw, [-1.4, 21.8 + idle_bob, -12.0], [1.4, 28.5 + idle_bob, -7.5], gold_flame, tint);
                draw_box(draw, [-2.8, 21.0 + idle_bob, -9.0], [-1.0, 26.0 + idle_bob, -5.0], fea, tint);
                draw_box(draw, [1.0, 21.0 + idle_bob, -9.0], [2.8, 26.0 + idle_bob, -5.0], fea, tint);
                draw.pop();
                // 2-segment blazing crimson + golden-tip flexible wings!
                draw_wing_2seg(draw, [-5.2, 14.8 + idle_bob, -1.0], -1.0, age, wing_speed + 0.06, 13.5, 13.0, 11.5, fea, gold_flame, tint);
                draw_wing_2seg(draw, [5.2, 14.8 + idle_bob, -1.0], 1.0, age, wing_speed + 0.06, 13.5, 13.0, 11.5, fea, gold_flame, tint);
                // Flowing 3-plume flame tail + orbiting golden embers
                let tw = (age * 0.22).sin() * 14.0;
                draw_swing_limb(draw, [0.0, 11.5 + idle_bob, 8.0], tw, [1.0, 0.0, 0.0], [-2.0, 10.0 + idle_bob, 8.0], [2.0, 12.2 + idle_bob, 30.0], gold_flame, tint);
                draw_swing_limb(draw, [-3.5, 11.5 + idle_bob, 8.0], -tw, [1.0, 0.0, 0.0], [-5.2, 10.2 + idle_bob, 8.0], [-2.4, 12.0 + idle_bob, 25.0], fea, tint);
                draw_swing_limb(draw, [3.5, 11.5 + idle_bob, 8.0], -tw, [1.0, 0.0, 0.0], [2.4, 10.2 + idle_bob, 8.0], [5.2, 12.0 + idle_bob, 25.0], fea, tint);
                draw_orbit_shard(draw, [0.0, 16.0, 0.0], 13.5, age * 0.14, (age * 0.2).sin() * 2.0, 1.3, gold_flame, tint);
                draw_orbit_shard(draw, [0.0, 16.0, 0.0], 13.5, age * 0.14 + 3.14, -(age * 0.2).sin() * 2.0, 1.3, fea, tint);
            }

            // === 5 CUSTOM 3D MONSTERS (UPGRADED WITH ORBITING RUNES, CLAWS & 2-SEG WINGS!) ===
            CreatureShape::ShadowStalker => {
                let body = "poke_beasts:block/mob_shadow_body";
                let face = "poke_beasts:block/mob_shadow_face";
                draw_leg_foot(draw, [-3.5, 16.0, 0.0], leg_swing, [-5.5, 0.0, -2.0], [-1.5, 16.0, 2.0], 2.2, body, hoof, tint);
                draw_leg_foot(draw, [3.5, 16.0, 0.0], -leg_swing, [1.5, 0.0, -2.0], [5.5, 16.0, 2.0], 2.2, body, hoof, tint);
                draw_box(draw, [-5.2, 15.0, -3.6], [5.2, 31.5 + breath, 3.6], body, tint);
                // Tattered spectral shadow cloak hem
                draw_box(draw, [-5.8, 10.0, 2.5], [5.8, 28.0, 4.6], body, tint);
                // Orbiting void shoulder runes
                let float_y = (age * 0.18).sin() * 1.8;
                draw_box(draw, [-10.5, 27.0 + float_y, -2.5], [-6.8, 34.8 + float_y, 2.5], face, tint);
                draw_box(draw, [6.8, 27.0 - float_y, -2.5], [10.5, 34.8 - float_y, 2.5], face, tint);
                draw_orbit_shard(draw, [0.0, 24.0, 0.0], 11.5, age * 0.12, float_y, 1.5, face, tint);
                draw_orbit_shard(draw, [0.0, 24.0, 0.0], 11.5, age * 0.12 + 3.14, -float_y, 1.5, face, tint);
                // Long clawed slashing arms
                draw_leg_foot(draw, [-6.5, 29.0, 0.0], -leg_swing * 0.9 - 25.0, [-8.5, 9.0, -2.0], [-5.0, 29.0, 2.0], 3.0, body, face, tint);
                draw_leg_foot(draw, [6.5, 29.0, 0.0], leg_swing * 0.9 - 25.0, [5.0, 9.0, -2.0], [8.5, 29.0, 2.0], 3.0, body, face, tint);
                draw.push();
                draw.set_light(0x00F0_00F0);
                draw.rotate_about([0.0, 1.0, 0.0], head_yaw, [0.0, 31.0 / 16.0, 0.0]);
                draw_head_box(draw, [-4.6, 31.2, -4.6], [4.6, 40.4, 4.6], body, face, tint);
                // Jagged void crown horns
                draw_box(draw, [-4.8, 40.4, -2.0], [-2.8, 46.0, 1.0], face, tint);
                draw_box(draw, [2.8, 40.4, -2.0], [4.8, 46.0, 1.0], face, tint);
                draw.pop();
            }

            CreatureShape::MagmaDrake => {
                let sc = "poke_beasts:block/mob_magma_scales";
                let face = "poke_beasts:block/mob_magma_face";
                draw.set_light(0x00F0_00F0);
                draw_leg_foot(draw, [-5.0, 9.0, -5.0], leg_swing, [-7.2, 0.0, -7.2], [-2.8, 9.2, -2.8], 2.2, sc, gold_flame, tint);
                draw_leg_foot(draw, [5.0, 9.0, -5.0], -leg_swing, [2.8, 0.0, -7.2], [7.2, 9.2, -2.8], 2.2, sc, gold_flame, tint);
                draw_leg_foot(draw, [-5.0, 9.0, 7.0], -leg_swing, [-7.2, 0.0, 4.8], [-2.8, 9.2, 9.2], 2.2, sc, gold_flame, tint);
                draw_leg_foot(draw, [5.0, 9.0, 7.0], leg_swing, [2.8, 0.0, 4.8], [7.2, 9.2, 9.2], 2.2, sc, gold_flame, tint);
                draw_box(draw, [-6.6, 8.2 + idle_bob, -10.5], [6.6, 19.4 + idle_bob, 10.5], sc, tint);
                // Glowing lava spine ridges
                for z in [-7.0_f32, -2.0, 3.0, 8.0] {
                    draw_box(draw, [-1.4, 19.4 + idle_bob, z - 1.2], [1.4, 23.0 + idle_bob, z + 1.2], gold_flame, tint);
                }
                draw_box(draw, [-3.6, 17.0 + idle_bob, -15.5], [3.6, 27.4 + idle_bob, -8.0], sc, tint);
                draw.push();
                draw.rotate_about([0.0, 1.0, 0.0], head_yaw, [0.0, 24.0 / 16.0, -12.0 / 16.0]);
                draw_head_box(draw, [-4.6, 22.0 + idle_bob, -22.5], [4.6, 30.2 + idle_bob, -13.0], sc, face, tint);
                draw_box(draw, [-3.1, 22.5 + idle_bob, -28.0], [3.1, 26.8 + idle_bob, -22.5], sc, tint);
                draw_box(draw, [-4.4, 30.2 + idle_bob, -15.5], [-2.5, 36.2 + idle_bob, -12.5], gold_flame, tint);
                draw_box(draw, [2.5, 30.2 + idle_bob, -15.5], [4.4, 36.2 + idle_bob, -12.5], gold_flame, tint);
                draw.pop();
                // 2-segment flexible fiery dragon wings!
                draw_wing_2seg(draw, [-6.6, 17.8 + idle_bob, -1.5], -1.0, age, wing_speed, 13.0, 12.5, 12.0, sc, gold_flame, tint);
                draw_wing_2seg(draw, [6.6, 17.8 + idle_bob, -1.5], 1.0, age, wing_speed, 13.0, 12.5, 12.0, sc, gold_flame, tint);
                let tw = (age * 0.16).sin() * 18.0;
                draw_swing_limb(draw, [0.0, 13.0 + idle_bob, 10.5], tw, [0.0, 1.0, 0.0], [-2.6, 10.5 + idle_bob, 10.5], [2.6, 15.5 + idle_bob, 23.0], sc, tint);
                draw_swing_limb(draw, [0.0, 13.0 + idle_bob, 10.5], tw * 1.4, [0.0, 1.0, 0.0], [-3.2, 11.2 + idle_bob, 22.0], [3.2, 14.8 + idle_bob, 31.0], gold_flame, tint);
            }

            CreatureShape::FrostGolem => {
                let ice = "poke_beasts:block/mob_frost_crystal";
                let face = "poke_beasts:block/mob_frost_face";
                draw_leg_foot(draw, [-6.0, 14.0, 0.0], leg_swing * 0.7, [-9.5, 0.0, -3.5], [-2.5, 14.0, 3.5], 2.5, ice, face, tint);
                draw_leg_foot(draw, [6.0, 14.0, 0.0], -leg_swing * 0.7, [2.5, 0.0, -3.5], [9.5, 14.0, 3.5], 2.5, ice, face, tint);
                draw_box(draw, [-11.2, 13.0, -6.6], [11.2, 33.4 + breath, 6.6], ice, tint);
                // Glowing cyan core crystal in chest!
                draw.push();
                draw.set_light(0x00F0_00F0);
                draw_box(draw, [-3.6, 20.0, -7.4], [3.6, 27.5, -5.8], belly, tint);
                // Orbiting glacial ice shards!
                for k in 0..3 {
                    let ang = age * 0.10 + (k as f32) * 2.094;
                    draw_orbit_shard(draw, [0.0, 26.0, 0.0], 17.5, ang, (age * 0.16 + k as f32).sin() * 2.4, 1.8, face, tint);
                }
                draw.pop();
                draw_box(draw, [-15.5, 30.0, -4.5], [-9.0, 40.2, 4.5], face, tint);
                draw_box(draw, [9.0, 30.0, -4.5], [15.5, 40.2, 4.5], face, tint);
                draw_leg_foot(draw, [-13.5, 30.0, 0.0], -leg_swing, [-17.8, 7.5, -4.2], [-11.0, 30.0, 4.2], 4.5, ice, face, tint);
                draw_leg_foot(draw, [13.5, 30.0, 0.0], leg_swing, [11.0, 7.5, -4.2], [17.8, 30.0, 4.2], 4.5, ice, face, tint);
                draw.push();
                draw.set_light(0x00F0_00F0);
                draw.rotate_about([0.0, 1.0, 0.0], head_yaw, [0.0, 33.0 / 16.0, 0.0]);
                draw_head_box(draw, [-5.6, 33.2, -5.6], [5.6, 43.4, 5.6], ice, face, tint);
                draw.pop();
            }

            CreatureShape::StormGriffin => {
                let fea = "poke_beasts:block/mob_storm_feathers";
                let face = "poke_beasts:block/mob_storm_face";
                let gold = "poke_beasts:block/mob_lion_fur";
                draw_leg_foot(draw, [-4.5, 10.0, -7.0], leg_swing, [-6.5, 0.0, -9.0], [-2.5, 10.2, -5.0], 2.0, gold, gold_flame, tint);
                draw_leg_foot(draw, [4.5, 10.0, -7.0], -leg_swing, [2.5, 0.0, -9.0], [6.5, 10.2, -5.0], 2.0, gold, gold_flame, tint);
                draw_leg_foot(draw, [-4.5, 10.0, 7.0], -leg_swing, [-6.5, 0.0, 5.0], [-2.5, 10.2, 9.0], 2.0, gold, ivory, tint);
                draw_leg_foot(draw, [4.5, 10.0, 7.0], leg_swing, [2.5, 0.0, 5.0], [6.5, 10.2, 9.0], 2.0, gold, ivory, tint);
                draw_box(draw, [-6.2, 9.5 + idle_bob, -10.8], [6.2, 19.8 + idle_bob, 10.8], fea, tint);
                draw_box(draw, [-5.2, 11.0 + idle_bob, -11.5], [5.2, 18.0 + idle_bob, -6.0], gold, tint);
                draw.push();
                draw.set_light(0x00F0_00F0);
                draw.rotate_about([0.0, 1.0, 0.0], head_yaw, [0.0, 18.0 / 16.0, -10.5 / 16.0]);
                draw_head_box(draw, [-4.6, 15.0 + idle_bob, -18.8], [4.6, 24.2 + idle_bob, -10.0], fea, face, tint);
                draw_box(draw, [-2.0, 16.0 + idle_bob, -23.5], [2.0, 19.6 + idle_bob, -18.8], gold_flame, tint);
                // Swept lightning ear tufts & crest
                draw_box(draw, [-1.5, 24.2 + idle_bob, -16.5], [1.5, 28.8 + idle_bob, -11.0], gold_flame, tint);
                draw_box(draw, [-5.8, 22.5 + idle_bob, -14.5], [-4.0, 26.8 + idle_bob, -11.5], gold_flame, tint);
                draw_box(draw, [4.0, 22.5 + idle_bob, -14.5], [5.8, 26.8 + idle_bob, -11.5], gold_flame, tint);
                draw.pop();
                // 2-segment storm wings with golden lightning tips!
                draw_wing_2seg(draw, [-6.2, 18.2 + idle_bob, -1.5], -1.0, age, wing_speed + 0.04, 13.0, 12.5, 11.5, fea, gold_flame, tint);
                draw_wing_2seg(draw, [6.2, 18.2 + idle_bob, -1.5], 1.0, age, wing_speed + 0.04, 13.0, 12.5, 11.5, fea, gold_flame, tint);
                let tw = (age * 0.20).sin() * 20.0;
                draw_swing_limb(draw, [0.0, 16.0 + idle_bob, 10.8], tw, [0.0, 1.0, 0.0], [-1.2, 13.0 + idle_bob, 10.8], [1.2, 15.5 + idle_bob, 23.0], gold, tint);
                draw_swing_limb(draw, [0.0, 16.0 + idle_bob, 10.8], tw * 1.3, [0.0, 1.0, 0.0], [-2.2, 12.2 + idle_bob, 22.0], [2.2, 16.2 + idle_bob, 26.5], gold_flame, tint);
            }

            CreatureShape::CrystalDragon => {
                let cry = "poke_beasts:block/mob_crystal_scales";
                let face = "poke_beasts:block/mob_crystal_face";
                let ice = "poke_beasts:block/mob_frost_crystal";
                draw.set_light(0x00F0_00F0);
                draw_leg_foot(draw, [-5.5, 10.0, -6.5], leg_swing, [-7.8, 0.0, -8.8], [-3.2, 10.2, -4.2], 2.4, cry, ice, tint);
                draw_leg_foot(draw, [5.5, 10.0, -6.5], -leg_swing, [3.2, 0.0, -8.8], [7.8, 10.2, -4.2], 2.4, cry, ice, tint);
                draw_leg_foot(draw, [-5.5, 10.0, 8.0], -leg_swing, [-7.8, 0.0, 5.7], [-3.2, 10.2, 10.3], 2.4, cry, ice, tint);
                draw_leg_foot(draw, [5.5, 10.0, 8.0], leg_swing, [3.2, 0.0, 5.7], [7.8, 10.2, 10.3], 2.4, cry, ice, tint);
                draw_box(draw, [-7.6, 9.0 + idle_bob, -12.2], [7.6, 21.4 + idle_bob, 12.2], cry, tint);
                draw_box(draw, [-5.8, 8.4 + idle_bob, -10.5], [5.8, 10.8 + idle_bob, 10.5], ice, tint);
                for (z, h) in [(-8.5_f32, 27.0), (-1.5, 29.0), (5.5, 26.5)] {
                    draw_box(draw, [-1.8, 21.4 + idle_bob, z - 2.0], [1.8, h + idle_bob, z + 2.0], ice, tint);
                }
                draw_box(draw, [-3.8, 19.0 + idle_bob, -18.2], [3.8, 30.5 + idle_bob, -10.0], cry, tint);
                draw.push();
                draw.rotate_about([0.0, 1.0, 0.0], head_yaw, [0.0, 27.0 / 16.0, -15.0 / 16.0]);
                draw_head_box(draw, [-5.0, 24.5 + idle_bob, -26.2], [5.0, 33.8 + idle_bob, -16.0], cry, face, tint);
                draw_box(draw, [-3.2, 25.0 + idle_bob, -32.6], [3.2, 29.6 + idle_bob, -26.2], cry, tint);
                // Majestic 2-tier swept prism crown horns
                draw_box(draw, [-4.8, 33.8 + idle_bob, -19.5], [-2.8, 41.5 + idle_bob, -16.8], ice, tint);
                draw_box(draw, [2.8, 33.8 + idle_bob, -19.5], [4.8, 41.5 + idle_bob, -16.8], ice, tint);
                draw_box(draw, [-1.5, 33.8 + idle_bob, -21.5], [1.5, 38.5 + idle_bob, -19.0], face, tint);
                draw.pop();
                // 2-segment luminous crystalline dragon wings!
                draw_wing_2seg(draw, [-7.6, 19.4 + idle_bob, -1.5], -1.0, age, wing_speed + 0.02, 15.0, 14.5, 13.5, cry, ice, tint);
                draw_wing_2seg(draw, [7.6, 19.4 + idle_bob, -1.5], 1.0, age, wing_speed + 0.02, 15.0, 14.5, 13.5, cry, ice, tint);
                // 3 orbiting prism shards!
                for k in 0..3 {
                    let ang = age * 0.13 + (k as f32) * 2.094;
                    draw_orbit_shard(draw, [0.0, 18.0 + idle_bob, 0.0], 17.0, ang, (age * 0.2 + k as f32).sin() * 2.5, 1.7, ice, tint);
                }
                let tw = (age * 0.16).sin() * 18.0;
                draw_swing_limb(draw, [0.0, 14.5 + idle_bob, 12.2], tw, [0.0, 1.0, 0.0], [-3.0, 11.5 + idle_bob, 12.2], [3.0, 17.5 + idle_bob, 28.0], cry, tint);
                draw_swing_limb(draw, [0.0, 14.5 + idle_bob, 12.2], tw * 1.4, [0.0, 1.0, 0.0], [-5.2, 13.0 + idle_bob, 27.0], [5.2, 16.0 + idle_bob, 36.5], ice, tint);
            }
        }

        draw.pop();
        Ok(())
    }
}
