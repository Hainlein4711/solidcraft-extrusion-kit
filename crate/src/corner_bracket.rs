use serde_json::{Value, json};

use crate::common::{
    PlanError, Step, boolean, box_step, choice, cylinder_step, field, number, round,
};

const OVERRUN: f64 = 1.0;
pub const BODY: &str = "Extrusion corner bracket";

#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub series: String,
    pub pitch: f64,
    pub slot_w: f64,
    pub leg_length: f64,
    pub thickness: f64,
    pub gussets: bool,
    pub slot_tabs: bool,
    pub hole_diameter: f64,
}

pub fn request(params: &Value) -> Result<Request, PlanError> {
    if !params.is_object() {
        return Err(field("params", "must be an object"));
    }
    let series = choice(params, "series", "2020", &["2020", "3030", "4040"])?;
    let (pitch, slot_w, default_hole) = match series.as_str() {
        "2020" => (20.0, 6.0, 5.5),
        "3030" => (30.0, 8.0, 6.6),
        "4040" => (40.0, 8.0, 8.5),
        _ => return Err(field("series", "must be 2020, 3030, or 4040")),
    };
    let leg_length = number(params, "leg_length", pitch + 8.0, (16.0, 80.0))?;
    let thickness = number(params, "thickness", 4.0, (2.5, 10.0))?;
    let gussets = boolean(params, "gussets", true)?;
    let slot_tabs = boolean(params, "slot_tabs", true)?;
    let hole_diameter = number(params, "hole_diameter", default_hole, (3.0, 12.0))?;

    if hole_diameter >= pitch - 6.0 {
        return Err(field("hole_diameter", "too large for bracket width"));
    }

    Ok(Request {
        series,
        pitch,
        slot_w,
        leg_length,
        thickness,
        gussets,
        slot_tabs,
        hole_diameter,
    })
}

pub fn steps(r: &Request, origin_x: f64) -> Vec<Step> {
    let w = r.pitch;
    let l = r.leg_length;
    let t = r.thickness;
    let mut out = Vec::new();

    // Horizontal leg along +X on Z = 0 .. t
    out.push(box_step(
        true,
        Some(BODY),
        [origin_x, 0.0, 0.0],
        [l, w, t],
        None,
    ));
    // Vertical leg along +Z on X = origin_x .. origin_x + t
    out.push(box_step(
        false,
        None,
        [origin_x, 0.0, t],
        [t, w, round(l - t)],
        Some("join"),
    ));

    // Side triangular stiffening gussets (extruded along +Y)
    if r.gussets {
        let gw = 3.0_f64.min(w * 0.2);
        for &y_pos in &[0.0, round(w - gw)] {
            out.push(Step {
                command: "sketch.create",
                params: json!({
                    "plane": {
                        "origin": [round(origin_x + t), y_pos, t],
                        "x_dir": [0.0, 0.0, 1.0],
                        "y_dir": [1.0, 0.0, 0.0],
                    }
                }),
                creates: false,
                uses_sketch: false,
            });
            let span = round(l - t - 1.5);
            out.push(Step {
                command: "sketch.line",
                params: json!({
                    "points": [[0.0, 0.0], [span, 0.0], [0.0, span]],
                    "closed": true
                }),
                creates: false,
                uses_sketch: true,
            });
            out.push(Step {
                command: "sketch.finish",
                params: json!({}),
                creates: false,
                uses_sketch: false,
            });
            out.push(Step {
                command: "solid.extrude",
                params: json!({
                    "sketch": null,
                    "distance": round(gw),
                    "operation": "join"
                }),
                creates: false,
                uses_sketch: true,
            });
        }
    }

    // Anti-rotation tabs on outer/extrusion-facing sides (-Z on horiz leg, -X on vert leg)
    if r.slot_tabs {
        let tw = round(r.slot_w - 0.3);
        let th = 2.0;
        let ty = round((w - tw) / 2.0);
        out.push(box_step(
            false,
            None,
            [round(origin_x + t + 3.0), ty, -th],
            [round(l - t - 6.0), tw, th],
            Some("join"),
        ));
        out.push(box_step(
            false,
            None,
            [round(origin_x - th), ty, round(t + 3.0)],
            [th, tw, round(l - t - 6.0)],
            Some("join"),
        ));
    }

    // Bolt holes on both legs
    let hx = round(origin_x + t + (l - t) * 0.55);
    let hy = round(w * 0.5);
    out.push(cylinder_step(
        [hx, hy, -3.0],
        r.hole_diameter,
        t + 6.0,
        None,
        "cut",
    ));
    let hz = round(t + (l - t) * 0.55);
    out.push(cylinder_step(
        [round(origin_x - 3.0), hy, hz],
        r.hole_diameter,
        t + 6.0,
        Some("X"),
        "cut",
    ));
    let _ = OVERRUN;

    out
}

pub fn reply(r: &Request, body: &str) -> Value {
    json!({
        "body": body,
        "series": r.series,
        "leg_length": r.leg_length,
        "notes": [
            "Print on its side (Y-axis vertical) for maximum strength across both legs and gussets.",
        ],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_corner_bracket() {
        let r = request(&json!({"series": "2020"})).unwrap();
        assert!(steps(&r, 0.0).len() >= 10);
        assert!(request(&json!({"series": "9999"})).is_err());
    }
}
