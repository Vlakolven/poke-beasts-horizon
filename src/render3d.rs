//! High-detail articulated 3D voxel renderers for all 20 custom PokeBeasts creatures (v3.2.0).
//! Works automatically BOTH in the 3D world AND inside the 3D GUI (`DrawContext::entity`).
//! Features 64x64 species-specific hand-shaded textures, angled anatomical silhouettes,
//! 2-joint articulated limbs with sculpted paws/claws/hooves, 3-tier feathered/dragon wings,
//! 3-segment sinusoidal flowing tails, articulated snapping jaws, layered manes/armor plates,
//! orbiting mythical runes/crystals, chest breathing, and Shiny/Alpha Boss tinting!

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

/// Rotated sculpted cuboid pivoting around `pivot_texels` (enables organic sloped backs, curved horns & angled ears!).
#[allow(clippy::too_many_arguments)]
fn draw_box_rot(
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
    let p = [pivot_texels[0] / 16.0, pivot_texels[1] / 16.0, pivot_texels[2] / 16.0];
    draw.rotate_about(axis, angle_deg, p);
    draw_box(draw, from, to, sprite, tint);
    draw.pop();
}

/// 2-joint articulated limb (upper thigh/shoulder + bending knee/ankle + flared paw/hoof + optional front claws!).
#[allow(clippy::too_many_arguments)]
fn draw_leg_2seg(
    draw: &mut dyn BlockEntityDrawContext,
    pivot: [f32; 3],
    swing_deg: f32,
    from: [f32; 3],
    to: [f32; 3],
    foot_h: f32,
    leg_tex: &str,
    foot_tex: &str,
    claw_tex: Option<&str>,
    tint: u32,
) {
    draw.push();
    let p = [pivot[0] / 16.0, pivot[1] / 16.0, pivot[2] / 16.0];
    draw.rotate_about([1.0, 0.0, 0.0], swing_deg, p);

    let mid_y = from[1] + (to[1] - from[1]) * 0.52;
    let w = to[0] - from[0];
    let d = to[2] - from[2];
    // Sculpted muscular upper thigh (slightly wider)
    draw_box(
        draw,
        [from[0] - w * 0.08, mid_y + 0.1, from[2] - d * 0.08],
        [to[0] + w * 0.08, to[1], to[2] + d * 0.08],
        leg_tex,
        tint,
    );

    // Subtle knee bend on lower shin (inset cleanly to prevent coplanar Z-fighting with thigh/foot)
    let knee_bend = (-swing_deg * 0.28).clamp(-14.0, 18.0);
    let kp = [(from[0] + to[0]) * 0.5 / 16.0, mid_y / 16.0, (from[2] + to[2]) * 0.5 / 16.0];
    draw.rotate_about([1.0, 0.0, 0.0], knee_bend, kp);
    draw_box(
        draw,
        [from[0] + w * 0.06, from[1] + foot_h + 0.08, from[2] + d * 0.06],
        [to[0] - w * 0.06, mid_y + 0.25, to[2] - d * 0.06],
        leg_tex,
        tint,
    );
    // Flared sculpted paw / hoof base
    draw_box(
        draw,
        [from[0] - 0.35, from[1], from[2] - 0.65],
        [to[0] + 0.35, from[1] + foot_h, to[2] + 0.25],
        foot_tex,
        tint,
    );
    // Optional distinct 3D front toes/claws (clear of foot faces so they never Z-fight)
    if let Some(ct) = claw_tex {
        let cx0 = from[0] + w * 0.15;
        let cx1 = (from[0] + to[0]) * 0.5;
        let cx2 = to[0] - w * 0.15;
        let cw = (w * 0.12).clamp(0.28, 0.75);
        for cx in [cx0, cx1, cx2] {
            draw_box(
                draw,
                [cx - cw, from[1] + 0.06, from[2] - 1.35],
                [cx + cw, from[1] + foot_h * 0.62, from[2] - 0.68],
                ct,
                tint,
            );
        }
    }
    draw.pop();
}

/// Sculpted 3D ear with subtle outer frame + soft inner ear color!
#[allow(clippy::too_many_arguments)]
fn draw_ear(
    draw: &mut dyn BlockEntityDrawContext,
    pivot: [f32; 3],
    tilt_deg: f32,
    from: [f32; 3],
    to: [f32; 3],
    outer_tex: &str,
    inner_tex: &str,
    tint: u32,
) {
    draw.push();
    let p = [pivot[0] / 16.0, pivot[1] / 16.0, pivot[2] / 16.0];
    draw.rotate_about([0.0, 0.0, 1.0], tilt_deg, p);
    draw_box(draw, from, to, outer_tex, tint);
    let inset_x = (to[0] - from[0]) * 0.22;
    let inset_y = (to[1] - from[1]) * 0.20;
    draw_box(
        draw,
        [from[0] + inset_x, from[1] + inset_y, from[2] - 0.22],
        [to[0] - inset_x, to[1] - inset_y, from[2] + 0.25],
        inner_tex,
        tint,
    );
    draw.pop();
}

/// 3-segment smooth sinusoidal flowing tail (base -> mid -> fanned/tufted tip).
#[allow(clippy::too_many_arguments)]
fn draw_tail_3seg(
    draw: &mut dyn BlockEntityDrawContext,
    root: [f32; 3],
    axis: [f32; 3],
    age: f32,
    speed: f32,
    amp: f32,
    seg_len: f32,
    base_rad: [f32; 2],
    body_tex: &str,
    tip_tex: &str,
    tip_flare: f32,
    tint: u32,
) {
    let p1 = (age * speed).sin() * amp;
    let p2 = (age * speed - 0.75).sin() * amp * 1.15;
    let p3 = (age * speed - 1.50).sin() * amp * 1.30;

    draw.push();
    // Segment 1
    draw.rotate_about(axis, p1, [root[0] / 16.0, root[1] / 16.0, root[2] / 16.0]);
    draw_box(
        draw,
        [root[0] - base_rad[0], root[1] - base_rad[1], root[2]],
        [root[0] + base_rad[0], root[1] + base_rad[1], root[2] + seg_len],
        body_tex,
        tint,
    );
    // Segment 2
    let z2 = root[2] + seg_len;
    draw.rotate_about(axis, p2, [root[0] / 16.0, root[1] / 16.0, z2 / 16.0]);
    let r2x = base_rad[0] * 0.74;
    let r2y = base_rad[1] * 0.74;
    draw_box(
        draw,
        [root[0] - r2x, root[1] - r2y, z2 - 0.4],
        [root[0] + r2x, root[1] + r2y, z2 + seg_len * 0.92],
        body_tex,
        tint,
    );
    // Segment 3 (sculpted tuft / fin / spade!)
    let z3 = z2 + seg_len * 0.88;
    draw.rotate_about(axis, p3, [root[0] / 16.0, root[1] / 16.0, z3 / 16.0]);
    let r3x = (base_rad[0] * 0.55 * tip_flare).max(0.75);
    let r3y = (base_rad[1] * 0.58 * tip_flare.min(1.6)).max(0.75);
    draw_box(
        draw,
        [root[0] - r3x, root[1] - r3y, z3 - 0.4],
        [root[0] + r3x, root[1] + r3y, z3 + seg_len * 0.85],
        tip_tex,
        tint,
    );
    draw.pop();
}

/// 3-tier sculpted wing with shoulder bone ridge, phase-delayed outer wing & 3 fanned individual wingtip feathers/fingers!
#[allow(clippy::too_many_arguments)]
fn draw_wing_3tier(
    draw: &mut dyn BlockEntityDrawContext,
    shoulder: [f32; 3],
    side: f32, // -1.0 = left (-X), +1.0 = right (+X)
    age: f32,
    speed: f32,
    inner_span: f32,
    outer_span: f32,
    chord: f32,
    bone_tex: &str,
    inner_tex: &str,
    tip_tex: &str,
    tint: u32,
) {
    let phase = age * speed;
    let inner_ang = phase.sin() * 36.0 * (-side);
    let outer_ang = (phase - 0.75).sin() * 26.0 * (-side);

    draw.push();
    let sp = [shoulder[0] / 16.0, shoulder[1] / 16.0, shoulder[2] / 16.0];
    draw.rotate_about([0.0, 0.0, 1.0], inner_ang, sp);

    let (ix0, ix1) = if side < 0.0 {
        (shoulder[0] - inner_span, shoulder[0])
    } else {
        (shoulder[0], shoulder[0] + inner_span)
    };
    // Sculpted leading wing-arm bone ridge (non-overlapping Z with inner deck)
    draw_box(
        draw,
        [ix0, shoulder[1] - 0.4, shoulder[2] - chord * 0.56],
        [ix1, shoulder[1] + 1.4, shoulder[2] - chord * 0.34],
        bone_tex,
        tint,
    );
    // Inner secondary feather / membrane deck (inset X slightly so edges never Z-fight)
    draw_box(
        draw,
        [ix0 + 0.12, shoulder[1] - 0.7, shoulder[2] - chord * 0.33],
        [ix1 - 0.12, shoulder[1] + 0.8, shoulder[2] + chord * 0.48],
        inner_tex,
        tint,
    );

    // Outer articulated wrist pivoting at the elbow!
    let elbow_x = if side < 0.0 { ix0 } else { ix1 };
    let ep = [elbow_x / 16.0, shoulder[1] / 16.0, shoulder[2] / 16.0];
    draw.rotate_about([0.0, 0.0, 1.0], outer_ang, ep);
    let (ox0, ox1) = if side < 0.0 {
        (elbow_x - outer_span * 0.72, elbow_x - 0.14)
    } else {
        (elbow_x + 0.14, elbow_x + outer_span * 0.72)
    };
    // Outer leading edge + main primary deck
    draw_box(
        draw,
        [ox0, shoulder[1] - 0.3, shoulder[2] - chord * 0.50],
        [ox1, shoulder[1] + 1.0, shoulder[2] - chord * 0.30],
        bone_tex,
        tint,
    );
    draw_box(
        draw,
        [ox0 + 0.12, shoulder[1] - 0.5, shoulder[2] - chord * 0.29],
        [ox1 - 0.12, shoulder[1] + 0.65, shoulder[2] + chord * 0.38],
        tip_tex,
        tint,
    );

    // 3 individual fanned wingtip primary feathers / dragon wing fingers (staggered Y to avoid coplanar overlap)!
    let tip_root_x = if side < 0.0 { ox0 } else { ox1 };
    let f_len = outer_span * 0.48;
    for (idx, z_off, fan_deg) in [
        (0_i32, -chord * 0.28, -10.0_f32),
        (1_i32, 0.0, 2.0_f32),
        (2_i32, chord * 0.24, 15.0_f32),
    ] {
        let len = f_len * (1.0 - (idx as f32) * 0.14);
        let y_off = (1 - idx) as f32 * 0.10;
        let (fx0, fx1) = if side < 0.0 {
            (tip_root_x - len, tip_root_x - 0.05)
        } else {
            (tip_root_x + 0.05, tip_root_x + len)
        };
        draw_box_rot(
            draw,
            [tip_root_x, shoulder[1], shoulder[2] + z_off],
            fan_deg * side,
            [0.0, 1.0, 0.0],
            [fx0, shoulder[1] - 0.30 + y_off, shoulder[2] + z_off - chord * 0.11],
            [fx1, shoulder[1] + 0.42 + y_off, shoulder[2] + z_off + chord * 0.11],
            tip_tex,
            tint,
        );
    }
    draw.pop();
}

