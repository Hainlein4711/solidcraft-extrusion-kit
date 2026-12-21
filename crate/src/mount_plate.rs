use serde_json::{Value, json};

use crate::common::{
    COUNTERBORE_DEPTH, HEAD_ALLOWANCE, PlanError, Step, boolean, box_step, choice, count,
    counterbore_step, countersink_step, cylinder_step, field, number, round, series as read_series,
    series_hole, series_tab_length, series_tab_width, slot_tab_step,
};
use crate::slot_cover::slot_dims;

const OVERRUN: f64 = 1.0;
/// Material kept between a hole (or its head recess) and the plate edge or another hole (mm).
const EDGE_WALL: f64 = 2.0;
/// Gap between a slot key's end and the screw hole beside it (mm).
const KEY_GAP: f64 = 1.0;
/// Material kept under a counterbore (mm).
const FLOOR: f64 = 1.6;
const MIN_KEY_WIDTH: f64 = 2.0;
const MIN_HOLE: f64 = 2.0;
/// Slack for comparisons of computed lengths, so a layout that fits exactly passes.
const EPS: f64 = 1e-9;

pub const HEADS: &[&str] = &["none", "counterbore", "countersink"];

pub const BODY: &str = "Extrusion mount plate";

#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub series: u32,
    pub length: f64,
    pub width: f64,
    pub thickness: f64,
    pub rows: u32,
    pub holes_per_row: u32,
    pub hole_pitch: f64,
    pub hole_diameter: f64,
    pub head: String,
    pub corner_radius: f64,
    pub slot_tabs: bool,
    pub tab_width: f64,
    pub device_pattern: bool,
    pub device_spacing_x: f64,
    pub device_spacing_y: f64,
    pub device_hole_diameter: f64,
}

impl Request {
    /// Diameter the screw needs at the plate face: the head recess, or the hole itself.
    fn head_diameter(&self) -> f64 {
        if self.head == "none" {
            self.hole_diameter
        } else {
            self.hole_diameter + HEAD_ALLOWANCE
        }
    }
}

pub fn request(params: &Value) -> Result<Request, PlanError> {
    if !params.is_object() {
        return Err(field("params", "must be an object"));
    }
    let series = read_series(params)?;
    let length = number(params, "length", 80.0, (20.0, 400.0))?;
    let width = number(params, "width", 40.0, (15.0, 400.0))?;
    let thickness = number(params, "thickness", 5.0, (3.0, 15.0))?;
    let rows = count(params, "rows", 2, (1, 6))?;
    let holes_per_row = count(params, "holes_per_row", 2, (1, 10))?;
    let hole_pitch = number(params, "hole_pitch", 40.0, (5.0, 400.0))?;
    let hd_in = number(params, "hole_diameter", 0.0, (0.0, 12.0))?;
    let head = choice(params, "head", "none", HEADS)?;
    let corner_radius = number(params, "corner_radius", 0.0, (0.0, 50.0))?;
    let slot_tabs = boolean(params, "slot_tabs", true)?;
    let tw_in = number(params, "tab_width", 0.0, (0.0, 12.0))?;
    let device_pattern = boolean(params, "device_pattern", false)?;
    let device_spacing_x = number(params, "device_spacing_x", 20.0, (5.0, 400.0))?;
    let device_spacing_y = number(params, "device_spacing_y", 20.0, (5.0, 400.0))?;
    let device_hole_diameter = number(params, "device_hole_diameter", 3.4, (2.0, 12.0))?;

    if hd_in > 0.0 && hd_in < MIN_HOLE {
        return Err(field(
            "hole_diameter",
            format!("must be 0 (auto) or at least {MIN_HOLE} mm"),
        ));
    }
    let hole_diameter = if hd_in <= 0.0 {
        series_hole(series)
    } else {
        hd_in
    };
    let tab_width = if tw_in <= 0.0 {
        series_tab_width(series)
    } else {
        tw_in
    };

    let r = Request {
        series,
        length,
        width,
        thickness,
        rows,
        holes_per_row,
        hole_pitch,
        hole_diameter,
        head,
        corner_radius,
        slot_tabs,
        tab_width,
        device_pattern,
        device_spacing_x,
        device_spacing_y,
        device_hole_diameter,
    };
    check_plate(&r)?;
    check_screw_holes(&r)?;
    if r.slot_tabs {
        check_keys(&r)?;
    }
    if r.device_pattern {
        check_device_holes(&r)?;
    }
    Ok(r)
}

