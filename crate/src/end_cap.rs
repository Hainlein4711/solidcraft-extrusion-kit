use serde_json::{Value, json};

use crate::common::{
    PlanError, Step, boolean, box_step, choice, counterbore_step, cylinder_step, field, number,
    round, slot_dims, slot_dims_series,
};

pub const PROFILES: &[&str] = &[
    "2020", "2040", "2060", "4040", "3030", "3060", "1010", "1515",
];
pub const SLOTS: &[&str] = &["t-slot", "v-slot"];
pub const VARIANTS: &[&str] = &["standard", "foot", "cable", "mount-tab", "screw"];
const OVERRUN: f64 = 1.0;

pub const BODY: &str = "Extrusion end cap";

#[derive(Debug, Clone, PartialEq)]
pub struct ProfileSpec {
    pub pitch: f64,
    pub nx: usize,
    pub ny: usize,
    pub bore: f64,
    pub slot_w: f64,
}

pub fn profile_spec_for(name: &str, slot_type: &str) -> Result<ProfileSpec, PlanError> {
    match name {
        "2020" => Ok(ProfileSpec {
            pitch: 20.0,
            nx: 1,
            ny: 1,
            bore: 4.2,
            slot_w: slot_dims(20).opening,
        }),
        "2040" => Ok(ProfileSpec {
            pitch: 20.0,
            nx: 1,
            ny: 2,
            bore: 4.2,
            slot_w: slot_dims(20).opening,
        }),
        "2060" => Ok(ProfileSpec {
            pitch: 20.0,
            nx: 1,
            ny: 3,
            bore: 4.2,
            slot_w: slot_dims(20).opening,
        }),
        "4040" if slot_type == "v-slot" => Ok(ProfileSpec {
            pitch: 20.0,
            nx: 2,
            ny: 2,
            bore: 4.2,
            slot_w: slot_dims(20).opening,
        }),
        "4040" => Ok(ProfileSpec {
            pitch: 40.0,
            nx: 1,
            ny: 1,
            bore: 8.5,
            slot_w: slot_dims(40).opening,
        }),
        "3030" => Ok(ProfileSpec {
            pitch: 30.0,
            nx: 1,
            ny: 1,
            bore: 6.8,
            slot_w: slot_dims(30).opening,
        }),
        "3060" => Ok(ProfileSpec {
            pitch: 30.0,
            nx: 1,
            ny: 2,
            bore: 6.8,
            slot_w: slot_dims(30).opening,
        }),
        "1010" => Ok(ProfileSpec {
            pitch: 25.4,
            nx: 1,
            ny: 1,
            bore: 5.2,
            slot_w: slot_dims_series("10").map(|s| s.opening).unwrap_or(6.5),
        }),
        "1515" => Ok(ProfileSpec {
            pitch: 38.1,
            nx: 1,
            ny: 1,
            bore: 6.8,
            slot_w: slot_dims_series("15").map(|s| s.opening).unwrap_or(8.2),
        }),
        _ => Err(field("profile", "unknown extrusion profile")),
    }
}

#[cfg(test)]
pub fn profile_spec(name: &str) -> Result<ProfileSpec, PlanError> {
    profile_spec_for(name, "t-slot")
}

#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub profile_name: String,
    pub spec: ProfileSpec,
    pub slot_type: String,
    pub variant: String,
    pub cap_thickness: f64,
    pub peg_depth: f64,
    pub clearance: f64,
    pub slot_nubs: bool,
    pub hole_diameter: f64,
    pub tab_length: f64,
}