/// Floating spinning crystalline shard / ember around mythical creatures!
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
    let p = [x / 16.0, y / 16.0, z / 16.0];
    draw.rotate_about([0.0, 1.0, 0.0], angle.to_degrees() * 1.5, p);
    draw.rotate_about([0.7071, 0.0, 0.7071], 24.0, p);
    draw_box(draw, [x - sz, y - sz * 1.5, z - sz], [x + sz, y + sz * 1.5, z + sz], tex, tint);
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

        // High-visibility Dynamic 3D Attack Animations (0=Lunge/Bite, 1=Slash/Wing, 2=Slam, 3=Breath/Roar)
        let mut attack_tint: Option<u32> = None;
        if let Some((anim_kind, prog)) = crate::ui::entity_attack_anim(entity.id) {
            let wave = (prog * std::f32::consts::PI).sin();
            match anim_kind {
                0 => {
                    // Dramatic wind-up & snap-forward Bite/Lunge!
                    let lunge = if prog < 0.28 {
                        -(prog / 0.28) * 0.35
                    } else {
                        ((prog - 0.28) / 0.72 * std::f32::consts::PI).sin() * 0.95
                    };
                    draw.translate([0.0, wave * 0.28, -lunge]);
                    draw.rotate_about([1.0, 0.0, 0.0], -lunge * 26.0, [0.0, 0.5, 0.0]);
                    if wave > 0.4 {
                        attack_tint = Some(0xFFDD_99);
                    }
                }
                1 => {
                    // Full dramatic 360° Spin-Slash / Wing Strike!
                    let spin = prog * 360.0;
                    draw.translate([0.0, wave * 0.42, -wave * 0.65]);
                    draw.rotate_about([0.0, 1.0, 0.0], spin, [0.0, 0.5, 0.0]);
                    draw.rotate_about([0.0, 0.0, 1.0], wave * 24.0, [0.0, 0.5, 0.0]);
                    if wave > 0.3 {
                        attack_tint = Some(0x99EE_FF);
                    }
                }
                2 => {
                    // Towering Seismic Leap & Ground-Pound Impact Squash!
                    if prog < 0.62 {
                        let lift = (prog / 0.62 * std::f32::consts::PI).sin();
                        draw.translate([0.0, lift * 0.95, -lift * 0.38]);
                        draw.rotate_about([1.0, 0.0, 0.0], lift * 24.0, [0.0, 0.5, 0.0]);
                    } else {
                        let impact = ((prog - 0.62) / 0.38 * std::f32::consts::PI).sin();
                        draw.scale([1.0 + impact * 0.26, 1.0 - impact * 0.24, 1.0 + impact * 0.26]);
                        attack_tint = Some(0xFFAA_66);
                    }
                }
                _ => {
                    // Majestic Rear-Up & Pulsing Elemental Nova / Breath!
                    let pulse = 1.0 + wave * 0.20 + (prog * 22.0).sin().abs() * 0.06 * wave;
                    draw.rotate_about([1.0, 0.0, 0.0], wave * 30.0, [0.0, 0.4, 0.0]);
                    draw.scale([pulse, pulse, pulse]);
                    if wave > 0.25 {
                        attack_tint = Some(0xEECC_FF);
                    }
                }
            }
        }

        let tint = if liv.has_red_overlay {
            0xFF6666
        } else if let Some(at) = attack_tint {
            at
        } else {
            crate::ui::entity_tint_override(entity.id).unwrap_or(0xFFFFFF)
        };
        let leg_swing = (liv.walk_animation_pos * 0.6662).cos() * 38.0 * liv.walk_animation_speed;
        let head_yaw = -liv.y_rot.clamp(-60.0, 60.0);
        let head_pitch = liv.x_rot.clamp(-45.0, 45.0);
        let age = entity.age;
        let idle_bob = (age * 0.08).sin() * 0.42;
        let breath = (age * 0.11).sin() * 0.30;
        let wing_speed = 0.34 + liv.walk_animation_speed * 0.24;

        // Shared clean detail textures (NEVER have eyes on them!)
        let hoof = "poke_beasts:block/mob_dark_hoof";
        let belly = "poke_beasts:block/mob_white_belly";
        let ivory = "poke_beasts:block/mob_ivory";
        let gold_flame = "poke_beasts:block/mob_gold_flame";
        let white_fea = "poke_beasts:block/mob_white_feather";
        let pink_ear = "poke_beasts:block/mob_pink_ear";
        let void_glow = "poke_beasts:block/mob_void_glow";
        let ice_glow = "poke_beasts:block/mob_ice_glow";
        let lava_core = "poke_beasts:block/mob_lava_core";
        let yuzu = "poke_beasts:block/mob_yuzu_orange";

        match self.shape {
            // =========================================================================
            // 1. GIRAFFE — Angled graceful neck, sloped torso, cloven hooves, tufted ossicones
            // =========================================================================
            CreatureShape::Giraffe => {
                let fur = "poke_beasts:block/mob_giraffe_fur";
                let face = "poke_beasts:block/mob_giraffe_face";
                let mane = "poke_beasts:block/mob_bear_fur";
                draw_leg_2seg(draw, [-4.2, 19.0, -7.2], leg_swing, [-5.6, 0.0, -8.6], [-2.8, 19.2, -5.8], 2.4, fur, hoof, None, tint);
                draw_leg_2seg(draw, [4.2, 19.0, -7.2], -leg_swing, [2.8, 0.0, -8.6], [5.6, 19.2, -5.8], 2.4, fur, hoof, None, tint);
                draw_leg_2seg(draw, [-4.0, 17.5, 7.2], -leg_swing, [-5.4, 0.0, 5.8], [-2.6, 17.8, 8.6], 2.4, fur, hoof, None, tint);
                draw_leg_2seg(draw, [4.0, 17.5, 7.2], leg_swing, [2.6, 0.0, 5.8], [5.4, 17.8, 8.6], 2.4, fur, hoof, None, tint);

                // Naturally sloped giraffe torso (tall front shoulders -> tapered hindquarters)
                draw_box_rot(draw, [0.0, 21.0, 0.0], 10.0, [1.0, 0.0, 0.0], [-5.8, 17.0, -10.5], [5.8, 27.6 + breath, 10.2], fur, tint);
                draw_box_rot(draw, [0.0, 21.0, 0.0], 10.0, [1.0, 0.0, 0.0], [-4.5, 16.0, -8.2], [4.5, 18.0, 8.0], belly, tint);
                draw_box(draw, [-4.9, 25.5, -10.2], [4.9, 30.2 + breath, -3.5], fur, tint);

                // Angled 14° forward-soaring neck + bristly dorsal mane along its spine!
                draw.push();
                draw.rotate_about([1.0, 0.0, 0.0], -14.0, [0.0, 27.5 / 16.0, -8.0 / 16.0]);
                draw_box(draw, [-3.2, 26.5, -11.2], [3.2, 38.0, -5.2], fur, tint);
                draw_box(draw, [-2.5, 37.5, -10.6], [2.5, 48.0, -5.8], fur, tint);
                draw_box(draw, [-0.9, 28.0, -5.6], [0.9, 47.4, -3.8], mane, tint);

                // Sculpted giraffe head + flared muzzle + dark nose + inner-pink ears + tufted ossicones
                draw.rotate_about([0.0, 1.0, 0.0], head_yaw, [0.0, 47.0 / 16.0, -8.2 / 16.0]);
                draw.rotate_about([1.0, 0.0, 0.0], 14.0 + head_pitch * 0.5, [0.0, 47.0 / 16.0, -8.2 / 16.0]);
                draw_head_box(draw, [-3.3, 45.2, -13.5], [3.3, 51.4, -5.6], fur, face, tint);
                draw_box(draw, [-2.3, 45.6, -18.8], [2.3, 49.0, -13.2], fur, tint);
                draw_box(draw, [-1.9, 45.2, -18.2], [1.9, 46.2, -13.5], belly, tint);
                draw_box(draw, [-1.6, 46.4, -19.5], [1.6, 48.0, -18.4], hoof, tint);
                // Tufted ossicones (angled slightly outward)
                draw_box_rot(draw, [-2.0, 51.4, -8.5], 8.0, [0.0, 0.0, 1.0], [-2.7, 51.2, -9.2], [-1.3, 55.2, -7.8], fur, tint);
                draw_box_rot(draw, [-2.0, 51.4, -8.5], 8.0, [0.0, 0.0, 1.0], [-3.0, 54.6, -9.5], [-1.0, 56.2, -7.5], hoof, tint);
                draw_box_rot(draw, [2.0, 51.4, -8.5], -8.0, [0.0, 0.0, 1.0], [1.3, 51.2, -9.2], [2.7, 55.2, -7.8], fur, tint);
                draw_box_rot(draw, [2.0, 51.4, -8.5], -8.0, [0.0, 0.0, 1.0], [1.0, 54.6, -9.5], [3.0, 56.2, -7.5], hoof, tint);
                draw_ear(draw, [-3.3, 49.5, -7.8], 24.0, [-6.8, 48.6, -8.6], [-3.2, 50.6, -7.0], fur, pink_ear, tint);
                draw_ear(draw, [3.3, 49.5, -7.8], -24.0, [3.2, 48.6, -8.6], [6.8, 50.6, -7.0], fur, pink_ear, tint);
                draw.pop();

                draw.push();
                draw.rotate_about([1.0, 0.0, 0.0], 62.0, [0.0, 22.0 / 16.0, 9.8 / 16.0]);
                draw_tail_3seg(draw, [0.0, 22.0, 9.8], [0.0, 1.0, 0.0], age, 0.14, 10.0, 4.2, [0.9, 0.9], fur, hoof, 1.8, tint);
                draw.pop();
            }

            // =========================================================================
            // 2. FOREST BEAR — Hulking grizzly hump, 3-clawed paws, expressive cheeks & ears
            // =========================================================================
            CreatureShape::ForestBear => {
                let fur = "poke_beasts:block/mob_bear_fur";
                let face = "poke_beasts:block/mob_bear_face";
                draw_leg_2seg(draw, [-5.6, 10.5, -7.2], leg_swing, [-8.2, 0.0, -9.6], [-3.0, 11.0, -4.8], 2.2, fur, hoof, Some(ivory), tint);
                draw_leg_2seg(draw, [5.6, 10.5, -7.2], -leg_swing, [3.0, 0.0, -9.6], [8.2, 11.0, -4.8], 2.2, fur, hoof, Some(ivory), tint);
                draw_leg_2seg(draw, [-5.6, 10.5, 8.2], -leg_swing, [-8.2, 0.0, 5.8], [-3.0, 11.0, 10.6], 2.2, fur, hoof, Some(ivory), tint);
                draw_leg_2seg(draw, [5.6, 10.5, 8.2], leg_swing, [3.0, 0.0, 5.8], [8.2, 11.0, 10.6], 2.2, fur, hoof, Some(ivory), tint);

                // Layered muscular grizzly body + prominent shoulder hump + chest ruff + fluffy tail
                draw_box(draw, [-8.8, 8.4, -11.5], [8.8, 22.4 + breath, 12.2], fur, tint);
                draw_box(draw, [-7.6, 21.4 + breath, -10.5], [7.6, 25.8 + breath, 1.5], fur, tint);
                draw_box(draw, [-7.4, 10.0, -12.6], [7.4, 21.2 + breath, -10.0], fur, tint);
                draw_box(draw, [-2.8, 15.2, 11.6], [2.8, 19.6, 15.0], fur, tint);

                // Sculpted bear head + wide cheeks + pale snout + dark nose + articulated jaw + inner-pink ears
                draw.push();
                draw.rotate_about([0.0, 1.0, 0.0], head_yaw, [0.0, 17.5 / 16.0, -11.5 / 16.0]);
                draw.rotate_about([1.0, 0.0, 0.0], head_pitch * 0.5, [0.0, 17.5 / 16.0, -11.5 / 16.0]);
                draw_head_box(draw, [-5.8, 12.2, -19.8], [5.8, 22.2, -10.8], fur, face, tint);
                // Fluffy side cheeks + brow ridge
                draw_box(draw, [-6.6, 12.6, -18.2], [6.6, 17.4, -12.6], fur, tint);
                draw_box(draw, [-4.8, 20.6, -20.2], [4.8, 22.4, -18.2], fur, tint);
                // Snout + animated lower jaw + dark glossy nose
                draw_box(draw, [-3.2, 14.0, -24.2], [3.2, 17.6, -19.4], ivory, tint);
                draw_box(draw, [-1.9, 16.2, -25.0], [1.9, 18.2, -23.5], hoof, tint);
                let jaw = ((age * 0.09).sin().max(0.0)) * 7.0;
                draw_box_rot(draw, [0.0, 14.2, -19.4], -jaw, [1.0, 0.0, 0.0], [-2.5, 12.2, -23.4], [2.5, 14.2, -19.2], fur, tint);
                draw_ear(draw, [-5.0, 22.0, -13.5], 12.0, [-6.8, 21.4, -14.8], [-3.4, 24.8, -12.0], fur, pink_ear, tint);
                draw_ear(draw, [5.0, 22.0, -13.5], -12.0, [3.4, 21.4, -14.8], [6.8, 24.8, -12.0], fur, pink_ear, tint);
                draw.pop();
            }

            // =========================================================================
            // 3. LION — 3-tier sculpted royal mane, feline anatomy, articulated roaring jaw, 3-seg tail
            // =========================================================================
            CreatureShape::Lion => {
                let fur = "poke_beasts:block/mob_lion_fur";
                let mane = "poke_beasts:block/mob_lion_mane";
                let face = "poke_beasts:block/mob_lion_face";
                draw_leg_2seg(draw, [-4.2, 10.5, -6.8], leg_swing, [-6.0, 0.0, -8.5], [-2.4, 10.8, -5.0], 2.0, fur, ivory, Some(ivory), tint);
                draw_leg_2seg(draw, [4.2, 10.5, -6.8], -leg_swing, [2.4, 0.0, -8.5], [6.0, 10.8, -5.0], 2.0, fur, ivory, Some(ivory), tint);
                draw_leg_2seg(draw, [-4.0, 10.2, 7.2], -leg_swing, [-5.8, 0.0, 5.4], [-2.2, 10.6, 9.0], 2.0, fur, ivory, Some(ivory), tint);
                draw_leg_2seg(draw, [4.0, 10.2, 7.2], leg_swing, [2.2, 0.0, 5.4], [5.8, 10.6, 9.0], 2.0, fur, ivory, Some(ivory), tint);

                // Athletic tapered big-cat ribcage + sleek waist + pale underbelly
                draw_box(draw, [-5.8, 9.6, -10.2], [5.8, 19.0 + breath, 1.5], fur, tint);
                draw_box(draw, [-5.0, 10.0, 1.0], [5.0, 18.2 + breath * 0.6, 10.2], fur, tint);
                draw_box(draw, [-4.3, 8.8, -8.0], [4.3, 10.6, 8.2], belly, tint);

                // Majestic 3-tier sculpted mane + fierce feline face + roaring jaw + inner ears
                draw.push();
                draw.rotate_about([0.0, 1.0, 0.0], head_yaw, [0.0, 15.5 / 16.0, -9.8 / 16.0]);
                draw.rotate_about([1.0, 0.0, 0.0], head_pitch * 0.5, [0.0, 15.5 / 16.0, -9.8 / 16.0]);
                // Back shaggy collar + wide royal sunburst ruff + upper crown tuft (zero torso/belly overlap)
                draw_box(draw, [-8.2, 9.2, -13.6], [8.2, 24.0, -10.3], mane, tint);
                draw_box(draw, [-6.8, 10.8, -15.6], [6.8, 22.8, -13.65], mane, tint);
                draw_box(draw, [-5.2, 22.8, -14.8], [5.2, 25.4, -9.6], mane, tint);
                draw_box(draw, [-4.8, 7.2, -13.4], [4.8, 9.15, -10.3], mane, tint);

                draw_head_box(draw, [-4.6, 12.4, -18.8], [4.6, 20.6, -12.4], fur, face, tint);
                draw_box(draw, [-2.8, 14.0, -22.2], [2.8, 16.8, -18.4], belly, tint);
                draw_box(draw, [-1.5, 15.8, -22.8], [1.5, 17.2, -21.4], hoof, tint);
                let jaw = ((age * 0.11).sin().max(0.0)) * 9.0;
                draw_box_rot(draw, [0.0, 14.0, -18.6], -jaw, [1.0, 0.0, 0.0], [-2.2, 12.2, -21.6], [2.2, 14.0, -18.2], belly, tint);
                draw_ear(draw, [-4.4, 20.6, -14.0], 14.0, [-5.8, 20.0, -15.0], [-3.0, 23.2, -12.8], fur, pink_ear, tint);
                draw_ear(draw, [4.4, 20.6, -14.0], -14.0, [3.0, 20.0, -15.0], [5.8, 23.2, -12.8], fur, pink_ear, tint);
                draw.pop();

                draw_tail_3seg(draw, [0.0, 15.2, 10.0], [0.0, 1.0, 0.0], age, 0.16, 14.0, 4.8, [0.95, 0.95], fur, mane, 2.2, tint);
            }

            // =========================================================================
            // 4. TIGER — Sleek crouched apex feline, white cheek ruffs, fierce jaw, long striped tail
            // =========================================================================
            CreatureShape::Tiger => {
                let fur = "poke_beasts:block/mob_tiger_fur";
                let face = "poke_beasts:block/mob_tiger_face";
                draw_leg_2seg(draw, [-4.1, 10.2, -7.2], leg_swing * 1.15, [-5.9, 0.0, -8.9], [-2.3, 10.6, -5.5], 2.0, fur, belly, Some(ivory), tint);
                draw_leg_2seg(draw, [4.1, 10.2, -7.2], -leg_swing * 1.15, [2.3, 0.0, -8.9], [5.9, 10.6, -5.5], 2.0, fur, belly, Some(ivory), tint);
                draw_leg_2seg(draw, [-4.0, 10.0, 7.6], -leg_swing * 1.15, [-5.8, 0.0, 5.8], [-2.2, 10.4, 9.4], 2.0, fur, belly, Some(ivory), tint);
                draw_leg_2seg(draw, [4.0, 10.0, 7.6], leg_swing * 1.15, [2.2, 0.0, 5.8], [5.8, 10.4, 9.4], 2.0, fur, belly, Some(ivory), tint);

                // Powerful striped chest + slender muscular waist + snowy underbelly
                draw_box(draw, [-5.6, 9.4, -10.8], [5.6, 18.4 + breath, 1.5], fur, tint);
                draw_box(draw, [-4.8, 9.6, 1.0], [4.8, 17.6 + breath * 0.6, 10.8], fur, tint);
                draw_box(draw, [-4.1, 8.6, -8.8], [4.1, 10.4, 8.8], belly, tint);
                draw_box(draw, [-4.4, 10.2, -11.4], [4.4, 16.5, -9.8], belly, tint);

                // Sculpted tiger head + flared white cheek ruffs + brow ridge + snapping jaw + pointed ears
                draw.push();
                draw.rotate_about([0.0, 1.0, 0.0], head_yaw, [0.0, 15.2 / 16.0, -10.6 / 16.0]);
                draw.rotate_about([1.0, 0.0, 0.0], head_pitch * 0.5, [0.0, 15.2 / 16.0, -10.6 / 16.0]);
                draw_head_box(draw, [-4.7, 11.8, -18.8], [4.7, 20.0, -10.2], fur, face, tint);
                draw_box_rot(draw, [-4.8, 13.5, -14.8], -16.0, [0.0, 1.0, 0.0], [-6.6, 12.0, -17.0], [-4.2, 15.6, -12.0], belly, tint);
                draw_box_rot(draw, [4.8, 13.5, -14.8], 16.0, [0.0, 1.0, 0.0], [4.2, 12.0, -17.0], [6.6, 15.6, -12.0], belly, tint);
                draw_box(draw, [-2.7, 13.6, -22.2], [2.7, 16.2, -18.4], belly, tint);
                draw_box(draw, [-1.4, 15.2, -22.8], [1.4, 16.6, -21.4], pink_ear, tint);
                let jaw = ((age * 0.13).sin().max(0.0)) * 8.0;
                draw_box_rot(draw, [0.0, 13.6, -18.4], -jaw, [1.0, 0.0, 0.0], [-2.1, 11.8, -21.6], [2.1, 13.6, -18.0], belly, tint);
                draw_ear(draw, [-4.2, 20.0, -12.5], 16.0, [-5.4, 19.6, -13.6], [-2.6, 22.8, -11.4], fur, pink_ear, tint);
                draw_ear(draw, [4.2, 20.0, -12.5], -16.0, [2.6, 19.6, -13.6], [5.4, 22.8, -11.4], fur, pink_ear, tint);
                draw.pop();

                draw_tail_3seg(draw, [0.0, 14.4, 10.6], [0.0, 1.0, 0.0], age, 0.18, 16.0, 5.6, [1.15, 1.15], fur, hoof, 1.0, tint);
            }

            // =========================================================================
            // 5. CROCODILE — Splayed reptilian legs, angled dorsal scutes, 6 3D teeth & snapping jaw!
            // =========================================================================
            CreatureShape::Crocodile => {
                let sc = "poke_beasts:block/mob_croc_scales";
                let face = "poke_beasts:block/mob_croc_face";
                draw_leg_2seg(draw, [-6.4, 4.8, -7.2], leg_swing, [-9.8, 0.0, -9.0], [-5.8, 5.4, -5.2], 1.5, sc, hoof, Some(ivory), tint);
                draw_leg_2seg(draw, [6.4, 4.8, -7.2], -leg_swing, [5.8, 0.0, -9.0], [9.8, 5.4, -5.2], 1.5, sc, hoof, Some(ivory), tint);
                draw_leg_2seg(draw, [-6.4, 4.8, 8.2], -leg_swing, [-9.8, 0.0, 6.2], [-5.8, 5.4, 10.0], 1.5, sc, hoof, Some(ivory), tint);
                draw_leg_2seg(draw, [6.4, 4.8, 8.2], leg_swing, [5.8, 0.0, 6.2], [9.8, 5.4, 10.0], 1.5, sc, hoof, Some(ivory), tint);

                // Armored scaly body + pale belly + twin rows of angled prehistoric osteoderm scutes
                draw_box(draw, [-6.8, 3.0, -12.2], [6.8, 10.6 + breath * 0.4, 12.2], sc, tint);
                draw_box(draw, [-5.4, 2.2, -10.5], [5.4, 4.0, 10.5], ivory, tint);
                for z in [-9.0_f32, -4.8, -0.6, 3.6, 7.8, 11.2] {
                    draw_box_rot(draw, [-2.4, 10.5, z], 18.0, [1.0, 0.0, 0.0], [-3.5, 10.2, z - 1.3], [-1.3, 12.9, z + 1.3], sc, tint);
                    draw_box_rot(draw, [2.4, 10.5, z], 18.0, [1.0, 0.0, 0.0], [1.3, 10.2, z - 1.3], [3.5, 12.9, z + 1.3], sc, tint);
                }

                // Fierce raised brow ridges + long sculpted snout + 6 interlocking ivory fangs + snapping jaw!
                draw.push();
                draw.rotate_about([0.0, 1.0, 0.0], head_yaw * 0.6, [0.0, 7.0 / 16.0, -12.0 / 16.0]);
                draw_head_box(draw, [-5.6, 3.8, -18.5], [5.6, 10.4, -11.6], sc, face, tint);
                // Raised eye brow sockets
                draw_box(draw, [-4.8, 10.0, -17.5], [-2.2, 11.8, -14.2], sc, tint);
                draw_box(draw, [2.2, 10.0, -17.5], [4.8, 11.8, -14.2], sc, tint);
                // Upper snout + raised nostril ridge
                draw_box(draw, [-4.2, 6.4, -29.8], [4.2, 9.4, -18.2], sc, tint);
                draw_box(draw, [-3.0, 9.0, -29.4], [3.0, 10.4, -26.5], sc, tint);
                // 6 distinct jagged ivory teeth along upper jaw!
                for tz in [-27.8_f32, -24.4, -21.0] {
                    draw_box(draw, [-4.0, 5.2, tz - 0.6], [-3.1, 6.5, tz + 0.6], ivory, tint);
                    draw_box(draw, [3.1, 5.2, tz - 0.6], [4.0, 6.5, tz + 0.6], ivory, tint);
                }
                let jaw = ((age * 0.12).sin().max(0.0)) * 15.0;
                draw.push();
                draw.rotate_about([1.0, 0.0, 0.0], -jaw, [0.0, 5.8 / 16.0, -18.2 / 16.0]);
                draw_box(draw, [-3.8, 3.4, -29.0], [3.8, 6.0, -18.0], sc, tint);
                draw_box(draw, [-3.0, 5.8, -28.0], [3.0, 6.4, -19.0], pink_ear, tint);
                draw.pop();
                draw.pop();

                draw_tail_3seg(draw, [0.0, 6.4, 12.0], [0.0, 1.0, 0.0], age, 0.16, 15.0, 8.0, [4.6, 2.8], sc, sc, 0.75, tint);
            }

            // =========================================================================
            // 6. SHARK — Tapered torpedo silhouette, swept fins, jagged teeth & crescent tail!
            // =========================================================================
            CreatureShape::Shark => {
                let skin = "poke_beasts:block/mob_shark_skin";
                let face = "poke_beasts:block/mob_shark_face";
                let swim = (age * 0.24).sin() * 14.0;
                // Sleek 2-stage tapered torpedo body + snowy white belly
                draw_box(draw, [-6.2, 4.6 + idle_bob, -12.5], [6.2, 14.6 + idle_bob, 6.5], skin, tint);
                draw_box(draw, [-5.0, 5.4 + idle_bob, 5.8], [5.0, 13.4 + idle_bob, 13.2], skin, tint);
                draw_box(draw, [-4.9, 3.8 + idle_bob, -11.5], [4.9, 6.4 + idle_bob, 10.5], belly, tint);

                // Pointed overhanging shark snout + dark mouth cavity + teeth + animated jaw
                draw_head_box(draw, [-5.2, 5.4 + idle_bob, -20.5], [5.2, 13.4 + idle_bob, -12.0], skin, face, tint);
                draw_box_rot(draw, [0.0, 10.0 + idle_bob, -20.2], -6.0, [1.0, 0.0, 0.0], [-3.8, 8.4 + idle_bob, -27.2], [3.8, 12.2 + idle_bob, -20.0], skin, tint);
                draw_box(draw, [-2.8, 7.6 + idle_bob, -24.4], [2.8, 8.6 + idle_bob, -20.0], ivory, tint);
                draw_box_rot(draw, [0.0, 6.8 + idle_bob, -19.5], -((age * 0.14).sin().max(0.0)) * 10.0, [1.0, 0.0, 0.0], [-3.2, 5.0 + idle_bob, -23.8], [3.2, 7.4 + idle_bob, -19.2], belly, tint);

                // Iconic swept 2-stage dorsal fin + secondary rear dorsal
                draw_box_rot(draw, [0.0, 14.4 + idle_bob, -3.5], 22.0, [1.0, 0.0, 0.0], [-1.1, 14.0 + idle_bob, -4.2], [1.1, 25.4 + idle_bob, 2.2], skin, tint);
                draw_box_rot(draw, [0.0, 13.4 + idle_bob, 9.0], 25.0, [1.0, 0.0, 0.0], [-0.7, 13.0 + idle_bob, 8.2], [0.7, 16.5 + idle_bob, 11.4], skin, tint);
                // Swept hydrodynamic pectoral & pelvic fins (angled downward & outward!)
                draw_box_rot(draw, [-6.0, 6.6 + idle_bob, -6.0], 16.0, [0.0, 0.0, 1.0], [-18.2, 5.6 + idle_bob, -7.2], [-5.8, 7.4 + idle_bob, 1.6], skin, tint);
                draw_box_rot(draw, [6.0, 6.6 + idle_bob, -6.0], -16.0, [0.0, 0.0, 1.0], [5.8, 5.6 + idle_bob, -7.2], [18.2, 7.4 + idle_bob, 1.6], skin, tint);
                draw_box_rot(draw, [-4.5, 5.2 + idle_bob, 6.5], 18.0, [0.0, 0.0, 1.0], [-10.0, 4.4 + idle_bob, 5.2], [-4.5, 5.8 + idle_bob, 9.6], skin, tint);
                draw_box_rot(draw, [4.5, 5.2 + idle_bob, 6.5], -18.0, [0.0, 0.0, 1.0], [4.5, 4.4 + idle_bob, 5.2], [10.0, 5.8 + idle_bob, 9.6], skin, tint);

                // 2-segment sweeping crescent tail fin!
                draw.push();
                draw.rotate_about([0.0, 1.0, 0.0], swim, [0.0, 9.0 / 16.0, 12.5 / 16.0]);
                draw_box(draw, [-3.4, 6.4 + idle_bob, 12.5], [3.4, 12.0 + idle_bob, 21.8], skin, tint);
                draw.rotate_about([0.0, 1.0, 0.0], swim * 0.9, [0.0, 9.0 / 16.0, 21.5 / 16.0]);
                draw_box_rot(draw, [0.0, 9.5 + idle_bob, 21.5], 30.0, [1.0, 0.0, 0.0], [-0.9, 9.0 + idle_bob, 20.5], [0.9, 21.5 + idle_bob, 26.2], skin, tint);
                draw_box_rot(draw, [0.0, 8.5 + idle_bob, 21.5], -28.0, [1.0, 0.0, 0.0], [-0.9, 1.5 + idle_bob, 20.5], [0.9, 9.2 + idle_bob, 25.0], skin, tint);
                draw.pop();
            }

            // =========================================================================
            // 7. EAGLE — Pure white head/neck/tail plumage, 3-tier feathered wings, hooked beak & 3-toed talons!
            // =========================================================================
            CreatureShape::Eagle => {
                let fea = "poke_beasts:block/mob_eagle_feathers";
                let face = "poke_beasts:block/mob_eagle_face";
                // Feathered thighs + sculpted 3-toed golden talons
                draw_leg_2seg(draw, [-2.6, 6.5 + idle_bob, 0.0], 0.0, [-3.8, 0.0, -1.6], [-1.4, 6.8 + idle_bob, 1.4], 1.5, fea, gold_flame, Some(hoof), tint);
                draw_leg_2seg(draw, [2.6, 6.5 + idle_bob, 0.0], 0.0, [1.4, 0.0, -1.6], [3.8, 6.8 + idle_bob, 1.4], 1.5, fea, gold_flame, Some(hoof), tint);

                // Streamlined tilted raptor torso + clean white feathered mantle (`white_fea`, zero stray eyes!)
                draw_box_rot(draw, [0.0, 11.0 + idle_bob, 0.0], 14.0, [1.0, 0.0, 0.0], [-5.2, 6.2 + idle_bob, -7.4], [5.2, 15.6 + idle_bob, 7.6], fea, tint);
                draw_box(draw, [-4.3, 12.6 + idle_bob, -8.8], [4.3, 17.2 + idle_bob, -2.8], white_fea, tint);

                // Proud white bald-eagle head + fierce brow crest + curved hooked 2-part golden beak!
                draw.push();
                draw.rotate_about([0.0, 1.0, 0.0], head_yaw, [0.0, (16.0 + idle_bob) / 16.0, -6.4 / 16.0]);
                draw.rotate_about([1.0, 0.0, 0.0], head_pitch * 0.5, [0.0, (16.0 + idle_bob) / 16.0, -6.4 / 16.0]);
                draw_head_box(draw, [-3.8, 14.4 + idle_bob, -13.2], [3.8, 21.8 + idle_bob, -5.2], white_fea, face, tint);
                draw_box(draw, [-3.6, 20.6 + idle_bob, -13.6], [3.6, 22.4 + idle_bob, -7.2], white_fea, tint);
                // Hooked raptor beak (upper + down-curved tip + lower mandible)
                draw_box(draw, [-1.5, 16.4 + idle_bob, -17.4], [1.5, 19.2 + idle_bob, -13.0], gold_flame, tint);
                draw_box_rot(draw, [0.0, 17.2 + idle_bob, -17.0], -30.0, [1.0, 0.0, 0.0], [-1.1, 14.2 + idle_bob, -18.2], [1.1, 17.6 + idle_bob, -16.0], gold_flame, tint);
                draw_box(draw, [-1.1, 15.4 + idle_bob, -16.4], [1.1, 16.6 + idle_bob, -13.0], gold_flame, tint);
                draw.pop();

                // Majestic 3-tier feathered wings with fanned wingtip primaries!
                draw_wing_3tier(draw, [-5.2, 14.2 + idle_bob, -1.0], -1.0, age, wing_speed + 0.08, 11.5, 11.5, 9.8, fea, fea, hoof, tint);
                draw_wing_3tier(draw, [5.2, 14.2 + idle_bob, -1.0], 1.0, age, wing_speed + 0.08, 11.5, 11.5, 9.8, fea, fea, hoof, tint);

                // Fanned 3-feather pure white tail (`white_fea`)!
                draw_box(draw, [-2.4, 8.6 + idle_bob, 7.4], [2.4, 10.6 + idle_bob, 18.2], white_fea, tint);
                draw_box_rot(draw, [-2.0, 9.5 + idle_bob, 7.6], -16.0, [0.0, 1.0, 0.0], [-5.2, 8.7 + idle_bob, 7.6], [-1.5, 10.4 + idle_bob, 16.8], white_fea, tint);
                draw_box_rot(draw, [2.0, 9.5 + idle_bob, 7.6], 16.0, [0.0, 1.0, 0.0], [1.5, 8.7 + idle_bob, 7.6], [5.2, 10.4 + idle_bob, 16.8], white_fea, tint);
            }

            // =========================================================================
            // 8. CAPYBARA — Cozy sculpted chill loaf, serene eyes, cute ears + iconic head yuzu!
            // =========================================================================
            CreatureShape::Capybara => {
                let fur = "poke_beasts:block/mob_capy_fur";
                let face = "poke_beasts:block/mob_capy_face";
                draw_leg_2seg(draw, [-4.2, 5.2, -5.6], leg_swing, [-5.7, 0.0, -7.1], [-2.7, 5.4, -4.1], 1.4, fur, hoof, None, tint);
                draw_leg_2seg(draw, [4.2, 5.2, -5.6], -leg_swing, [2.7, 0.0, -7.1], [5.7, 5.4, -4.1], 1.4, fur, hoof, None, tint);
                draw_leg_2seg(draw, [-4.2, 5.2, 5.6], -leg_swing, [-5.7, 0.0, 4.1], [-2.7, 5.4, 7.1], 1.4, fur, hoof, None, tint);
                draw_leg_2seg(draw, [4.2, 5.2, 5.6], leg_swing, [2.7, 0.0, 4.1], [5.7, 5.4, 7.1], 1.4, fur, hoof, None, tint);

                // Plump rounded multi-layer loaf torso
                draw_box(draw, [-6.5, 4.4, -9.0], [6.5, 14.4 + breath, 9.2], fur, tint);
                draw_box(draw, [-5.4, 13.8 + breath, -7.4], [5.4, 15.8 + breath, 7.6], fur, tint);
                draw_box(draw, [-5.6, 5.6, 8.4], [5.6, 13.2 + breath, 10.6], fur, tint);

                draw.push();
                draw.rotate_about([0.0, 1.0, 0.0], head_yaw, [0.0, 11.4 / 16.0, -8.5 / 16.0]);
                draw.rotate_about([1.0, 0.0, 0.0], head_pitch * 0.4, [0.0, 11.4 / 16.0, -8.5 / 16.0]);
                draw_head_box(draw, [-4.4, 8.8, -18.2], [4.4, 16.4, -8.2], fur, face, tint);
                // Broad cute boxy snout + dark nose + cute round inner-pink ears
                draw_box(draw, [-3.5, 9.2, -20.2], [3.5, 14.2, -17.8], fur, tint);
                draw_box(draw, [-1.9, 11.4, -20.8], [1.9, 13.4, -19.8], hoof, tint);
                draw_ear(draw, [-4.2, 16.0, -10.2], 16.0, [-5.2, 15.4, -11.2], [-2.8, 17.8, -9.0], fur, pink_ear, tint);
                draw_ear(draw, [4.2, 16.0, -10.2], -16.0, [2.8, 15.4, -11.2], [5.2, 17.8, -9.0], fur, pink_ear, tint);
                // Iconic cozy orange yuzu fruit perched on its calm head!
                draw_box(draw, [-1.6, 16.4, -13.6], [1.6, 19.2, -10.4], yuzu, tint);
                draw_box(draw, [-0.5, 19.2, -12.5], [0.5, 20.1, -11.5], "poke_beasts:block/mob_croc_scales", tint);
                draw.pop();
            }

            // =========================================================================
            // 9. ELEPHANT — Sculpted domed skull, inner-pink flapping ears, 3-seg curling trunk, 3-seg curved tusks!
            // =========================================================================
            CreatureShape::Elephant => {
                let skin = "poke_beasts:block/mob_elephant_skin";
                let face = "poke_beasts:block/mob_elephant_face";
                draw_leg_2seg(draw, [-8.2, 14.5, -10.2], leg_swing * 0.65, [-11.8, 0.0, -13.8], [-4.6, 14.8, -6.6], 2.4, skin, skin, Some(ivory), tint);
                draw_leg_2seg(draw, [8.2, 14.5, -10.2], -leg_swing * 0.65, [4.6, 0.0, -13.8], [11.8, 14.8, -6.6], 2.4, skin, skin, Some(ivory), tint);
                draw_leg_2seg(draw, [-8.2, 14.5, 10.2], -leg_swing * 0.65, [-11.8, 0.0, 6.6], [-4.6, 14.8, 13.8], 2.4, skin, skin, Some(ivory), tint);
                draw_leg_2seg(draw, [8.2, 14.5, 10.2], leg_swing * 0.65, [4.6, 0.0, 6.6], [11.8, 14.8, 13.8], 2.4, skin, skin, Some(ivory), tint);

                // Monumental rounded torso + arched back + swishing tufted tail
                draw_box(draw, [-12.4, 13.2, -15.2], [12.4, 32.4 + breath, 15.2], skin, tint);
                draw_box(draw, [-10.0, 31.6 + breath, -12.5], [10.0, 35.0 + breath, 11.5], skin, tint);
                draw_box(draw, [-10.5, 15.0, 14.4], [10.5, 29.5 + breath, 17.0], skin, tint);
                draw.push();
                draw.rotate_about([1.0, 0.0, 0.0], 64.0, [0.0, 25.0 / 16.0, 16.8 / 16.0]);
                draw_tail_3seg(draw, [0.0, 25.0, 16.8], [0.0, 1.0, 0.0], age, 0.14, 10.0, 4.4, [1.0, 1.0], skin, hoof, 1.9, tint);
                draw.pop();

                // Domed skull + huge flapping inner-pink ears + 3-segment curling trunk + curved ivory tusks!
                draw.push();
                draw.rotate_about([0.0, 1.0, 0.0], head_yaw * 0.5, [0.0, 24.5 / 16.0, -15.2 / 16.0]);
                draw_head_box(draw, [-8.8, 17.0, -26.5], [8.8, 34.0, -14.2], skin, face, tint);
                draw_box(draw, [-7.2, 33.4, -24.5], [7.2, 36.8, -16.0], skin, tint);

                let ear_flap = (age * 0.12).sin() * 18.0 + 10.0;
                draw.push();
                draw.rotate_about([0.0, 1.0, 0.0], ear_flap, [-8.8 / 16.0, 25.5 / 16.0, -17.5 / 16.0]);
                draw_box(draw, [-22.4, 16.0, -19.2], [-8.6, 33.8, -16.6], skin, tint);
                draw_box(draw, [-20.4, 18.2, -19.6], [-10.0, 31.4, -18.8], pink_ear, tint);
                draw.pop();
                draw.push();
                draw.rotate_about([0.0, 1.0, 0.0], -ear_flap, [8.8 / 16.0, 25.5 / 16.0, -17.5 / 16.0]);
                draw_box(draw, [8.6, 16.0, -19.2], [22.4, 33.8, -16.6], skin, tint);
                draw_box(draw, [10.0, 18.2, -19.6], [20.4, 31.4, -18.8], pink_ear, tint);
                draw.pop();

                // 3-segment gracefully swaying & curling trunk!
                let tr1 = (age * 0.10).sin() * 14.0;
                draw.push();
                draw.rotate_about([1.0, 0.0, 0.0], tr1, [0.0, 23.0 / 16.0, -26.2 / 16.0]);
                draw_box(draw, [-3.0, 14.8, -31.2], [3.0, 23.5, -25.8], skin, tint);
                draw.rotate_about([1.0, 0.0, 0.0], tr1 * 0.7 + 14.0, [0.0, 14.8 / 16.0, -28.5 / 16.0]);
                draw_box(draw, [-2.4, 7.6, -30.6], [2.4, 15.2, -26.2], skin, tint);
                draw.rotate_about([1.0, 0.0, 0.0], tr1 * 0.8 + 18.0, [0.0, 7.6 / 16.0, -28.4 / 16.0]);
                draw_box(draw, [-1.9, 2.6, -30.2], [1.9, 8.0, -26.6], skin, tint);
                draw.pop();

                // Curved upward-sweeping 2-part ivory tusks!
                for sx in [-1.0_f32, 1.0_f32] {
                    let x0 = sx * 5.6;
                    draw.push();
                    draw.rotate_about([1.0, 0.0, 0.0], 10.0, [x0 / 16.0, 18.0 / 16.0, -25.5 / 16.0]);
                    draw_box(draw, [x0 - 1.3, 16.6, -33.0], [x0 + 1.3, 19.2, -24.8], ivory, tint);
                    draw.rotate_about([1.0, 0.0, 0.0], 24.0, [x0 / 16.0, 18.0 / 16.0, -32.8 / 16.0]);
                    draw_box(draw, [x0 - 1.0, 17.0, -38.8], [x0 + 1.0, 19.2, -32.2], ivory, tint);
                    draw.pop();
                }
                draw.pop();
            }

            // =========================================================================
            // 10. PENGUIN — Sleek Emperor Penguin silhouette, golden neck collar, cute flapping wings & webbed feet
            // =========================================================================
            CreatureShape::Penguin => {
                let body = "poke_beasts:block/mob_penguin_body";
                let face = "poke_beasts:block/mob_penguin_face";
                let waddle = (liv.walk_animation_pos * 0.8).cos() * 13.0 * liv.walk_animation_speed;
                draw.rotate_about([0.0, 0.0, 1.0], waddle, [0.0; 3]);
                // Webbed orange feet + stubby tail
                draw_box(draw, [-4.4, 0.0, -5.2], [-1.0, 2.0, 1.6], gold_flame, tint);
                draw_box(draw, [1.0, 0.0, -5.2], [4.4, 2.0, 1.6], gold_flame, tint);
                draw_box_rot(draw, [0.0, 3.0, 4.5], -22.0, [1.0, 0.0, 0.0], [-2.2, 2.0, 4.0], [2.2, 4.2, 7.6], body, tint);

                // Tapered tuxedo torso + crisp snowy belly + warm golden Emperor chest fade
                draw_box(draw, [-5.4, 2.0, -4.8], [5.4, 14.8 + breath * 0.5, 4.8], body, tint);
                draw_box(draw, [-4.6, 13.8 + breath * 0.5, -4.2], [4.6, 16.2 + breath * 0.5, 4.2], body, tint);
                draw_box(draw, [-3.9, 2.8, -5.3], [3.9, 13.15, -4.2], belly, tint);
                draw_box(draw, [-3.4, 13.2, -5.2], [3.4, 15.2, -4.2], gold_flame, tint);

                // Articulated flippers flared outward!
                let fl = 16.0 + (age * 0.16).sin() * 11.0;
                draw_box_rot(draw, [-5.4, 13.6, 0.0], -fl, [0.0, 0.0, 1.0], [-7.2, 4.2, -2.6], [-5.2, 14.2, 2.6], body, tint);
                draw_box_rot(draw, [5.4, 13.6, 0.0], fl, [0.0, 0.0, 1.0], [5.2, 4.2, -2.6], [7.2, 14.2, 2.6], body, tint);

                draw.push();
                draw.rotate_about([0.0, 1.0, 0.0], head_yaw, [0.0, 16.0 / 16.0, 0.0]);
                draw_head_box(draw, [-4.2, 15.8, -4.4], [4.2, 23.0, 4.2], body, face, tint);
                draw_box(draw, [-3.6, 22.6, -3.6], [3.6, 23.8, 3.6], body, tint);
                // Sculpted 2-part orange beak
                draw_box(draw, [-1.5, 17.6, -8.2], [1.5, 19.2, -4.2], gold_flame, tint);
                draw_box(draw, [-1.1, 16.8, -7.2], [1.1, 17.8, -4.2], gold_flame, tint);
                draw.pop();
            }

            // =========================================================================
            // 11. GORILLA — Iconic angled hunched Silverback, sculpted pectorals, knuckle arms & sagittal crest!
            // =========================================================================
            CreatureShape::Gorilla => {
                let fur = "poke_beasts:block/mob_gorilla_fur";
                let back = "poke_beasts:block/mob_gorilla_silver";
                let face = "poke_beasts:block/mob_gorilla_face";
                // Powerful crouched hind legs
                draw_leg_2seg(draw, [-5.4, 9.5, 5.5], leg_swing, [-8.2, 0.0, 2.6], [-2.6, 9.8, 8.2], 2.2, fur, hoof, None, tint);
                draw_leg_2seg(draw, [5.4, 9.5, 5.5], -leg_swing, [2.6, 0.0, 2.6], [8.2, 9.8, 8.2], 2.2, fur, hoof, None, tint);

                // Angled 15° forward-hunched muscular silverback torso + sculpted dual pectorals + silverback saddle!
                draw.push();
                draw.rotate_about([1.0, 0.0, 0.0], -15.0, [0.0, 10.0 / 16.0, 4.0 / 16.0]);
                draw_box(draw, [-9.2, 8.0, -5.8], [9.2, 24.0 + breath, 8.4], fur, tint);
                draw_box(draw, [-7.8, 12.8, 1.4], [7.8, 25.0 + breath, 9.4], back, tint);
                // Sculpted left/right muscular pectorals + massive shoulder trapezius
                draw_box(draw, [-8.0, 15.5, -7.2], [-0.8, 22.0, -5.2], fur, tint);
                draw_box(draw, [0.8, 15.5, -7.2], [8.0, 22.0, -5.2], fur, tint);
                draw_box(draw, [-6.8, 23.0 + breath, -5.5], [6.8, 26.2 + breath, 4.5], back, tint);
                draw.pop();

                // Huge 2-joint knuckle-walking arms (with animated chest-beating when idle!)
                let arm_beat = if liv.walk_animation_speed < 0.05 { (age * 0.24).sin().abs() * 20.0 } else { 0.0 };
                draw_leg_2seg(draw, [-10.5, 21.5, -3.2], -leg_swing * 0.9 + arm_beat, [-14.8, 0.0, -7.2], [-8.0, 22.8, -0.6], 3.4, fur, hoof, None, tint);
                draw_leg_2seg(draw, [10.5, 21.5, -3.2], leg_swing * 0.9 + arm_beat, [8.0, 0.0, -7.2], [14.8, 22.8, -0.6], 3.4, fur, hoof, None, tint);

                // Iconic silverback head: prominent sagittal crest + heavy overhanging brow + sculpted snout/jaw!
                draw.push();
                draw.rotate_about([0.0, 1.0, 0.0], head_yaw, [0.0, 23.5 / 16.0, -4.5 / 16.0]);
                draw.rotate_about([1.0, 0.0, 0.0], head_pitch * 0.45, [0.0, 23.5 / 16.0, -4.5 / 16.0]);
                draw_head_box(draw, [-5.4, 21.8, -11.4], [5.4, 30.8, -1.8], fur, face, tint);
                // Heavy brow ridge + domed sagittal crest
                draw_box(draw, [-5.6, 28.0, -12.4], [5.6, 30.2, -9.8], fur, tint);
                draw_box(draw, [-3.6, 30.4, -9.2], [3.6, 34.0, -2.6], fur, tint);
                // Sculpted muzzle + wide nostrils + animated jaw
                draw_box(draw, [-3.6, 22.0, -13.4], [3.6, 26.2, -10.8], hoof, tint);
                draw_ear(draw, [-5.4, 26.2, -5.8], 8.0, [-6.8, 24.8, -6.8], [-5.2, 27.6, -4.8], fur, hoof, tint);
                draw_ear(draw, [5.4, 26.2, -5.8], -8.0, [5.2, 24.8, -6.8], [6.8, 27.6, -4.8], fur, hoof, tint);
                draw.pop();
            }

            // =========================================================================
            // 12. RHINO — Prehistoric armored tank plates, sweeping curved 3-part horn, heavy snout!
            // =========================================================================
            CreatureShape::Rhino => {
                let hide = "poke_beasts:block/mob_rhino_hide";
                let face = "poke_beasts:block/mob_rhino_face";
                draw_leg_2seg(draw, [-6.2, 10.5, -8.2], leg_swing * 0.85, [-9.2, 0.0, -11.0], [-3.2, 10.8, -5.4], 2.2, hide, hoof, Some(ivory), tint);
                draw_leg_2seg(draw, [6.2, 10.5, -8.2], -leg_swing * 0.85, [3.2, 0.0, -11.0], [9.2, 10.8, -5.4], 2.2, hide, hoof, Some(ivory), tint);
                draw_leg_2seg(draw, [-6.2, 10.5, 8.6], -leg_swing * 0.85, [-9.2, 0.0, 5.8], [-3.2, 10.8, 11.4], 2.2, hide, hoof, Some(ivory), tint);
                draw_leg_2seg(draw, [6.2, 10.5, 8.6], leg_swing * 0.85, [3.2, 0.0, 5.8], [9.2, 10.8, 11.4], 2.2, hide, hoof, Some(ivory), tint);

                // 3-plate armored body + tall shoulder crest + swishing tail
                draw_box(draw, [-9.2, 9.2, -12.6], [9.2, 24.8 + breath, 12.8], hide, tint);
                draw_box(draw, [-10.2, 11.8, -10.8], [10.2, 26.8 + breath, -2.5], hide, tint);
                draw_box(draw, [-9.8, 11.8, 2.2], [9.8, 25.4 + breath, 10.4], hide, tint);
                draw_box(draw, [-7.6, 24.2 + breath, -12.0], [7.6, 28.0 + breath, -4.2], hide, tint);
                draw.push();
                draw.rotate_about([1.0, 0.0, 0.0], 62.0, [0.0, 19.5 / 16.0, 12.6 / 16.0]);
                draw_tail_3seg(draw, [0.0, 19.5, 12.6], [0.0, 1.0, 0.0], age, 0.16, 10.0, 3.6, [0.9, 0.9], hide, hoof, 1.6, tint);
                draw.pop();

                // Heavy armored head + sweeping curved 2-stage front horn + rear horn + cupped ears
                draw.push();
                draw.rotate_about([0.0, 1.0, 0.0], head_yaw * 0.55, [0.0, 18.0 / 16.0, -12.5 / 16.0]);
                draw_head_box(draw, [-6.4, 12.0, -23.6], [6.4, 23.6, -11.8], hide, face, tint);
                draw_box(draw, [-4.8, 12.2, -29.2], [4.8, 19.0, -22.6], hide, tint);
                draw_box(draw, [-3.8, 11.4, -28.0], [3.8, 13.0, -22.0], hoof, tint);
                // Curved back-swept ivory horns!
                draw_box_rot(draw, [0.0, 18.8, -27.2], 10.0, [1.0, 0.0, 0.0], [-2.1, 18.4, -29.2], [2.1, 25.6, -25.0], ivory, tint);
                draw_box_rot(draw, [0.0, 25.0, -26.2], 24.0, [1.0, 0.0, 0.0], [-1.3, 24.2, -27.8], [1.3, 31.0, -24.6], ivory, tint);
                draw_box_rot(draw, [0.0, 19.4, -23.0], 10.0, [1.0, 0.0, 0.0], [-1.5, 19.0, -24.5], [1.5, 25.2, -21.5], ivory, tint);
                draw_ear(draw, [-5.6, 23.4, -14.0], 18.0, [-7.0, 22.8, -15.2], [-4.2, 27.6, -12.6], hide, pink_ear, tint);
                draw_ear(draw, [5.6, 23.4, -14.0], -18.0, [4.2, 22.8, -15.2], [7.0, 27.6, -12.6], hide, pink_ear, tint);
                draw.pop();
            }

            // =========================================================================
            // 13. ORCA — Glossy tapered whale body, white flank swoops, eye patches, towering dorsal & flukes!
            // =========================================================================
            CreatureShape::Orca => {
                let skin = "poke_beasts:block/mob_orca_skin";
                let face = "poke_beasts:block/mob_orca_face";
                let saddle = "poke_beasts:block/mob_gorilla_silver";
                let swim = (age * 0.22).sin() * 14.0;

                draw_box(draw, [-7.8, 4.6 + idle_bob, -15.2], [7.8, 17.2 + idle_bob, 9.5], skin, tint);
                draw_box(draw, [-6.0, 5.6 + idle_bob, 8.8], [6.0, 15.2 + idle_bob, 16.5], skin, tint);
                // Iconic snowy white belly + side flank swoops + grey dorsal saddle patch!
                draw_box(draw, [-6.2, 3.6 + idle_bob, -14.0], [6.2, 6.8 + idle_bob, 10.0], belly, tint);
                draw_box_rot(draw, [-7.6, 8.5 + idle_bob, 3.0], 18.0, [1.0, 0.0, 0.0], [-8.1, 6.2 + idle_bob, -1.5], [-7.2, 10.6 + idle_bob, 7.8], belly, tint);
                draw_box_rot(draw, [7.6, 8.5 + idle_bob, 3.0], 18.0, [1.0, 0.0, 0.0], [7.2, 6.2 + idle_bob, -1.5], [8.1, 10.6 + idle_bob, 7.8], belly, tint);
                draw_box(draw, [-5.6, 16.4 + idle_bob, 1.5], [5.6, 17.6 + idle_bob, 7.5], saddle, tint);

                // Rounded glossy head + white chin + iconic crisp white eye patches
                draw_head_box(draw, [-6.6, 5.4 + idle_bob, -26.2], [6.6, 15.6 + idle_bob, -14.6], skin, face, tint);
                draw_box(draw, [-5.2, 4.4 + idle_bob, -25.4], [5.2, 7.0 + idle_bob, -14.8], belly, tint);
                draw_box(draw, [-7.0, 10.6 + idle_bob, -22.0], [-6.2, 13.2 + idle_bob, -16.2], belly, tint);
                draw_box(draw, [6.2, 10.6 + idle_bob, -22.0], [7.0, 13.2 + idle_bob, -16.2], belly, tint);

                // Towering back-swept dorsal fin + wide downward-angled paddle flippers
                draw_box_rot(draw, [0.0, 17.0 + idle_bob, -3.5], 18.0, [1.0, 0.0, 0.0], [-1.3, 16.4 + idle_bob, -4.5], [1.3, 33.0 + idle_bob, 2.5], skin, tint);
                draw_box_rot(draw, [-7.6, 6.6 + idle_bob, -5.0], 14.0, [0.0, 0.0, 1.0], [-20.0, 5.2 + idle_bob, -8.5], [-7.4, 7.8 + idle_bob, 2.8], skin, tint);
                draw_box_rot(draw, [7.6, 6.6 + idle_bob, -5.0], -14.0, [0.0, 0.0, 1.0], [7.4, 5.2 + idle_bob, -8.5], [20.0, 7.8 + idle_bob, 2.8], skin, tint);

                // Powerful up-and-down swimming 2-segment tail + wide horizontal crescent flukes!
                draw.push();
                draw.rotate_about([1.0, 0.0, 0.0], swim, [0.0, (10.0 + idle_bob) / 16.0, 15.5 / 16.0]);
                draw_box(draw, [-4.2, 7.0 + idle_bob, 15.5], [4.2, 13.0 + idle_bob, 26.5], skin, tint);
                draw.rotate_about([1.0, 0.0, 0.0], swim * 0.9, [0.0, (10.0 + idle_bob) / 16.0, 26.0 / 16.0]);
                draw_box_rot(draw, [-2.0, 10.0 + idle_bob, 26.0], -18.0, [0.0, 1.0, 0.0], [-16.0, 8.8 + idle_bob, 25.0], [0.5, 11.2 + idle_bob, 32.2], skin, tint);
                draw_box_rot(draw, [2.0, 10.0 + idle_bob, 26.0], 18.0, [0.0, 1.0, 0.0], [-0.5, 8.8 + idle_bob, 25.0], [16.0, 11.2 + idle_bob, 32.2], skin, tint);
                draw.pop();
            }

            // =========================================================================
            // 14. ARCTIC FOX — Fluffy snow ruff, dainty 2-joint legs, pointed pink ears, huge lush 3-seg tail!
            // =========================================================================
            CreatureShape::ArcticFox => {
                let fur = "poke_beasts:block/mob_arctic_fox_fur";
                let face = "poke_beasts:block/mob_arctic_fox_face";
                draw_leg_2seg(draw, [-3.1, 7.2, -5.6], leg_swing * 1.2, [-4.3, 0.0, -6.8], [-1.9, 7.4, -4.4], 1.6, fur, hoof, None, tint);
                draw_leg_2seg(draw, [3.1, 7.2, -5.6], -leg_swing * 1.2, [1.9, 0.0, -6.8], [4.3, 7.4, -4.4], 1.6, fur, hoof, None, tint);
                draw_leg_2seg(draw, [-3.1, 7.2, 5.6], -leg_swing * 1.2, [-4.3, 0.0, 4.4], [-1.9, 7.4, 6.8], 1.6, fur, hoof, None, tint);
                draw_leg_2seg(draw, [3.1, 7.2, 5.6], leg_swing * 1.2, [1.9, 0.0, 4.4], [4.3, 7.4, 6.8], 1.6, fur, hoof, None, tint);

                // Plush winter torso + puffy snow chest ruff
                draw_box(draw, [-4.5, 6.6, -7.8], [4.5, 13.6 + breath, 7.8], fur, tint);
                draw_box(draw, [-5.2, 7.4, -8.8], [5.2, 13.0 + breath, -3.8], belly, tint);

                draw.push();
                draw.rotate_about([0.0, 1.0, 0.0], head_yaw, [0.0, 11.4 / 16.0, -7.8 / 16.0]);
                draw.rotate_about([1.0, 0.0, 0.0], head_pitch * 0.5, [0.0, 11.4 / 16.0, -7.8 / 16.0]);
                draw_head_box(draw, [-4.2, 8.8, -15.2], [4.2, 15.2, -7.2], fur, face, tint);
                // Fluffy white cheeks + delicate pointed snout + dark button nose + large inner-pink ears
                draw_box(draw, [-5.0, 9.2, -13.8], [5.0, 12.2, -9.2], belly, tint);
                draw_box(draw, [-2.0, 9.0, -19.4], [2.0, 11.8, -15.0], fur, tint);
                draw_box(draw, [-1.0, 10.8, -20.0], [1.0, 12.0, -19.0], hoof, tint);
                draw_ear(draw, [-3.4, 15.2, -9.5], 14.0, [-4.8, 14.8, -10.5], [-1.8, 19.2, -8.2], fur, pink_ear, tint);
                draw_ear(draw, [3.4, 15.2, -9.5], -14.0, [1.8, 14.8, -10.5], [4.8, 19.2, -8.2], fur, pink_ear, tint);
                draw.pop();

                // Huge lush fluffy 3-segment sweeping snow tail!
                draw_tail_3seg(draw, [0.0, 10.6, 7.6], [0.0, 1.0, 0.0], age, 0.20, 16.0, 5.2, [3.0, 2.8], fur, belly, 1.25, tint);
            }

            // =========================================================================
            // 15. PHOENIX — Luminous 5-plume flame crown, 3-tier blazing wings, 3 flowing tail ribbons & embers!
            // =========================================================================
            CreatureShape::Phoenix => {
                let fea = "poke_beasts:block/mob_phoenix_feathers";
                let face = "poke_beasts:block/mob_phoenix_face";
                draw.set_light(0x00F0_00F0);
                draw_leg_2seg(draw, [-2.6, 6.5 + idle_bob, 0.0], 0.0, [-3.6, 0.0, -1.5], [-1.6, 6.8 + idle_bob, 1.5], 1.5, fea, gold_flame, Some(lava_core), tint);
                draw_leg_2seg(draw, [2.6, 6.5 + idle_bob, 0.0], 0.0, [1.6, 0.0, -1.5], [3.6, 6.8 + idle_bob, 1.5], 1.5, fea, gold_flame, Some(lava_core), tint);

                // Proud tilted phoenix torso + golden breastplate plumage
                draw_box_rot(draw, [0.0, 11.8 + idle_bob, 0.0], 14.0, [1.0, 0.0, 0.0], [-5.4, 7.0 + idle_bob, -8.2], [5.4, 16.8 + idle_bob, 8.2], fea, tint);
                draw_box(draw, [-4.0, 8.6 + idle_bob, -9.2], [4.0, 15.8 + idle_bob, -6.5], gold_flame, tint);

                // Regal head + curved golden beak + swept 5-plume royal flame crest!
                draw.push();
                draw.rotate_about([0.0, 1.0, 0.0], head_yaw, [0.0, (17.5 + idle_bob) / 16.0, -7.2 / 16.0]);
                draw_head_box(draw, [-3.9, 15.2 + idle_bob, -14.6], [3.9, 22.6 + idle_bob, -6.6], fea, face, tint);
                draw_box(draw, [-1.5, 16.8 + idle_bob, -18.8], [1.5, 19.6 + idle_bob, -14.4], gold_flame, tint);
                draw_box_rot(draw, [0.0, 17.5 + idle_bob, -18.4], -30.0, [1.0, 0.0, 0.0], [-1.0, 15.0 + idle_bob, -19.4], [1.0, 17.8 + idle_bob, -17.4], gold_flame, tint);
                // Swept multi-plume flame crown (angled backward!)
                draw_box_rot(draw, [0.0, 22.4 + idle_bob, -10.5], 22.0, [1.0, 0.0, 0.0], [-1.3, 22.0 + idle_bob, -12.0], [1.3, 30.2 + idle_bob, -8.2], gold_flame, tint);
                draw_box_rot(draw, [-2.4, 21.8 + idle_bob, -9.0], 28.0, [1.0, 0.0, 0.0], [-3.6, 21.2 + idle_bob, -10.2], [-1.4, 27.6 + idle_bob, -7.4], lava_core, tint);
                draw_box_rot(draw, [2.4, 21.8 + idle_bob, -9.0], 28.0, [1.0, 0.0, 0.0], [1.4, 21.2 + idle_bob, -10.2], [3.6, 27.6 + idle_bob, -7.4], lava_core, tint);
                draw.pop();

                // Massive 3-tier blazing crimson-gold feathered wings!
                draw_wing_3tier(draw, [-5.4, 15.2 + idle_bob, -1.0], -1.0, age, wing_speed + 0.06, 14.0, 13.5, 11.8, lava_core, fea, gold_flame, tint);
                draw_wing_3tier(draw, [5.4, 15.2 + idle_bob, -1.0], 1.0, age, wing_speed + 0.06, 14.0, 13.5, 11.8, lava_core, fea, gold_flame, tint);

                // 3 flowing animated flame ribbon tail plumes + 3 orbiting golden embers!
                draw_tail_3seg(draw, [0.0, 11.4 + idle_bob, 8.2], [1.0, 0.0, 0.0], age, 0.22, 12.0, 8.2, [2.2, 1.0], gold_flame, lava_core, 1.4, tint);
                draw_tail_3seg(draw, [-4.0, 11.2 + idle_bob, 8.0], [1.0, 0.0, 0.0], age + 1.2, 0.22, 11.0, 6.8, [1.5, 0.85], fea, gold_flame, 1.3, tint);
                draw_tail_3seg(draw, [4.0, 11.2 + idle_bob, 8.0], [1.0, 0.0, 0.0], age + 2.4, 0.22, 11.0, 6.8, [1.5, 0.85], fea, gold_flame, 1.3, tint);
                for k in 0..3 {
                    let ang = age * 0.14 + (k as f32) * 2.094;
                    draw_orbit_shard(draw, [0.0, 16.5 + idle_bob, 0.0], 14.5, ang, (age * 0.22 + k as f32).sin() * 2.4, 1.3, gold_flame, tint);
                }
            }

            // =========================================================================
            // 16. SHADOW STALKER — Clean void crystal accents (ZERO eyes on limbs!), scythe claws & tattered cloak!
            // =========================================================================
            CreatureShape::ShadowStalker => {
                let body = "poke_beasts:block/mob_shadow_body";
                let face = "poke_beasts:block/mob_shadow_face";
                draw_leg_2seg(draw, [-3.6, 16.0, 0.0], leg_swing, [-5.6, 0.0, -2.0], [-1.6, 16.2, 2.0], 2.2, body, hoof, Some(void_glow), tint);
                draw_leg_2seg(draw, [3.6, 16.0, 0.0], -leg_swing, [1.6, 0.0, -2.0], [5.6, 16.2, 2.0], 2.2, body, hoof, Some(void_glow), tint);

                // Tall hooded wraith torso + glowing void core + 3 swaying tattered cloak ribbons!
                draw_box(draw, [-5.4, 15.0, -3.8], [5.4, 31.8 + breath, 3.8], body, tint);
                draw.push();
                draw.set_light(0x00F0_00F0);
                draw_box(draw, [-2.2, 21.0, -4.4], [2.2, 27.6, -3.2], void_glow, tint);
                let float_y = (age * 0.18).sin() * 1.8;
                // Floating angled void shoulder pauldrons (`void_glow`, NO eyes!)
                draw_box_rot(draw, [-9.0, 31.0 + float_y, 0.0], 18.0, [0.0, 0.0, 1.0], [-11.8, 27.5 + float_y, -3.0], [-6.8, 35.6 + float_y, 3.0], void_glow, tint);
                draw_box_rot(draw, [9.0, 31.0 - float_y, 0.0], -18.0, [0.0, 0.0, 1.0], [6.8, 27.5 - float_y, -3.0], [11.8, 35.6 - float_y, 3.0], void_glow, tint);
                for k in 0..3 {
                    let ang = age * 0.13 + (k as f32) * 2.094;
                    draw_orbit_shard(draw, [0.0, 24.0, 0.0], 12.5, ang, (age * 0.19 + k as f32).sin() * 2.2, 1.45, void_glow, tint);
                }
                draw.pop();

                // Swaying tattered cape panels billowing BEHIND the wraith
                let cloak_sway = 10.0 + (age * 0.16).sin() * 8.0;
                draw_box_rot(draw, [0.0, 29.0, 3.9], -cloak_sway, [1.0, 0.0, 0.0], [-2.2, 8.0, 3.9], [2.2, 29.5, 5.1], body, tint);
                draw_box_rot(draw, [-4.0, 29.0, 3.9], -(cloak_sway + 4.0), [1.0, 0.0, 0.0], [-6.2, 11.0, 3.9], [-2.5, 29.5, 5.0], body, tint);
                draw_box_rot(draw, [4.0, 29.0, 3.9], -(cloak_sway + 4.0), [1.0, 0.0, 0.0], [2.5, 11.0, 3.9], [6.2, 29.5, 5.0], body, tint);

                // Long 2-joint slashing arms reaching FORWARD with glowing void scythe claws (clear of torso)!
                draw_leg_2seg(draw, [-7.2, 29.5, 0.0], -leg_swing * 0.9 + 26.0, [-9.0, 8.5, -2.0], [-5.6, 29.8, 2.0], 2.8, body, void_glow, Some(void_glow), tint);
                draw_leg_2seg(draw, [7.2, 29.5, 0.0], leg_swing * 0.9 + 26.0, [5.6, 8.5, -2.0], [9.0, 29.8, 2.0], 2.8, body, void_glow, Some(void_glow), tint);

                // Hooded wraith mask + swept jagged void crown horns (`void_glow`)
                draw.push();
                draw.set_light(0x00F0_00F0);
                draw.rotate_about([0.0, 1.0, 0.0], head_yaw, [0.0, 32.0 / 16.0, 0.0]);
                draw_head_box(draw, [-4.6, 31.6, -4.8], [4.6, 40.8, 4.6], body, face, tint);
                draw_box_rot(draw, [-4.2, 40.5, 0.0], 18.0, [0.0, 0.0, 1.0], [-5.2, 40.2, -1.8], [-3.0, 47.2, 1.2], void_glow, tint);
                draw_box_rot(draw, [4.2, 40.5, 0.0], -18.0, [0.0, 0.0, 1.0], [3.0, 40.2, -1.8], [5.2, 47.2, 1.2], void_glow, tint);
                draw.pop();
            }

            // =========================================================================
            // 17. MAGMA DRAKE — Armored basalt dragon, angled molten spines, fanged jaw & 3-tier fire wings!
            // =========================================================================
            CreatureShape::MagmaDrake => {
                let sc = "poke_beasts:block/mob_magma_scales";
                let face = "poke_beasts:block/mob_magma_face";
                draw.set_light(0x00F0_00F0);
                draw_leg_2seg(draw, [-5.2, 9.5, -5.2], leg_swing, [-7.4, 0.0, -7.4], [-3.0, 9.8, -3.0], 2.2, sc, lava_core, Some(gold_flame), tint);
                draw_leg_2seg(draw, [5.2, 9.5, -5.2], -leg_swing, [3.0, 0.0, -7.4], [7.4, 9.8, -3.0], 2.2, sc, lava_core, Some(gold_flame), tint);
                draw_leg_2seg(draw, [-5.2, 9.5, 7.2], -leg_swing, [-7.4, 0.0, 5.0], [-3.0, 9.8, 9.4], 2.2, sc, lava_core, Some(gold_flame), tint);
                draw_leg_2seg(draw, [5.2, 9.5, 7.2], leg_swing, [3.0, 0.0, 5.0], [7.4, 9.8, 9.4], 2.2, sc, lava_core, Some(gold_flame), tint);

                // Armored volcanic torso + glowing molten chest + swept lava spine spikes!
                draw_box(draw, [-6.8, 8.4 + idle_bob, -10.8], [6.8, 19.8 + idle_bob, 10.8], sc, tint);
                draw_box(draw, [-5.0, 7.8 + idle_bob, -9.2], [5.0, 10.2 + idle_bob, 9.2], lava_core, tint);
                for z in [-8.0_f32, -3.4, 1.2, 5.8, 9.6] {
                    draw_box_rot(draw, [0.0, 19.6 + idle_bob, z], 24.0, [1.0, 0.0, 0.0], [-1.3, 19.2 + idle_bob, z - 1.3], [1.3, 24.4 + idle_bob, z + 1.3], lava_core, tint);
                }

                // Forward-angled dragon neck + sculpted horned head + snapping fanged fiery jaw!
                draw_box_rot(draw, [0.0, 18.0 + idle_bob, -10.0], -22.0, [1.0, 0.0, 0.0], [-3.8, 17.2 + idle_bob, -14.8], [3.8, 28.6 + idle_bob, -8.2], sc, tint);
                draw.push();
                draw.rotate_about([0.0, 1.0, 0.0], head_yaw, [0.0, (25.0 + idle_bob) / 16.0, -13.0 / 16.0]);
                draw_head_box(draw, [-4.8, 22.4 + idle_bob, -23.2], [4.8, 30.8 + idle_bob, -13.4], sc, face, tint);
                draw_box(draw, [-3.3, 24.4 + idle_bob, -29.2], [3.3, 28.0 + idle_bob, -22.8], sc, tint);
                // Fangs + animated lower jaw
                draw_box(draw, [-3.0, 23.4 + idle_bob, -28.0], [-2.2, 24.6 + idle_bob, -26.8], ivory, tint);
                draw_box(draw, [2.2, 23.4 + idle_bob, -28.0], [3.0, 24.6 + idle_bob, -26.8], ivory, tint);
                let jaw = ((age * 0.14).sin().max(0.0)) * 12.0;
                draw_box_rot(draw, [0.0, 24.2 + idle_bob, -22.8], -jaw, [1.0, 0.0, 0.0], [-2.8, 22.0 + idle_bob, -28.4], [2.8, 24.2 + idle_bob, -22.6], sc, tint);
                // Swept backwards volcanic horns
                draw_box_rot(draw, [-3.8, 30.6 + idle_bob, -15.0], 32.0, [1.0, 0.0, 0.0], [-4.8, 30.2 + idle_bob, -16.6], [-2.6, 38.2 + idle_bob, -13.4], lava_core, tint);
                draw_box_rot(draw, [3.8, 30.6 + idle_bob, -15.0], 32.0, [1.0, 0.0, 0.0], [2.6, 30.2 + idle_bob, -16.6], [4.8, 38.2 + idle_bob, -13.4], lava_core, tint);
                draw.pop();

                // 3-tier fiery wyvern wings + 3-segment spaded lava tail!
                draw_wing_3tier(draw, [-6.8, 18.2 + idle_bob, -1.5], -1.0, age, wing_speed, 13.5, 13.0, 12.4, sc, lava_core, gold_flame, tint);
                draw_wing_3tier(draw, [6.8, 18.2 + idle_bob, -1.5], 1.0, age, wing_speed, 13.5, 13.0, 12.4, sc, lava_core, gold_flame, tint);
                draw_tail_3seg(draw, [0.0, 13.2 + idle_bob, 10.6], [0.0, 1.0, 0.0], age, 0.16, 15.0, 7.6, [2.8, 2.4], sc, lava_core, 1.75, tint);
            }

            // =========================================================================
            // 18. FROST GOLEM — Clean glacier crystal accents (`ice_glow`, ZERO eyes on feet/shoulders!), rib cage & core!
            // =========================================================================
            CreatureShape::FrostGolem => {
                let ice = "poke_beasts:block/mob_frost_crystal";
                let face = "poke_beasts:block/mob_frost_face";
                draw_leg_2seg(draw, [-6.2, 14.2, 0.0], leg_swing * 0.7, [-9.8, 0.0, -3.8], [-2.6, 14.5, 3.8], 2.8, ice, ice_glow, None, tint);
                draw_leg_2seg(draw, [6.2, 14.2, 0.0], -leg_swing * 0.7, [2.6, 0.0, -3.8], [9.8, 14.5, 3.8], 2.8, ice, ice_glow, None, tint);

                // Massive chiseled crystal titan torso + recessed glowing glacial heart + protective ribs
                draw_box(draw, [-11.4, 13.4, -6.6], [11.4, 33.8 + breath, 6.6], ice, tint);
                draw_box(draw, [-8.6, 14.2, -7.4], [8.6, 18.6, -6.65], ice, tint);
                draw_box(draw, [-9.2, 28.4, -7.4], [9.2, 33.4 + breath, -6.65], ice, tint);
                draw.push();
                draw.set_light(0x00F0_00F0);
                // Diamond glowing core crystal + 4 orbiting glacial shards (`ice_glow`, ZERO stray eyes!)
                draw_box_rot(draw, [0.0, 23.6, -7.4], 45.0, [0.0, 0.0, 1.0], [-3.4, 20.2, -8.2], [3.4, 27.0, -6.68], ice_glow, tint);
                for k in 0..4 {
                    let ang = age * 0.10 + (k as f32) * 1.5708;
                    draw_orbit_shard(draw, [0.0, 26.0, 0.0], 18.5, ang, (age * 0.16 + k as f32).sin() * 2.4, 1.75, ice_glow, tint);
                }
                draw.pop();

                // Angled jagged glacier shoulder pauldrons (`ice_glow`) + boulder-smashing 2-joint forearms!
                draw_box_rot(draw, [-12.5, 34.0, 0.0], 16.0, [0.0, 0.0, 1.0], [-17.0, 30.0, -5.0], [-8.8, 41.2, 5.0], ice_glow, tint);
                draw_box_rot(draw, [12.5, 34.0, 0.0], -16.0, [0.0, 0.0, 1.0], [8.8, 30.0, -5.0], [17.0, 41.2, 5.0], ice_glow, tint);
                draw_leg_2seg(draw, [-14.0, 30.5, 0.0], -leg_swing, [-18.4, 7.0, -4.4], [-11.2, 30.8, 4.4], 4.8, ice, ice_glow, None, tint);
                draw_leg_2seg(draw, [14.0, 30.5, 0.0], leg_swing, [11.2, 7.0, -4.4], [18.4, 30.8, 4.4], 4.8, ice, ice_glow, None, tint);

                // Crowned rune-visor glacial head!
                draw.push();
                draw.set_light(0x00F0_00F0);
                draw.rotate_about([0.0, 1.0, 0.0], head_yaw, [0.0, 33.8 / 16.0, 0.0]);
                draw_head_box(draw, [-5.6, 33.8, -5.6], [5.6, 43.8, 5.6], ice, face, tint);
                draw_box(draw, [-6.0, 43.4, -4.5], [-3.8, 47.4, 2.5], ice_glow, tint);
                draw_box(draw, [3.8, 43.4, -4.5], [6.0, 47.4, 2.5], ice_glow, tint);
                draw_box(draw, [-2.0, 43.4, -5.2], [2.0, 48.2, -2.5], ice_glow, tint);
                draw.pop();
            }

            // =========================================================================
            // 19. STORM GRIFFIN — Eagle talons front + Lion paws rear, lightning crest & 3-tier storm wings!
            // =========================================================================
            CreatureShape::StormGriffin => {
                let fea = "poke_beasts:block/mob_storm_feathers";
                let face = "poke_beasts:block/mob_storm_face";
                let gold = "poke_beasts:block/mob_lion_fur";
                // Front eagle talons + rear muscular lion legs
                draw_leg_2seg(draw, [-4.6, 10.4, -7.2], leg_swing, [-6.6, 0.0, -9.2], [-2.6, 10.6, -5.2], 2.0, fea, gold_flame, Some(hoof), tint);
                draw_leg_2seg(draw, [4.6, 10.4, -7.2], -leg_swing, [2.6, 0.0, -9.2], [6.6, 10.6, -5.2], 2.0, fea, gold_flame, Some(hoof), tint);
                draw_leg_2seg(draw, [-4.5, 10.2, 7.2], -leg_swing, [-6.5, 0.0, 5.2], [-2.5, 10.5, 9.2], 2.0, gold, ivory, Some(ivory), tint);
                draw_leg_2seg(draw, [4.5, 10.2, 7.2], leg_swing, [2.5, 0.0, 5.2], [6.5, 10.5, 9.2], 2.0, gold, ivory, Some(ivory), tint);

                // Hybrid storm-eagle chest + golden lion hindquarters
                draw_box(draw, [-6.4, 9.6 + idle_bob, -11.0], [6.4, 20.4 + idle_bob, 0.5], fea, tint);
                draw_box(draw, [-5.6, 10.0 + idle_bob, 0.0], [5.6, 19.2 + idle_bob, 11.0], gold, tint);
                draw_box(draw, [-5.4, 11.2 + idle_bob, -12.0], [5.4, 18.6 + idle_bob, -6.5], gold_flame, tint);

                // Proud storm-griffin head + hooked lightning beak + swept golden crest & ear tufts
                draw.push();
                draw.set_light(0x00F0_00F0);
                draw.rotate_about([0.0, 1.0, 0.0], head_yaw, [0.0, (18.5 + idle_bob) / 16.0, -10.8 / 16.0]);
                draw_head_box(draw, [-4.6, 15.2 + idle_bob, -19.2], [4.6, 24.6 + idle_bob, -10.2], fea, face, tint);
                draw_box(draw, [-1.9, 17.0 + idle_bob, -23.8], [1.9, 20.4 + idle_bob, -19.0], gold_flame, tint);
                draw_box_rot(draw, [0.0, 17.8 + idle_bob, -23.4], -30.0, [1.0, 0.0, 0.0], [-1.3, 15.0 + idle_bob, -24.5], [1.3, 18.2 + idle_bob, -22.2], gold_flame, tint);
                draw_box_rot(draw, [0.0, 24.4 + idle_bob, -14.0], 22.0, [1.0, 0.0, 0.0], [-1.5, 24.0 + idle_bob, -16.5], [1.5, 30.2 + idle_bob, -11.2], gold_flame, tint);
                draw_box_rot(draw, [-4.8, 23.0 + idle_bob, -13.0], 24.0, [0.0, 0.0, 1.0], [-6.4, 22.6 + idle_bob, -14.8], [-4.0, 28.2 + idle_bob, -11.4], gold_flame, tint);
                draw_box_rot(draw, [4.8, 23.0 + idle_bob, -13.0], -24.0, [0.0, 0.0, 1.0], [4.0, 22.6 + idle_bob, -14.8], [6.4, 28.2 + idle_bob, -11.4], gold_flame, tint);
                draw.pop();

                // 3-tier storm-blue & lightning-gold wings + orbiting storm sparks + 3-seg lion tail!
                draw_wing_3tier(draw, [-6.4, 18.8 + idle_bob, -1.5], -1.0, age, wing_speed + 0.04, 13.5, 13.0, 11.8, fea, fea, gold_flame, tint);
                draw_wing_3tier(draw, [6.4, 18.8 + idle_bob, -1.5], 1.0, age, wing_speed + 0.04, 13.5, 13.0, 11.8, fea, fea, gold_flame, tint);
                draw_orbit_shard(draw, [0.0, 18.0 + idle_bob, 0.0], 14.0, age * 0.18, (age * 0.28).sin() * 2.0, 1.2, gold_flame, tint);
                draw_orbit_shard(draw, [0.0, 18.0 + idle_bob, 0.0], 14.0, age * 0.18 + 3.14, -(age * 0.28).sin() * 2.0, 1.2, ice_glow, tint);
                draw_tail_3seg(draw, [0.0, 15.6 + idle_bob, 10.8], [0.0, 1.0, 0.0], age, 0.20, 15.0, 5.4, [1.2, 1.2], gold, gold_flame, 2.0, tint);
            }

            // =========================================================================
            // 20. CRYSTAL DRAGON — Apex prismatic dragon, S-curved neck, 4 prism crown horns, 3-tier crystal wings & 4 shards!
            // =========================================================================
            CreatureShape::CrystalDragon => {
                let cry = "poke_beasts:block/mob_crystal_scales";
                let face = "poke_beasts:block/mob_crystal_face";
                let ice = "poke_beasts:block/mob_frost_crystal";
                draw.set_light(0x00F0_00F0);
                draw_leg_2seg(draw, [-5.8, 10.5, -6.8], leg_swing, [-8.2, 0.0, -9.0], [-3.4, 10.8, -4.4], 2.5, cry, ice, Some(ice_glow), tint);
                draw_leg_2seg(draw, [5.8, 10.5, -6.8], -leg_swing, [3.4, 0.0, -9.0], [8.2, 10.8, -4.4], 2.5, cry, ice, Some(ice_glow), tint);
                draw_leg_2seg(draw, [-5.8, 10.5, 8.2], -leg_swing, [-8.2, 0.0, 5.8], [-3.4, 10.8, 10.6], 2.5, cry, ice, Some(ice_glow), tint);
                draw_leg_2seg(draw, [5.8, 10.5, 8.2], leg_swing, [3.4, 0.0, 5.8], [8.2, 10.8, 10.6], 2.5, cry, ice, Some(ice_glow), tint);

                // Multi-faceted crystalline dragon body + luminous belly plates + angled prism dorsal spikes
                draw_box(draw, [-7.8, 9.2 + idle_bob, -12.6], [7.8, 21.8 + idle_bob, 12.6], cry, tint);
                draw_box(draw, [-6.0, 8.4 + idle_bob, -10.8], [6.0, 11.2 + idle_bob, 10.8], ice_glow, tint);
                for (z, h) in [(-9.5_f32, 28.0), (-3.5, 30.8), (2.5, 29.2), (8.5, 26.8)] {
                    draw_box_rot(draw, [0.0, 21.5 + idle_bob, z], 22.0, [1.0, 0.0, 0.0], [-1.7, 21.0 + idle_bob, z - 1.9], [1.7, h + idle_bob, z + 1.9], ice_glow, tint);
                }

                // Graceful forward-angled 2-segment neck + regal dragon skull + articulated fanged jaw + 4 swept prism horns!
                draw_box_rot(draw, [0.0, 19.5 + idle_bob, -11.5], -22.0, [1.0, 0.0, 0.0], [-4.0, 18.8 + idle_bob, -16.8], [4.0, 27.0 + idle_bob, -9.8], cry, tint);
                draw_box_rot(draw, [0.0, 26.5 + idle_bob, -15.0], -10.0, [1.0, 0.0, 0.0], [-3.6, 25.5 + idle_bob, -17.6], [3.6, 31.8 + idle_bob, -12.6], cry, tint);
                draw.push();
                draw.rotate_about([0.0, 1.0, 0.0], head_yaw, [0.0, (29.0 + idle_bob) / 16.0, -16.5 / 16.0]);
                draw_head_box(draw, [-5.2, 25.4 + idle_bob, -27.2], [5.2, 34.8 + idle_bob, -16.6], cry, face, tint);
                draw_box(draw, [-3.4, 27.4 + idle_bob, -34.0], [3.4, 31.2 + idle_bob, -26.8], cry, tint);
                draw_box(draw, [-3.0, 26.4 + idle_bob, -32.8], [-2.2, 27.6 + idle_bob, -31.5], ice_glow, tint);
                draw_box(draw, [2.2, 26.4 + idle_bob, -32.8], [3.0, 27.6 + idle_bob, -31.5], ice_glow, tint);
                let jaw = ((age * 0.13).sin().max(0.0)) * 12.0;
                draw_box_rot(draw, [0.0, 27.2 + idle_bob, -26.8], -jaw, [1.0, 0.0, 0.0], [-2.8, 25.0 + idle_bob, -33.0], [2.8, 27.2 + idle_bob, -26.4], cry, tint);
                // 4 majestic back-swept prism crown horns!
                draw_box_rot(draw, [-4.2, 34.5 + idle_bob, -18.5], 34.0, [1.0, 0.0, 0.0], [-5.2, 34.0 + idle_bob, -20.2], [-3.0, 44.0 + idle_bob, -17.0], ice_glow, tint);
                draw_box_rot(draw, [4.2, 34.5 + idle_bob, -18.5], 34.0, [1.0, 0.0, 0.0], [3.0, 34.0 + idle_bob, -20.2], [5.2, 44.0 + idle_bob, -17.0], ice_glow, tint);
                draw_box_rot(draw, [-1.8, 34.5 + idle_bob, -21.0], 18.0, [1.0, 0.0, 0.0], [-2.6, 34.2 + idle_bob, -22.2], [-0.8, 40.5 + idle_bob, -19.8], ice, tint);
                draw_box_rot(draw, [1.8, 34.5 + idle_bob, -21.0], 18.0, [1.0, 0.0, 0.0], [0.8, 34.2 + idle_bob, -22.2], [2.6, 40.5 + idle_bob, -19.8], ice, tint);
                draw.pop();

                // Huge 3-tier prismatic dragon wings + 4 orbiting crystal shards + 3-seg spearhead tail!
                draw_wing_3tier(draw, [-7.8, 20.0 + idle_bob, -1.5], -1.0, age, wing_speed + 0.02, 15.5, 15.0, 14.0, cry, ice, ice_glow, tint);
                draw_wing_3tier(draw, [7.8, 20.0 + idle_bob, -1.5], 1.0, age, wing_speed + 0.02, 15.5, 15.0, 14.0, cry, ice, ice_glow, tint);
                for k in 0..4 {
                    let ang = age * 0.13 + (k as f32) * 1.5708;
                    draw_orbit_shard(draw, [0.0, 19.0 + idle_bob, 0.0], 18.0, ang, (age * 0.2 + k as f32).sin() * 2.6, 1.75, ice_glow, tint);
                }
                draw_tail_3seg(draw, [0.0, 14.8 + idle_bob, 12.4], [0.0, 1.0, 0.0], age, 0.16, 15.0, 8.8, [3.2, 2.8], cry, ice_glow, 2.0, tint);
            }
        }

        // Visible 3D leather & gold saddle perched cleanly on the back of saddled custom PokeBeasts!
        if crate::ui::is_entity_saddled(entity.id) {
            let saddle_y: f32 = match self.shape {
                CreatureShape::Giraffe => 27.6,
                CreatureShape::Elephant => 32.4,
                CreatureShape::Rhino => 24.8,
                CreatureShape::ForestBear => 22.4,
                CreatureShape::CrystalDragon => 21.8 + idle_bob,
                CreatureShape::StormGriffin => 20.4 + idle_bob,
                CreatureShape::MagmaDrake => 19.8 + idle_bob,
                CreatureShape::Lion => 19.0,
                CreatureShape::Tiger => 18.4,
                CreatureShape::Orca => 17.2 + idle_bob,
                CreatureShape::Phoenix => 16.8 + idle_bob,
                CreatureShape::Eagle => 15.6 + idle_bob,
                CreatureShape::Shark => 14.6 + idle_bob,
                CreatureShape::Capybara => 14.4,
                CreatureShape::ArcticFox => 13.6,
                CreatureShape::Crocodile => 10.6,
                CreatureShape::Gorilla => 24.5,
                CreatureShape::Penguin => 15.0,
                CreatureShape::ShadowStalker => 31.8,
                CreatureShape::FrostGolem => 33.8,
            };
            let leather = "poke_beasts:block/mob_bear_fur";
            // Main saddle cushion + raised pommel & cantle + golden buckle straps!
            draw_box(draw, [-4.8, saddle_y - 0.6, -4.4], [4.8, saddle_y + 1.3, 4.4], leather, 0xCC7744);
            draw_box(draw, [-4.0, saddle_y + 1.1, -4.4], [4.0, saddle_y + 2.5, -2.8], leather, 0x994422);
            draw_box(draw, [-4.0, saddle_y + 1.1, 2.8], [4.0, saddle_y + 2.3, 4.4], leather, 0x994422);
            draw_box(draw, [-5.3, saddle_y - 4.2, -1.0], [-4.5, saddle_y + 0.6, 1.0], gold_flame, 0xFFFFFF);
            draw_box(draw, [4.5, saddle_y - 4.2, -1.0], [5.3, saddle_y + 0.6, 1.0], gold_flame, 0xFFFFFF);
        }

        draw.pop();
        Ok(())
    }
}
