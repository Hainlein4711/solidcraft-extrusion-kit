use serde_json::{Value, json};

use crate::common::{
    PlanError, Step, boolean, box_step, choice, cylinder_step, field, number, round,
};

const OVERRUN: f64 = 1.0;

pub const BODY: &str = "Extrusion panel clip";

#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub series: u32,
    pub panel_thickness: f64,
    pub clip_width: f64,
    pub overhang: f64,
    pub clearance: f64,
    pub screw_hole: bool,
}

fn slot_dims(series: u32) -> (f64, f64, f64) {
    // (neck_w, wing_w, wing_h)
    match series {
        30 | 40 => (7.6, 13.5, 2.8),
        _ => (5.6, 10.2, 2.2),
    }
}

pub fn request(params: &Value) -> Result<Request, PlanError> {
    if !params.is_object() {
        return Err(field("params", "must be an object"));
    }
    let series_str = choice(params, "series", "20", &["20", "30", "40"])?;
    let series: u32 = match series_str.as_str() {
        "30" => 30,
        "40" => 40,
        _ => 20,
    };
    let panel_thickness = number(params, "panel_thickness", 3.0, (2.0, 10.0))?;
    let clip_width = number(params, "clip_width", 16.0, (10.0, 30.0))?;
    let overhang = number(params, "overhang", 10.0, (6.0, 20.0))?;
    let clearance = number(params, "clearance", 0.2, (0.0, 0.6))?;
    let screw_hole = boolean(params, "screw_hole", false)?;

    Ok(Request {
        series,
        panel_thickness,
        clip_width,
        overhang,
        clearance,
        screw_hole,
    })
}

pub fn steps(r: &Request, origin_x: f64) -> Vec<Step> {
    let (neck_w, wing_w, wing_h) = slot_dims(r.series);
    let w = r.clip_width;
    let body_t = 3.0;
    let total_l = round(r.series as f64 * 0.5 + r.overhang);
    let step_z = round(r.panel_thickness + r.clearance);
    let mut out = Vec::new();

    // Base retaining arm on Z = 0 .. body_t
    out.push(box_step(
        true,
        Some(BODY),
        [origin_x, 0.0, 0.0],
        [total_l, w, body_t],
        None,
    ));

    // Spacer block under extrusion side so overhang sits over the panel at step_z
    let neck_x = round(origin_x + 2.0);
    let neck_y = round((w - neck_w) / 2.0);
    out.push(box_step(
        false,
        None,
        [neck_x, neck_y, body_t],
        [round(r.series as f64 * 0.5), neck_w, step_z],
        Some("join"),
    ));

    // Twist-in T-wing at top of neck
    let wing_y = round((w - wing_w) / 2.0);
    out.push(box_step(
        false,
        None,
        [neck_x, wing_y, round(body_t + step_z)],
        [round(neck_w), wing_w, wing_h],
        Some("join"),
    ));

    // Optional lock screw hole through the panel-retaining arm
    if r.screw_hole {
        let hx = round(origin_x + total_l - r.overhang / 2.0);
        let hy = round(w / 2.0);
        out.push(cylinder_step(
            [hx, hy, -OVERRUN],
            3.4,
            round(body_t + 2.0 * OVERRUN),
            None,
            "cut",
        ));
    }

    out
}

pub fn reply(r: &Request, body: &str) -> Value {
    json!({
        "body": body,
        "series": r.series,
        "panel_thickness": r.panel_thickness,
        "notes": [
            "Print on its side (rotate 90° around X) or flat on Z = 0; twist 90° into the extrusion slot.",
        ],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_panel_clip() {
        let r =
            request(&json!({"series": "20", "panel_thickness": 3.0, "screw_hole": true})).unwrap();
        assert!(steps(&r, 0.0)[0].creates);
    }
}