fn check_plate(r: &Request) -> Result<(), PlanError> {
    let floor_t = COUNTERBORE_DEPTH + FLOOR;
    if r.head == "counterbore" && r.thickness < floor_t - EPS {
        return Err(field(
            "thickness",
            format!("must be at least {floor_t} mm for counterbored holes"),
        ));
    }
    let half = r.length.min(r.width) / 2.0;
    if r.corner_radius >= half {
        return Err(field(
            "corner_radius",
            format!(
                "must be less than half the plate's shorter side ({} mm)",
                round(half)
            ),
        ));
    }
    Ok(())
}

fn check_screw_holes(r: &Request) -> Result<(), PlanError> {
    let head_d = r.head_diameter();
    let reach = head_d / 2.0 + EDGE_WALL;
    if r.holes_per_row >= 2 && r.hole_pitch < head_d + EDGE_WALL - EPS {
        return Err(field(
            "hole_pitch",
            format!(
                "must be at least {} mm so neighbouring holes keep {EDGE_WALL} mm of material",
                round(head_d + EDGE_WALL)
            ),
        ));
    }
    let need_w = f64::from(r.rows - 1) * f64::from(r.series) + 2.0 * reach;
    if r.width < need_w - EPS {
        return Err(field(
            "width",
            format!(
                "too narrow for {} rows on the {}-series grid: needs at least {} mm",
                r.rows,
                r.series,
                round(need_w)
            ),
        ));
    }
    let need_l = f64::from(r.holes_per_row - 1) * r.hole_pitch + 2.0 * reach;
    if r.length < need_l - EPS {
        return Err(field(
            "length",
            format!(
                "too short for {} holes at {} mm pitch: needs at least {} mm",
                r.holes_per_row,
                r.hole_pitch,
                round(need_l)
            ),
        ));
    }
    if screw_holes(r)
        .iter()
        .any(|&p| outline_clearance(r, p) < reach - EPS)
    {
        return Err(field(
            "corner_radius",
            format!(
                "too large: the rounded corners leave less than {EDGE_WALL} mm of material around the screw holes"
            ),
        ));
    }
    Ok(())
}

fn check_keys(r: &Request) -> Result<(), PlanError> {
    let opening = slot_dims(r.series).0;
    if r.tab_width >= opening || r.tab_width < MIN_KEY_WIDTH {
        return Err(field(
            "tab_width",
            format!(
                "must be at least {MIN_KEY_WIDTH} mm and less than the {opening} mm slot opening of the {}-series",
                r.series
            ),
        ));
    }
    let key_len = series_tab_length(r.series);
    let need_pitch = key_len + r.hole_diameter + 2.0 * KEY_GAP;
    if r.holes_per_row >= 2 && r.hole_pitch < need_pitch - EPS {
        return Err(field(
            "hole_pitch",
            format!(
                "too short for slot keys between the holes: needs at least {} mm, or turn slot_tabs off",
                round(need_pitch)
            ),
        ));
    }
    // The outline is convex, so a key whose four corners are inside lies inside.
    let fits = key_rects(r).iter().all(|k| {
        [[k[0], k[1]], [k[2], k[1]], [k[0], k[3]], [k[2], k[3]]]
            .iter()
            .all(|&c| outline_clearance(r, c) >= -EPS)
    });
    if !fits {
        return Err(field(
            "slot_tabs",
            "the slot keys do not fit on the plate: make it longer or turn slot_tabs off",
        ));
    }
    Ok(())
}

