use serde_json::{Value, json};

use crate::common::{PlanError, Step, box_step, choice, cylinder_step, field, number, round};

const OVERRUN: f64 = 1.0;
pub const BODY: &str = "Extrusion cable clip";

#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub series: String,
    pub cable_diameter: f64,
    pub style: String,
    pub width: f64,
    pub wall: f64,
    pub slot_w: f64,
}

pub fn request(params: &Value) -> Result<Request, PlanError> {
    if !params.is_object() {
        return Err(field("params", "must be an object"));
    }
    let series = choice(params, "series", "20", &["20", "30", "40"])?;
    let cable_diameter = number(params, "cable_diameter", 6.0, (2.5, 25.0))?;
    let style = choice(params, "style", "open", &["open", "closed"])?;
    let width = number(params, "width", 10.0, (5.0, 30.0))?;
    let wall = number(params, "wall", 2.0, (1.2, 5.0))?;
    let slot_w = if series == "20" { 5.8 } else { 7.8 };

    Ok(Request {
        series,
        cable_diameter,
        style,
        width,
        wall,
        slot_w,
    })
}

pub fn steps(r: &Request, origin_x: f64) -> Vec<Step> {
    let mut out = Vec::new();
    let od = round(r.cable_diameter + 2.0 * r.wall);
    let stem_h = 2.0;
    let foot_h = 2.2;
    let foot_w = round(r.slot_w + 3.4);

    // Twist-in T-foot at bottom (on Z = 0, oriented along Y, width along X = width)
    // Print flat on side (Y-Z plane on Z = 0? No, let's print upright along Y = width? Actually printing with clip axis along Z means zero supports!)
    // Let's orient clip axis along Z (height = r.width), so the cross-section is in X-Y! That prints 100% flat on Z = 0 with maximum layer strength!
    let cx = round(origin_x + od / 2.0);
    let cy = round(foot_h + stem_h + od / 2.0);

    // Cable ring cylinder (axis Z)
    out.push(Step {
        command: "solid.cylinder",
        params: json!({
            "base": [cx, cy, 0.0],
            "diameter": od,
            "height": r.width,
            "body_name": BODY
        }),
        creates: true,
        uses_sketch: false,
    });

    // Stem connecting ring to T-foot
    out.push(box_step(
        false,
        None,
        [round(cx - r.slot_w / 2.0), foot_h, 0.0],
        [r.slot_w, round(stem_h + r.wall), r.width],
        Some("join"),
    ));

    // Twist-in T-foot at Y = 0 .. foot_h
    out.push(box_step(
        false,
        None,
        [round(cx - foot_w / 2.0), 0.0, 0.0],
        [foot_w, foot_h, r.width],
        Some("join"),
    ));

    // Cable bore cut
    out.push(cylinder_step(
        [cx, cy, -OVERRUN],
        r.cable_diameter,
        r.width + 2.0 * OVERRUN,
        None,
        "cut",
    ));

    // Open C-clip slot at top (+Y)
    if r.style == "open" {
        let gap = round(r.cable_diameter * 0.72);
        out.push(box_step(
            false,
            None,
            [round(cx - gap / 2.0), cy, -OVERRUN],
            [gap, round(od / 2.0 + OVERRUN), r.width + 2.0 * OVERRUN],
            Some("cut"),
        ));
    }

    out
}

pub fn reply(r: &Request, body: &str) -> Value {
    json!({
        "body": body,
        "series": r.series,
        "cable_diameter": r.cable_diameter,
        "style": r.style,
        "notes": [
            "Print flat on Z = 0 as oriented; twist 90° to lock into the extrusion slot.",
        ],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_cable_clip() {
        let r = request(&json!({"style": "open"})).unwrap();
        assert_eq!(steps(&r, 0.0).len(), 5);
        let r2 = request(&json!({"style": "closed"})).unwrap();
        assert_eq!(steps(&r2, 0.0).len(), 4);
    }
}