pub fn request(params: &Value) -> Result<Request, PlanError> {
    if !params.is_object() {
        return Err(field("params", "must be an object"));
    }
    let profile_name = choice(params, "profile", "2020", PROFILES)?;
    let slot_type = choice(params, "slot_type", "t-slot", SLOTS)?;
    let spec = profile_spec_for(&profile_name, &slot_type)?;
    let variant = choice(params, "variant", "standard", VARIANTS)?;
    let default_t = if variant == "foot" { 7.0 } else { 4.0 };
    let cap_thickness = number(params, "cap_thickness", default_t, (2.0, 25.0))?;
    let peg_depth = number(params, "peg_depth", 8.0, (0.0, 25.0))?;
    let clearance = number(params, "clearance", 0.15, (0.0, 0.8))?;
    let slot_nubs = boolean(params, "slot_nubs", true)?;
    let default_hole = if variant == "cable" {
        8.0
    } else if spec.pitch >= 30.0 {
        8.4
    } else {
        5.5
    };
    let hole_diameter = number(params, "hole_diameter", default_hole, (2.0, 24.0))?;
    let tab_length = number(params, "tab_length", 18.0, (10.0, 50.0))?;

    if variant == "cable" && hole_diameter >= spec.pitch - 4.0 {
        return Err(field("hole_diameter", "too large for the profile pitch"));
    }

    Ok(Request {
        profile_name,
        spec,
        slot_type,
        variant,
        cap_thickness,
        peg_depth,
        clearance,
        slot_nubs,
        hole_diameter,
        tab_length,
    })
}

pub fn steps(r: &Request, origin_x: f64) -> Vec<Step> {
    let w = round(r.spec.nx as f64 * r.spec.pitch);
    let d = round(r.spec.ny as f64 * r.spec.pitch);
    let t = r.cap_thickness;
    let mut out = Vec::new();

    // Base cap plate on Z = 0 .. t
    out.push(box_step(
        true,
        Some(BODY),
        [origin_x, 0.0, 0.0],
        [w, d, t],
        None,
    ));

    // Chamfer the 4 bottom edges slightly for clean look & elephant-foot relief
    let ch = 0.8_f64.min(t * 0.35);
    out.push(Step {
        command: "solid.chamfer",
        params: json!({
            "edges": [
                [round(origin_x + w * 0.5), 0.0, 0.0],
                [round(origin_x + w * 0.5), d, 0.0],
                [origin_x, round(d * 0.5), 0.0],
                [round(origin_x + w), round(d * 0.5), 0.0]
            ],
            "distance": round(ch),
            "tangent_chain": false
        }),
        creates: false,
        uses_sketch: false,
    });

    // Optional rubber-foot recess on bottom (Z = 0)
    if r.variant == "foot" && t >= 4.5 {
        let pad = round(w.min(d) - 6.0);
        out.push(box_step(
            false,
            None,
            [
                round(origin_x + (w - pad) / 2.0),
                round((d - pad) / 2.0),
                -OVERRUN,
            ],
            [pad, pad, 1.6 + OVERRUN],
            Some("cut"),
        ));
    }

    // Center press-fit pegs pointing +Z
    if r.peg_depth > 0.0 {
        let peg_d = round((r.spec.bore - 2.0 * r.clearance).max(2.0));
        for ix in 0..r.spec.nx {
            for iy in 0..r.spec.ny {
                let px = round(origin_x + (ix as f64 + 0.5) * r.spec.pitch);
                let py = round((iy as f64 + 0.5) * r.spec.pitch);
                out.push(cylinder_step([px, py, t], peg_d, r.peg_depth, None, "join"));
            }
        }
    }

    // Anti-rotation slot nubs along outer perimeter
    if r.slot_nubs && r.peg_depth >= 3.0 {
        let nub_w = round((r.spec.slot_w - 2.0 * r.clearance).max(3.0));
        let nub_t = if r.slot_type == "v-slot" { 2.4 } else { 2.8 };
        let nub_h = round(r.peg_depth.min(6.0));
        for ix in 0..r.spec.nx {
            let cx = round(origin_x + (ix as f64 + 0.5) * r.spec.pitch);
            out.push(box_step(
                false,
                None,
                [round(cx - nub_w / 2.0), 1.0, t],
                [nub_w, nub_t, nub_h],
                Some("join"),
            ));
            out.push(box_step(
                false,
                None,
                [round(cx - nub_w / 2.0), round(d - 1.0 - nub_t), t],
                [nub_w, nub_t, nub_h],
                Some("join"),
            ));
        }
    }

    // Variant features
    match r.variant.as_str() {
        "mount-tab" => {
            let tab_w = r.tab_length;
            let tab_d = d.min(24.0);
            let tab_y = round((d - tab_d) / 2.0);
            out.push(box_step(
                false,
                None,
                [round(origin_x + w), tab_y, 0.0],
                [tab_w, tab_d, t],
                Some("join"),
            ));
            out.push(cylinder_step(
                [round(origin_x + w + tab_w * 0.55), round(d / 2.0), -OVERRUN],
                r.hole_diameter,
                t + 2.0 * OVERRUN,
                None,
                "cut",
            ));
        }
        "cable" => {
            let cx = round(origin_x + w / 2.0);
            let cy = round(d / 2.0);
            out.push(cylinder_step(
                [cx, cy, -OVERRUN],
                r.hole_diameter,
                t + r.peg_depth + 2.0 * OVERRUN,
                None,
                "cut",
            ));
        }
        "screw" => {
            for ix in 0..r.spec.nx {
                for iy in 0..r.spec.ny {
                    let px = round(origin_x + (ix as f64 + 0.5) * r.spec.pitch);
                    let py = round((iy as f64 + 0.5) * r.spec.pitch);
                    out.push(cylinder_step(
                        [px, py, -OVERRUN],
                        r.hole_diameter,
                        t + r.peg_depth + 2.0 * OVERRUN,
                        None,
                        "cut",
                    ));
                    // Counterbore on bottom (Z = 0)
                    out.push(counterbore_step([px, py], r.hole_diameter));
                }
            }
        }
        _ => {}
    }

    out
}

