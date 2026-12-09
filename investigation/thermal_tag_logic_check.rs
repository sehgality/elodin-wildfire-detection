// Standalone verification of Elodin's thermal-tag matching + encoding logic.
//
// Why this exists: after migrating to v0.22.0's effect_params schema, the LWIR
// camera stopped detecting the heat_source entity entirely (flat R_max,
// no correlation to distance or temperature). Before assuming it's a bug in
// elodin-sys, I traced the full pipeline in elodin's own source
// (github.com/elodin-sys/elodin, libs/elodin-editor/src/sensor_camera.rs and
// assets/shaders/sensor_output.wgsl) and copied the core logic verbatim here
// to test in isolation, with no Bevy/Cesium/GPU dependencies, against the
// exact values this project uses (heat_source @ 800C, emissivity 0.95).
//
// Run with: rustc thermal_tag_logic_check.rs -o /tmp/check && /tmp/check
//
// Result: every piece of logic checks out. The entity-name match succeeds,
// and the temperature encode/blend math produces a pixel ~730C hotter than
// background. So on paper this should render as a hot target -- which points
// the bug at runtime behavior this file can't exercise: specifically
// spawn_thermal_mask_proxies() in sensor_camera.rs (lines ~1130-1192), the
// function that actually walks the Bevy entity hierarchy and spawns the
// tagged proxy mesh each frame. Of sensor_camera.rs's 20 unit tests, none
// touch this function -- it's the one untested link in the chain.

struct ThrusterThermal;
impl ThrusterThermal {
    const MIN_TEMPERATURE_C: f32 = -100.0;
    const MAX_TEMPERATURE_C: f32 = 3000.0;
}

#[derive(Debug, Clone, Copy)]
struct Vec4(f32, f32, f32, f32);

fn thermal_mask_rgba(temperature_c: f32, emissivity: f32) -> Vec4 {
    let normalized = ((temperature_c - ThrusterThermal::MIN_TEMPERATURE_C)
        / (ThrusterThermal::MAX_TEMPERATURE_C - ThrusterThermal::MIN_TEMPERATURE_C))
        .clamp(0.0, 1.0);
    let emissivity = emissivity.clamp(0.0, 1.0);
    Vec4(normalized * emissivity, emissivity, 0.0, 1.0)
}

fn matches(eql: &str, tag_entity_name: &str) -> bool {
    eql.strip_prefix(tag_entity_name)
        .is_some_and(|suffix| suffix.starts_with(".world_pos"))
}

const THERMAL_MASK_MIN_C: f32 = -100.0;
const THERMAL_MASK_MAX_C: f32 = 3000.0;
fn blend_scene_temperature(scene_temperature_c: f32, encoded: Vec4) -> f32 {
    let weight = encoded.1.clamp(0.0, 1.0);
    if weight > 1e-6 {
        let tagged_c = THERMAL_MASK_MIN_C
            + (THERMAL_MASK_MAX_C - THERMAL_MASK_MIN_C) * (encoded.0 / weight).clamp(0.0, 1.0);
        scene_temperature_c * (1.0 - weight) + tagged_c * weight
    } else {
        scene_temperature_c
    }
}

fn main() {
    println!("=== 1. Does our exact setup produce a match? ===");
    let eql = "heat_source.world_pos";
    let tag_entity_name = "heat_source";
    let is_match = matches(eql, tag_entity_name);
    println!("eql = {eql:?}, tag.entity_name = {tag_entity_name:?} -> matches = {is_match}");

    println!();
    println!("=== 2. Encoding at our tested temperatures ===");
    for (temp, emis) in [(800.0_f32, 0.95_f32), (5000.0_f32, 0.95_f32)] {
        let encoded = thermal_mask_rgba(temp, emis);
        println!("thermal_mask_rgba({temp}, {emis}) = {encoded:?}");
    }

    println!();
    println!("=== 3. Blending into a plausible background scene temperature (~28C ambient) ===");
    let background_c = 28.0_f32;
    for (temp, emis) in [(800.0_f32, 0.95_f32), (5000.0_f32, 0.95_f32)] {
        let encoded = thermal_mask_rgba(temp, emis);
        let blended = blend_scene_temperature(background_c, encoded);
        println!(
            "temp={temp:>6.1}C emis={emis} -> encoded={encoded:?} -> blended scene temp = {blended:.2}C (background was {background_c}C)"
        );
    }

    println!();
    println!("=== Conclusion ===");
    if is_match {
        println!("MATCH SUCCEEDS and the encode/blend math produces a dramatically hotter");
        println!("pixel temperature than background for both test temperatures.");
        println!("=> On paper, this logic should have made the heat source visible.");
        println!("=> The break must be at runtime: either the proxy mesh never actually");
        println!("   gets spawned/rendered, the mask texture never reaches the final shader");
        println!("   bind group correctly, or something else outside this pure logic.");
    } else {
        println!("MATCH FAILS. This alone would explain the flat R_max with zero correlation");
        println!("to temperature or distance -- the entity is never recognized as tagged.");
    }
}