fn check_device_holes(r: &Request) -> Result<(), PlanError> {
    let d = r.device_hole_diameter;
    let reach = d / 2.0 + EDGE_WALL;
    for (key, spacing, side) in [
        ("device_spacing_x", r.device_spacing_x, r.length),
        ("device_spacing_y", r.device_spacing_y, r.width),
    ] {
        if spacing < d + EDGE_WALL - EPS {
            return Err(field(
                key,
                format!(
                    "must be at least {} mm so the device holes keep {EDGE_WALL} mm of material between them",
                    round(d + EDGE_WALL)
                ),
            ));
        }
        let most = side - 2.0 * reach;
        if spacing > most + EPS {
            return Err(field(
                key,
                format!(
                    "too large for the plate: at most {} mm keeps {EDGE_WALL} mm of material to the edge",
                    round(most)
                ),
            ));
        }
    }
    let holes = device_holes(r);
    if holes.iter().any(|&p| outline_clearance(r, p) < reach - EPS) {
        return Err(field(
            "corner_radius",
            format!(
                "too large: the rounded corners leave less than {EDGE_WALL} mm of material around the device holes"
            ),
        ));
    }
    let screw_reach = r.head_diameter() / 2.0 + d / 2.0 + EDGE_WALL;
    let screws = screw_holes(r);
    if holes
        .iter()
        .any(|&p| screws.iter().any(|&s| distance(p, s) < screw_reach - EPS))
    {
        return Err(field(
            "device_pattern",
            format!(
                "the device holes come closer than {EDGE_WALL} mm to the screw holes: change device_spacing_x or device_spacing_y"
            ),
        ));
    }
    let keys = key_rects(r);
    if holes
        .iter()
        .any(|&p| keys.iter().any(|k| rect_distance(*k, p) < reach - EPS))
    {
        return Err(field(
            "device_pattern",
            format!(
                "the device holes come closer than {EDGE_WALL} mm to the slot keys: change device_spacing_x or device_spacing_y, or turn slot_tabs off"
            ),
        ));
    }
    Ok(())
}

/// Offset of item `i` of `n` centred on 0 at `pitch`.
fn centred(i: u32, n: u32, pitch: f64) -> f64 {
    (f64::from(i) - f64::from(n.saturating_sub(1)) / 2.0) * pitch
}

/// Slot centre lines across the plate (Y), one per extrusion row, on the series pitch.
fn row_lines(r: &Request) -> Vec<f64> {
    (0..r.rows)
        .map(|i| round(r.width / 2.0 + centred(i, r.rows, f64::from(r.series))))
        .collect()
}

/// Screw hole centres in plate coordinates: one hole line per slot centre line.
fn screw_holes(r: &Request) -> Vec<[f64; 2]> {
    let mut out = Vec::new();
    for y in row_lines(r) {
        for j in 0..r.holes_per_row {
            out.push([
                round(r.length / 2.0 + centred(j, r.holes_per_row, r.hole_pitch)),
                y,
            ]);
        }
    }
    out
}

/// Slot key centres in plate coordinates: between neighbouring holes, or beside a single hole.
fn key_centres(r: &Request) -> Vec<[f64; 2]> {
    if !r.slot_tabs {
        return Vec::new();
    }
    let n = r.holes_per_row;
    let xs: Vec<f64> = if n >= 2 {
        (0..n - 1)
            .map(|j| r.length / 2.0 + centred(j, n, r.hole_pitch) + r.hole_pitch / 2.0)
            .collect()
    } else {
        let off = r.hole_diameter / 2.0 + KEY_GAP + series_tab_length(r.series) / 2.0;
        vec![r.length / 2.0 - off, r.length / 2.0 + off]
    };
    let mut out = Vec::new();
    for y in row_lines(r) {
        for &x in &xs {
            out.push([round(x), y]);
        }
    }
    out
}

/// Key footprints as [min_x, min_y, max_x, max_y] in plate coordinates.
fn key_rects(r: &Request) -> Vec<[f64; 4]> {
    let hl = series_tab_length(r.series) / 2.0;
    let hw = r.tab_width / 2.0;
    key_centres(r)
        .into_iter()
        .map(|[x, y]| [x - hl, y - hw, x + hl, y + hw])
        .collect()
}

/// Device hole centres in plate coordinates: a rectangle centred on the plate.
fn device_holes(r: &Request) -> Vec<[f64; 2]> {
    if !r.device_pattern {
        return Vec::new();
    }
    let (cx, cy) = (r.length / 2.0, r.width / 2.0);
    let (hx, hy) = (r.device_spacing_x / 2.0, r.device_spacing_y / 2.0);
    vec![
        [round(cx - hx), round(cy - hy)],
        [round(cx + hx), round(cy - hy)],
        [round(cx - hx), round(cy + hy)],
        [round(cx + hx), round(cy + hy)],
    ]
}