pub fn reply(r: &Request, body: &str) -> Value {
    json!({
        "body": body,
        "profile": r.profile_name,
        "slot_type": r.slot_type,
        "variant": r.variant,
        "notes": [
            "Print flat on Z = 0 with the pegs pointing up (+Z) without supports.",
        ],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_and_builds_all_variants() {
        for v in VARIANTS {
            let r = request(&json!({"profile": "2040", "variant": v})).unwrap();
            assert!(!steps(&r, 0.0).is_empty());
        }
        assert!(request(&json!({"profile": "5050"})).is_err());
        assert!(request(&json!({"cap_thickness": 1.0})).is_err());
    }

    #[test]
    fn screw_counterbore_keeps_its_shape() {
        let r =
            request(&json!({"profile": "2020", "variant": "screw", "slot_nubs": false})).unwrap();
        let s = steps(&r, 0.0);
        let last = s.last().unwrap();
        assert_eq!(
            last.params,
            json!({"base": [10.0, 10.0, -1.0], "diameter": 9.1, "height": 3.4, "operation": "cut"})
        );
    }

    #[test]
    fn profile_4040_matches_frame_builder() {
        let spec = profile_spec("4040").unwrap();
        let sec = crate::frame_builder::section("4040").unwrap();
        assert_eq!(spec.pitch, sec.pitch);
        assert_eq!(spec.nx, sec.nx);
        assert_eq!(spec.ny, sec.ny);
        assert_eq!(spec.bore, sec.bore);
        assert_eq!(spec.slot_w, sec.slot.opening);
    }

    #[test]
    fn profile_4040_v_slot_matches_frame_builder() {
        let spec = profile_spec_for("4040", "v-slot").unwrap();
        let sec = crate::frame_builder::section_for("4040", true).unwrap();
        assert_eq!((spec.pitch, spec.nx, spec.ny), (20.0, 2, 2));
        assert_eq!(spec.pitch, sec.pitch);
        assert_eq!(spec.nx, sec.nx);
        assert_eq!(spec.ny, sec.ny);
        assert_eq!(spec.bore, sec.bore);
        assert_eq!(spec.slot_w, sec.slot.opening);
    }
}
