use serde_json::{Value, json};

use crate::common::{
    PlanError, Step, box_step, choice, cylinder_step, field, number, round, slot_dims_series,
};

const OVERRUN: f64 = 1.0;
pub const BODY: &str = "T-slot nut";

#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub series: String,
    pub thread: String,
    pub style: String,
    pub length: f64,
    pub clearance: f64,
    pub base_w: f64,
    pub base_h: f64,
    pub neck_w: f64,
    pub neck_h: f64,
    pub bore_d: f64,
    pub nut_af: f64,
    pub nut_h: f64,
}

pub fn request(params: &Value) -> Result<Request, PlanError> {
    if !params.is_object() {
        return Err(field("params", "must be an object"));
    }
    let series = choice(params, "series", "20", &["20", "30", "40", "10", "15"])?;
    let thread = choice(
        params,
        "thread",
        "M4",
        &["M3", "M4", "M5", "M6", "#10-32", "1/4-20"],
    )?;
    let style = choice(params, "style", "hex-nut", &["hex-nut", "heat-set"])?;
    let length = number(params, "length", 14.0, (8.0, 40.0))?;
    let clearance = number(params, "clearance", 0.15, (0.0, 0.6))?;

    let slot = slot_dims_series(&series).ok_or_else(|| field("series", "unknown series"))?;
    // The neck passes the slot opening with 0.4 mm to spare, the base fills the space under the lip.
    let (base_w, base_h, neck_w, neck_h) = (
        slot.nut_width - clearance,
        slot.nut_height,
        slot.opening - 0.4 - clearance,
        slot.lip,
    );

    let (bore_d, nut_af, nut_h, insert_d) = match thread.as_str() {
        "M3" => (3.4, 5.5, 2.4, 4.0),
        "M4" => (4.5, 7.0, 3.2, 5.6),
        "M5" => (5.5, 8.0, 4.0, 6.4),
        "M6" => (6.6, 10.0, 5.0, 8.0),
        "#10-32" => (5.1, 9.53, 3.3, 6.4),
        "1/4-20" => (6.7, 11.11, 5.6, 8.0),
        _ => return Err(field("thread", "unknown thread")),
    };

    if style == "heat-set" && insert_d + 1.4 > base_w {
        return Err(field("thread", "insert too large for this series"));
    }

    let actual_bore = if style == "heat-set" {
        insert_d
    } else {
        bore_d
    };
    Ok(Request {
        series,
        thread,
        style,
        length,
        clearance,
        base_w: round(base_w),
        base_h,
        neck_w: round(neck_w),
        neck_h,
        bore_d: actual_bore,
        nut_af,
        nut_h,
    })
}

pub fn steps(r: &Request, origin_x: f64) -> Vec<Step> {
    let mut out = Vec::new();
    let total_h = round(r.base_h + r.neck_h);

    // Wide base flange on Z = 0 .. base_h
    out.push(box_step(
        true,
        Some(BODY),
        [origin_x, 0.0, 0.0],
        [r.length, r.base_w, r.base_h],
        None,
    ));

    // Narrow neck on top (Z = base_h .. total_h)
    out.push(box_step(
        false,
        None,
        [origin_x, round((r.base_w - r.neck_w) / 2.0), r.base_h],
        [r.length, r.neck_w, r.neck_h],
        Some("join"),
    ));

    let cx = round(origin_x + r.length / 2.0);
    let cy = round(r.base_w / 2.0);

    // Central bore
    out.push(cylinder_step(
        [cx, cy, -OVERRUN],
        r.bore_d,
        total_h + 2.0 * OVERRUN,
        None,
        "cut",
    ));

    // Hex nut pocket on bottom (Z = 0)
    if r.style == "hex-nut" {
        let pocket_h = round((r.nut_h + 0.3).min(r.base_h));
        let af = round(r.nut_af + 2.0 * r.clearance);
        out.push(Step {
            command: "sketch.create",
            params: json!({
                "plane": {
                    "origin": [cx, cy, -0.2],
                    "x_dir": [1.0, 0.0, 0.0],
                    "y_dir": [0.0, 1.0, 0.0],
                }
            }),
            creates: false,
            uses_sketch: false,
        });
        out.push(Step {
            command: "sketch.polygon.circumscribed",
            params: json!({
                "center": [0.0, 0.0],
                "diameter": af,
                "sides": 6,
                "angle": 0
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
                "distance": round(pocket_h + 0.2),
                "operation": "cut"
            }),
            creates: false,
            uses_sketch: true,
        });
    }

    out
}

pub fn reply(r: &Request, body: &str) -> Value {
    json!({
        "body": body,
        "series": r.series,
        "thread": r.thread,
        "style": r.style,
        "notes": [
            "Print flat on Z = 0 with the neck pointing up (+Z).",
        ],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_t_nut() {
        let r = request(&json!({"series": "20", "thread": "M4"})).unwrap();
        assert_eq!(steps(&r, 0.0).len(), 7);
        let r2 = request(&json!({"series": "30", "thread": "M5", "style": "heat-set"})).unwrap();
        assert_eq!(steps(&r2, 0.0).len(), 3);
        let r3 = request(&json!({"series": "10", "thread": "#10-32"})).unwrap();
        assert_eq!(steps(&r3, 0.0).len(), 7);
        let r4 = request(&json!({"series": "15", "thread": "1/4-20"})).unwrap();
        assert_eq!(steps(&r4, 0.0).len(), 7);
    }
}
