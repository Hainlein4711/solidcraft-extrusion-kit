use serde_json::{Value, json};

use crate::common::{PlanError, Step, boolean, box_step, choice, cylinder_step, field, number, round};

const OVERRUN: f64 = 1.0;

pub const BODY: &str = "Extrusion joining plate";

#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub series: u32,
    pub shape: String,
    pub thickness: f64,
    pub hole_diameter: f64,
    pub slot_tabs: bool,
    pub countersink: bool,
}

fn default_hole(series: u32) -> f64 {
    match series {
        40 => 6.4,
        _ => 5.3,
    }
}

fn slot_tab_width(series: u32) -> f64 {
    match series {
        30 | 40 => 7.6,
        _ => 5.6,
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
    let shape = choice(params, "shape", "t-plate", &["straight", "l-plate", "t-plate"])?;
    let thickness = number(params, "thickness", 5.0, (3.0, 10.0))?;
    let hd_in = number(params, "hole_diameter", 0.0, (0.0, 10.0))?;
    let hole_diameter = if hd_in <= 0.0 {
        default_hole(series)
    } else {
        hd_in
    };
    let slot_tabs = boolean(params, "slot_tabs", true)?;
    let countersink = boolean(params, "countersink", false)?;

    Ok(Request {
        series,
        shape,
        thickness,
        hole_diameter,
        slot_tabs,
        countersink,
    })
}

pub fn steps(r: &Request, origin_x: f64) -> Vec<Step> {
    let p = r.series as f64;
    let t = r.thickness;
    let mut out = Vec::new();
    let mut holes: Vec<[f64; 2]> = Vec::new();

    match r.shape.as_str() {
        "straight" => {
            let l = round(p * 3.0);
            out.push(box_step(true, Some(BODY), [origin_x, 0.0, 0.0], [l, p, t], None));
            for i in 0..3 {
                holes.push([round(origin_x + (i as f64 + 0.5) * p), round(p / 2.0)]);
            }
        }
        "l-plate" => {
            let arm = round(p * 3.0);
            out.push(box_step(true, Some(BODY), [origin_x, 0.0, 0.0], [arm, p, t], None));
            out.push(box_step(
                false,
                None,
                [origin_x, p, 0.0],
                [p, round(arm - p), t],
                Some("join"),
            ));
            for i in 0..3 {
                holes.push([round(origin_x + (i as f64 + 0.5) * p), round(p / 2.0)]);
            }
            for i in 1..3 {
                holes.push([round(origin_x + p / 2.0), round((i as f64 + 0.5) * p)]);
            }
        }
        _ => {
            // t-plate: 3-pitch crossbar (3*p x p), 2-pitch stem (+Y)
            let cross = round(p * 3.0);
            out.push(box_step(true, Some(BODY), [origin_x, 0.0, 0.0], [cross, p, t], None));
            out.push(box_step(
                false,
                None,
                [round(origin_x + p), p, 0.0],
                [p, round(p * 2.0), t],
                Some("join"),
            ));
            for i in 0..3 {
                holes.push([round(origin_x + (i as f64 + 0.5) * p), round(p / 2.0)]);
            }
            for i in 1..3 {
                holes.push([round(origin_x + 1.5 * p), round((i as f64 + 0.5) * p)]);
            }
        }
    }

    // Optional anti-rotation slot tabs on top face (+Z)
    if r.slot_tabs {
        let tw = slot_tab_width(r.series);
        let tab_len = (p * 0.45).min(10.0);
        if let Some(&[hx, hy]) = holes.first() {
            out.push(box_step(
                false,
                None,
                [round(hx - tab_len / 2.0), round(hy - tw / 2.0), t],
                [tab_len, tw, 1.8],
                Some("join"),
            ));
        }
    }

    for [hx, hy] in holes {
        out.push(cylinder_step(
            [hx, hy, -OVERRUN],
            r.hole_diameter,
            round(t + 2.0 * OVERRUN),
            None,
            "cut",
        ));
        if r.countersink {
            out.push(Step {
                command: "solid.cone",
                params: json!({
                    "base": [hx, hy, -0.1],
                    "diameter": round(r.hole_diameter + 3.6),
                    "top_diameter": round(r.hole_diameter),
                    "height": round((t * 0.45).clamp(1.4, 3.0) + 0.1),
                    "operation": "cut",
                }),
                creates: false,
                uses_sketch: false,
            });
        }
    }

    out
}

pub fn reply(r: &Request, body: &str) -> Value {
    json!({
        "body": body,
        "series": r.series,
        "shape": r.shape,
        "notes": [
            "Joining plate prints flat on Z = 0 without supports.",
        ],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_joining_plate() {
        for sh in ["straight", "l-plate", "t-plate"] {
            let r = request(&json!({"series": "20", "shape": sh})).unwrap();
            assert!(steps(&r, 0.0)[0].creates);
        }
    }
}
