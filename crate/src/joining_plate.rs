use serde_json::{Value, json};

use crate::common::{
    PlanError, Step, boolean, box_step, choice, countersink_step, cylinder_step, field, number,
    round, series as read_series, series_hole, series_tab_length, series_tab_width, slot_tab_step,
};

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

pub fn request(params: &Value) -> Result<Request, PlanError> {
    if !params.is_object() {
        return Err(field("params", "must be an object"));
    }
    let series = read_series(params)?;
    let shape = choice(
        params,
        "shape",
        "t-plate",
        &["straight", "l-plate", "t-plate"],
    )?;
    let thickness = number(params, "thickness", 5.0, (3.0, 10.0))?;
    let hd_in = number(params, "hole_diameter", 0.0, (0.0, 10.0))?;
    let hole_diameter = if hd_in <= 0.0 {
        series_hole(series)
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
            out.push(box_step(
                true,
                Some(BODY),
                [origin_x, 0.0, 0.0],
                [l, p, t],
                None,
            ));
            for i in 0..3 {
                holes.push([round(origin_x + (i as f64 + 0.5) * p), round(p / 2.0)]);
            }
        }
        "l-plate" => {
            let arm = round(p * 3.0);
            out.push(box_step(
                true,
                Some(BODY),
                [origin_x, 0.0, 0.0],
                [arm, p, t],
                None,
            ));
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
            out.push(box_step(
                true,
                Some(BODY),
                [origin_x, 0.0, 0.0],
                [cross, p, t],
                None,
            ));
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
        let tw = series_tab_width(r.series);
        let tab_len = series_tab_length(r.series);
        if let Some(&centre) = holes.first() {
            out.push(slot_tab_step(centre, t, tab_len, tw));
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
            out.push(countersink_step([hx, hy], r.hole_diameter, t));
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

    #[test]
    fn slot_tab_and_countersink_keep_their_shape() {
        let r =
            request(&json!({"series": "30", "shape": "straight", "countersink": true})).unwrap();
        assert_eq!(r.hole_diameter, 5.3);
        let s = steps(&r, 0.0);
        // box, tab, then hole + countersink for each of the 3 holes
        assert_eq!(s.len(), 8);
        assert_eq!(
            s[1].params,
            json!({"length": 10.0, "width": 7.6, "height": 1.8, "corner": [10.0, 11.2, 5.0], "operation": "join"})
        );
        assert_eq!(s[3].command, "solid.cone");
        assert_eq!(
            s[3].params,
            json!({"base": [15.0, 15.0, -0.1], "diameter": 8.9, "top_diameter": 5.3, "height": 2.35, "operation": "cut"})
        );
        let r40 = request(&json!({"series": "40"})).unwrap();
        assert_eq!(r40.hole_diameter, 6.4);
    }
}
