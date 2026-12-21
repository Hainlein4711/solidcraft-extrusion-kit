use serde_json::{Value, json};

use crate::common::{PlanError, Step, box_step, choice, field, number, round};

pub const BODY: &str = "Extrusion slot cover";

#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub series: u32,
    pub length: f64,
    pub style: String,
    pub clearance: f64,
}

pub fn slot_dims(series: u32) -> (f64, f64, f64) {
    // (slot_mouth_w, cap_top_w, leg_depth)
    match series {
        30 => (8.0, 11.5, 4.5),
        40 => (8.0, 13.5, 5.0),
        _ => (6.0, 9.5, 3.8),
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
    let length = number(params, "length", 100.0, (20.0, 250.0))?;
    let style = choice(params, "style", "flush", &["flush", "cable-arch"])?;
    let clearance = number(params, "clearance", 0.15, (0.0, 0.5))?;

    Ok(Request {
        series,
        length,
        style,
        clearance,
    })
}

pub fn steps(r: &Request, origin_x: f64) -> Vec<Step> {
    let (slot_w, cap_w, leg_d) = slot_dims(r.series);
    let len = r.length;
    let cap_t = 1.6;
    let mut out = Vec::new();

    if r.style == "cable-arch" {
        let arch_h = (slot_w * 0.65).clamp(4.0, 7.0);
        // Flat base strip with central raised arch channel
        out.push(box_step(
            true,
            Some(BODY),
            [origin_x, 0.0, 0.0],
            [len, cap_w, cap_t],
            None,
        ));
        out.push(box_step(
            false,
            None,
            [origin_x, round((cap_w - slot_w) / 2.0), cap_t],
            [len, slot_w, arch_h],
            Some("join"),
        ));
        out.push(box_step(
            false,
            None,
            [
                round(origin_x - 0.5),
                round((cap_w - (slot_w - 2.6)) / 2.0),
                0.0,
            ],
            [
                round(len + 1.0),
                round(slot_w - 2.6),
                round(cap_t + arch_h - 1.4),
            ],
            Some("cut"),
        ));
    } else {
        out.push(box_step(
            true,
            Some(BODY),
            [origin_x, 0.0, 0.0],
            [len, cap_w, cap_t],
            None,
        ));
    }

    // Two snap-in barb legs on +Z (print upside down on Z = 0 without supports)
    let leg_t = 1.1;
    let leg_span = round(slot_w - 2.0 * r.clearance);
    let y_left = round((cap_w - leg_span) / 2.0);
    let y_right = round(y_left + leg_span - leg_t);

    for ly in [y_left, y_right] {
        out.push(box_step(
            false,
            None,
            [origin_x, ly, cap_t],
            [len, leg_t, leg_d],
            Some("join"),
        ));
    }
    // Outward snap-lip barbs at tip of legs
    out.push(box_step(
        false,
        None,
        [origin_x, round(y_left - 0.45), round(cap_t + leg_d - 1.2)],
        [len, 0.55, 1.2],
        Some("join"),
    ));
    out.push(box_step(
        false,
        None,
        [
            origin_x,
            round(y_right + leg_t - 0.1),
            round(cap_t + leg_d - 1.2),
        ],
        [len, 0.55, 1.2],
        Some("join"),
    ));

    out
}

pub fn reply(r: &Request, body: &str) -> Value {
    json!({
        "body": body,
        "series": r.series,
        "length": r.length,
        "style": r.style,
        "notes": [
            "Print flat on Z = 0 (top cap down) without supports.",
        ],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_slot_cover() {
        for st in ["flush", "cable-arch"] {
            let r = request(&json!({"series": "20", "style": st})).unwrap();
            assert!(steps(&r, 0.0)[0].creates);
        }
    }
}