/// Distance from a point to the plate's outline with its rounded corners: positive inside.
fn outline_clearance(r: &Request, p: [f64; 2]) -> f64 {
    let rc = r.corner_radius;
    let dx = (p[0] - r.length / 2.0).abs() - (r.length / 2.0 - rc);
    let dy = (p[1] - r.width / 2.0).abs() - (r.width / 2.0 - rc);
    let outside = dx.max(0.0).hypot(dy.max(0.0));
    let inside = dx.max(dy).min(0.0);
    rc - outside - inside
}

fn distance(a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

fn rect_distance(k: [f64; 4], p: [f64; 2]) -> f64 {
    let dx = (k[0] - p[0]).max(p[0] - k[2]).max(0.0);
    let dy = (k[1] - p[1]).max(p[1] - k[3]).max(0.0);
    dx.hypot(dy)
}

pub fn steps(r: &Request, origin_x: f64) -> Vec<Step> {
    let (l, w, t) = (r.length, r.width, r.thickness);
    let at = |p: [f64; 2]| [round(origin_x + p[0]), p[1]];
    let mut out = Vec::new();

    // Plate on Z = 0 .. t; the screw heads sit on Z = 0, the extrusion against Z = t.
    out.push(box_step(
        true,
        Some(BODY),
        [origin_x, 0.0, 0.0],
        [l, w, t],
        None,
    ));

    if r.corner_radius > 0.0 {
        let z = round(t / 2.0);
        let (x0, x1) = (origin_x, round(origin_x + l));
        out.push(Step {
            command: "solid.fillet",
            params: json!({
                "edges": [[x0, 0.0, z], [x1, 0.0, z], [x1, w, z], [x0, w, z]],
                "radius": round(r.corner_radius),
                "tangent_chain": false,
            }),
            creates: false,
            uses_sketch: false,
        });
    }

    // Slot alignment keys on the extrusion face (+Z), registering in the slot.
    let key_len = series_tab_length(r.series);
    for c in key_centres(r) {
        out.push(slot_tab_step(at(c), t, key_len, r.tab_width));
    }

    for c in screw_holes(r) {
        let [x, y] = at(c);
        out.push(cylinder_step(
            [x, y, -OVERRUN],
            r.hole_diameter,
            round(t + 2.0 * OVERRUN),
            None,
            "cut",
        ));
        match r.head.as_str() {
            "counterbore" => out.push(counterbore_step([x, y], r.hole_diameter)),
            "countersink" => out.push(countersink_step([x, y], r.hole_diameter, t)),
            _ => {}
        }
    }

    for c in device_holes(r) {
        let [x, y] = at(c);
        out.push(cylinder_step(
            [x, y, -OVERRUN],
            r.device_hole_diameter,
            round(t + 2.0 * OVERRUN),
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
        "plate": [r.length, r.width, r.thickness],
        "rows": r.rows,
        "screw_holes": screw_holes(r).len(),
        "hole_diameter": round(r.hole_diameter),
        "head": r.head,
        "slot_keys": key_centres(r).len(),
        "device_holes": device_holes(r).len(),
        "notes": [
            "Print flat on Z = 0 without supports, slot keys up: the key face (+Z) sits against the extrusion and the screw heads go on the Z = 0 face.",
        ],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan(params: Value) -> Vec<Step> {
        let r = request(&params).unwrap();
        steps(&r, 0.0)
    }

    fn cuts<'a>(s: &'a [Step], command: &str) -> Vec<&'a Step> {
        s.iter()
            .filter(|st| st.command == command && st.params["operation"] == "cut")
            .collect()
    }

    fn joins(s: &[Step]) -> Vec<&Step> {
        s.iter()
            .filter(|st| st.command == "solid.box" && st.params["operation"] == "join")
            .collect()
    }

    fn holes_of(s: &[Step], diameter: f64) -> Vec<[f64; 2]> {
        cuts(s, "solid.cylinder")
            .into_iter()
            .filter(|st| st.params["diameter"] == json!(diameter))
            .map(|st| {
                [
                    st.params["base"][0].as_f64().unwrap(),
                    st.params["base"][1].as_f64().unwrap(),
                ]
            })
            .collect()
    }

    fn field_of(params: Value) -> &'static str {
        match request(&params) {
            Err(PlanError::Field { field, .. }) => field,
            Ok(_) => "ok",
        }
    }

    #[test]
    fn defaults_build_a_two_row_plate_on_the_20_grid() {
        let s = plan(json!({}));
        assert!(s[0].creates);
        assert_eq!(s[0].command, "solid.box");
        assert_eq!(s[0].params["body_name"], BODY);
        assert_eq!(s[0].params["corner"], json!([0.0, 0.0, 0.0]));
        assert_eq!(
            [
                &s[0].params["length"],
                &s[0].params["width"],
                &s[0].params["height"]
            ],
            [&json!(80.0), &json!(40.0), &json!(5.0)]
        );
        // One hole line per slot centre line (Y = 10, 30), 40 mm pitch along the slot.
        assert_eq!(
            holes_of(&s, 5.3),
            vec![[20.0, 10.0], [60.0, 10.0], [20.0, 30.0], [60.0, 30.0]]
        );
        for st in cuts(&s, "solid.cylinder") {
            assert_eq!(st.params["base"][2], json!(-1.0));
            assert_eq!(st.params["height"], json!(7.0));
        }
        // One slot key per row, between the two holes, on the extrusion face (Z = 5).
        let keys = joins(&s);
        assert_eq!(keys.len(), 2);
        assert_eq!(
            keys[0].params,
            json!({"length": 9.0, "width": 5.6, "height": 1.8, "corner": [35.5, 7.2, 5.0], "operation": "join"})
        );
        assert_eq!(keys[1].params["corner"], json!([35.5, 27.2, 5.0]));
        assert!(
            s.iter()
                .all(|st| st.command != "solid.fillet" && st.command != "solid.cone")
        );
    }

    #[test]
    fn holes_follow_the_series_grid_and_screw_size() {
        let s = plan(
            json!({"series": "40", "rows": 2, "width": 100.0, "length": 120.0,
            "holes_per_row": 3, "hole_pitch": 40.0, "slot_tabs": false}),
        );
        assert_eq!(
            holes_of(&s, 6.4),
            vec![
                [20.0, 30.0],
                [60.0, 30.0],
                [100.0, 30.0],
                [20.0, 70.0],
                [60.0, 70.0],
                [100.0, 70.0],
            ]
        );
        assert!(joins(&s).is_empty());
        let s30 = plan(
            json!({"series": "30", "rows": 1, "width": 30.0, "holes_per_row": 1, "slot_tabs": false}),
        );
        assert_eq!(holes_of(&s30, 5.3), vec![[40.0, 15.0]]);
        let custom = plan(json!({"hole_diameter": 4.5, "slot_tabs": false}));
        assert_eq!(holes_of(&custom, 4.5).len(), 4);
    }

    #[test]
    fn head_recess_is_a_counterbore_or_a_countersink() {
        let cb = plan(json!({"head": "counterbore"}));
        let bores = holes_of(&cb, 8.9);
        assert_eq!(bores.len(), 4);
        assert!(
            cuts(&cb, "solid.cylinder")
                .iter()
                .filter(|st| st.params["diameter"] == json!(8.9))
                .all(|st| st.params["height"] == json!(3.4) && st.params["base"][2] == json!(-1.0))
        );
        let cs = plan(json!({"head": "countersink"}));
        let cones = cuts(&cs, "solid.cone");
        assert_eq!(cones.len(), 4);
        assert_eq!(
            cones[0].params,
            json!({"base": [20.0, 10.0, -0.1], "diameter": 8.9, "top_diameter": 5.3, "height": 2.35, "operation": "cut"})
        );
        assert!(cuts(&cs, "solid.cylinder").len() == 4);
    }

    #[test]
    fn corner_radius_rounds_the_four_vertical_edges() {
        let s = plan(json!({"corner_radius": 5.0}));
        assert_eq!(s[1].command, "solid.fillet");
        assert_eq!(
            s[1].params,
            json!({
                "edges": [[0.0, 0.0, 2.5], [80.0, 0.0, 2.5], [80.0, 40.0, 2.5], [0.0, 40.0, 2.5]],
                "radius": 5.0,
                "tangent_chain": false
            })
        );
        assert_eq!(
            s.iter().filter(|st| st.command == "solid.fillet").count(),
            1
        );
    }

    #[test]
    fn device_pattern_is_centred_on_the_plate() {
        let s = plan(json!({"device_pattern": true, "device_spacing_x": 20.0,
            "device_spacing_y": 20.0, "device_hole_diameter": 3.4}));
        assert_eq!(
            holes_of(&s, 3.4),
            vec![[30.0, 10.0], [50.0, 10.0], [30.0, 30.0], [50.0, 30.0]]
        );
        assert!(holes_of(&plan(json!({})), 3.4).is_empty());
    }

    #[test]
    fn a_single_hole_per_row_gets_a_key_on_each_side() {
        let s = plan(json!({"holes_per_row": 1, "rows": 1, "width": 20.0, "length": 50.0}));
        assert_eq!(holes_of(&s, 5.3), vec![[25.0, 10.0]]);
        let keys = joins(&s);
        assert_eq!(keys.len(), 2);
        // Hole radius 2.65 + 1 mm gap + half the 9 mm key = 8.15 mm from the hole centre.
        assert_eq!(keys[0].params["corner"], json!([12.35, 7.2, 5.0]));
        assert_eq!(keys[1].params["corner"], json!([28.65, 7.2, 5.0]));
    }

    #[test]
    fn every_feature_follows_the_origin() {
        let r = request(&json!({"corner_radius": 4.0, "device_pattern": true})).unwrap();
        let s = steps(&r, 100.0);
        assert_eq!(s[0].params["corner"], json!([100.0, 0.0, 0.0]));
        assert_eq!(s[1].params["edges"][0], json!([100.0, 0.0, 2.5]));
        assert_eq!(holes_of(&s, 5.3)[0], [120.0, 10.0]);
        assert_eq!(joins(&s)[0].params["corner"][0], json!(135.5));
        assert_eq!(holes_of(&s, 3.4)[0], [130.0, 10.0]);
    }

    #[test]
    fn layout_errors_name_the_field_to_change() {
        // Two 20-series rows are 20 mm apart: a 20 mm wide plate puts holes on its edges.
        assert_eq!(field_of(json!({"width": 20.0})), "width");
        assert_eq!(field_of(json!({"length": 40.0})), "length");
        assert_eq!(
            field_of(json!({"hole_pitch": 6.0, "slot_tabs": false})),
            "hole_pitch"
        );
        // Keys between holes need room: 9 mm key + hole + 1 mm gaps.
        assert_eq!(field_of(json!({"hole_pitch": 15.0})), "hole_pitch");
        assert_eq!(field_of(json!({"corner_radius": 20.0})), "corner_radius");
        // Less than half the side, but the round cuts into a countersink's 2 mm of material.
        let corner =
            |r: f64| field_of(json!({"length": 60.0, "head": "countersink", "corner_radius": r}));
        assert_eq!(corner(19.0), "corner_radius");
        assert_eq!(corner(15.0), "ok");
        assert_eq!(
            field_of(json!({"head": "counterbore", "thickness": 3.5})),
            "thickness"
        );
        assert_eq!(
            field_of(json!({"head": "counterbore", "thickness": 4.0})),
            "ok"
        );
        assert_eq!(field_of(json!({"rows": 2.5})), "rows");
        assert_eq!(field_of(json!({"rows": 0})), "rows");
        assert_eq!(field_of(json!({"holes_per_row": 99})), "holes_per_row");
        assert_eq!(field_of(json!({"series": "2020"})), "series");
        assert_eq!(field_of(json!({"head": "hex"})), "head");
    }

    #[test]
    fn slot_keys_must_fit_the_slot_and_the_plate() {
        // The 20-series slot opening is 6 mm.
        assert_eq!(field_of(json!({"tab_width": 6.0})), "tab_width");
        assert_eq!(field_of(json!({"tab_width": 1.0})), "tab_width");
        assert_eq!(field_of(json!({"tab_width": 5.0})), "ok");
        assert_eq!(
            field_of(json!({"series": "30", "tab_width": 7.9, "width": 60.0})),
            "ok"
        );
        assert_eq!(
            field_of(json!({"tab_width": 6.0, "slot_tabs": false})),
            "ok"
        );
        // A single hole on a short plate leaves no room for a key beside it.
        assert_eq!(
            field_of(json!({"holes_per_row": 1, "rows": 1, "width": 20.0, "length": 20.0})),
            "slot_tabs"
        );
        assert_eq!(
            field_of(
                json!({"holes_per_row": 1, "rows": 1, "width": 20.0, "length": 20.0, "slot_tabs": false})
            ),
            "ok"
        );
        let r = request(&json!({"tab_width": 5.0})).unwrap();
        assert_eq!(joins(&steps(&r, 0.0))[0].params["width"], json!(5.0));
    }

    #[test]
    fn device_holes_keep_clear_of_screws_keys_and_edges() {
        let on = |extra: Value| {
            let mut p = json!({"device_pattern": true});
            if let (Some(p), Some(e)) = (p.as_object_mut(), extra.as_object()) {
                p.extend(e.clone());
            }
            field_of(p)
        };
        assert_eq!(on(json!({})), "ok");
        // X = 40 +- 20 lands on the extrusion screw holes at X = 20 and 60.
        assert_eq!(on(json!({"device_spacing_x": 40.0})), "device_pattern");
        // X = 40 +- 4 cuts into the slot keys at X = 35.5 .. 44.5.
        assert_eq!(
            on(json!({"device_spacing_x": 8.0, "device_spacing_y": 20.0})),
            "device_pattern"
        );
        assert_eq!(
            on(json!({"device_spacing_x": 8.0, "device_spacing_y": 20.0, "slot_tabs": false})),
            "ok"
        );
        assert_eq!(on(json!({"device_spacing_x": 78.0})), "device_spacing_x");
        assert_eq!(on(json!({"device_spacing_y": 38.0})), "device_spacing_y");
        assert_eq!(
            on(json!({"device_spacing_x": 5.0, "device_hole_diameter": 4.0})),
            "device_spacing_x"
        );
        // Off without the toggle: the same numbers are not checked.
        assert_eq!(field_of(json!({"device_spacing_x": 40.0})), "ok");
    }

    #[test]
    fn reply_reports_the_layout() {
        let r = request(&json!({"head": "countersink", "device_pattern": true})).unwrap();
        let v = reply(&r, "Body1");
        assert_eq!(v["body"], "Body1");
        assert_eq!(v["series"], 20);
        assert_eq!(v["plate"], json!([80.0, 40.0, 5.0]));
        assert_eq!(v["rows"], 2);
        assert_eq!(v["screw_holes"], 4);
        assert_eq!(v["hole_diameter"], 5.3);
        assert_eq!(v["head"], "countersink");
        assert_eq!(v["slot_keys"], 2);
        assert_eq!(v["device_holes"], 4);
    }

    #[test]
    fn hostile_params_never_panic() {
        let keys = [
            "series",
            "length",
            "width",
            "thickness",
            "rows",
            "holes_per_row",
            "hole_pitch",
            "hole_diameter",
            "head",
            "corner_radius",
            "slot_tabs",
            "tab_width",
            "device_pattern",
            "device_spacing_x",
            "device_spacing_y",
            "device_hole_diameter",
        ];
        let values = [
            json!(null),
            json!(true),
            json!(-1),
            json!(0),
            json!(0.5),
            json!(1e308),
            json!(-1e308),
            json!(u64::MAX),
            json!(i64::MIN),
            json!(""),
            json!("20"),
            json!("40"),
            json!("NaN"),
            json!([1, 2]),
            json!({"a": 1}),
            json!(3.0),
            json!(400.0),
            json!(12.0),
        ];
        for key in keys {
            for v in &values {
                for device in [false, true] {
                    let mut p = json!({"device_pattern": device});
                    p[key] = v.clone();
                    if let Ok(r) = request(&p) {
                        let s = steps(&r, 0.0);
                        assert!(!s.is_empty());
                        let _ = reply(&r, BODY);
                    }
                }
            }
        }
        for p in [json!(null), json!([]), json!("x"), json!(1)] {
            assert!(request(&p).is_err());
        }
        // The largest grid stays a valid, bounded plan.
        let big = request(
            &json!({"rows": 6, "holes_per_row": 10, "width": 400.0, "length": 400.0,
            "hole_pitch": 38.0, "series": "40", "head": "counterbore", "device_pattern": true}),
        )
        .unwrap();
        assert!(steps(&big, 0.0).len() < 200);
    }
}
