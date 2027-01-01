//! Extrusion Frame: aluminium-extrusion frame members along picked sketch lines, and a cut list.
//!
//! The plugin draws a simplified extrusion section into a sketch of its own and hands it to the
//! host's Frame Member (`frame.member`) with the picked lines, so the host lays the members, cuts
//! the corners (butt or mitre) and keeps the frame editable. The section is simplified for design
//! and cut lists (outline, four slot openings with their cavities per cell, centre bores), not a
//! vendor-exact section. The cut list is read back from the bodies the host made.

use serde_json::{Value, json};

use crate::common::{
    PlanError, SlotDims, boolean, choice, field, number, round, slot_dims, slot_dims_series,
};

pub const PROFILES: &[&str] = &["2020", "2040", "3030", "4040", "1010", "1515"];
pub const SLOTS: &[&str] = &["t-slot", "v-slot"];
pub const CORNERS: &[&str] = &["butt", "mitre"];

/// The most lines one Frame Member takes (the host's limit).
pub const MAX_LINES: usize = 1000;
/// Points closer than this (mm) are the same joint, as the host's corners are.
const JOINT_TOL: f64 = 0.001;
/// Material kept between a slot cavity and its neighbour or the bore (mm).
const WEB: f64 = 1.2;
/// Extra width of a slot cavity over the nominal T-nut base (mm).
const CAVITY_CLEARANCE: f64 = 0.5;

/// A simplified extrusion section: `nx` × `ny` square cells of `pitch`, centred on the origin.
#[derive(Debug, Clone, PartialEq)]
pub struct Section {
    pub pitch: f64,
    pub nx: usize,
    pub ny: usize,
    pub bore: f64,
    pub slot: SlotDims,
}

impl Section {
    pub fn width(&self) -> f64 {
        self.pitch * self.nx as f64
    }
    pub fn height(&self) -> f64 {
        self.pitch * self.ny as f64
    }
}

/// The section of a profile name. 2040 stands upright: 20 mm wide (x), 40 mm tall (y).
/// `4040` with `v_slot == true` uses the 2×2 double-track V-slot section (20 mm pitch, slot 6).
pub fn section_for(name: &str, v_slot: bool) -> Result<Section, PlanError> {
    let (pitch, nx, ny, bore, slot) = match name {
        "2020" => (20.0, 1, 1, 4.2, slot_dims(20)),
        "2040" => (20.0, 1, 2, 4.2, slot_dims(20)),
        "3030" => (30.0, 1, 1, 6.8, slot_dims(30)),
        "4040" if v_slot => (20.0, 2, 2, 4.2, slot_dims(20)),
        "4040" => (40.0, 1, 1, 8.5, slot_dims(40)),
        "1010" => (25.4, 1, 1, 5.2, slot_dims_series("10").unwrap_or_else(|| slot_dims(20))),
        "1515" => (38.1, 1, 1, 6.8, slot_dims_series("15").unwrap_or_else(|| slot_dims(30))),
        _ => {
            return Err(field(
                "profile",
                "must be one of: 2020, 2040, 3030, 4040, 1010, 1515",
            ));
        }
    };
    Ok(Section {
        pitch,
        nx,
        ny,
        bore,
        slot,
    })
}

#[cfg(test)]
pub fn section(name: &str) -> Result<Section, PlanError> {
    section_for(name, false)
}

/// One slot in its own frame: `a` across the slot from its centre line, `d` into the profile
/// from the face. In order of travel along the face (from −a to +a).
pub fn slot_points(slot: &SlotDims, pitch: f64, v_slot: bool) -> Vec<[f64; 2]> {
    let half = pitch / 2.0;
    let s = slot.opening / 2.0;
    let lip = slot.lip;
    let cw = (slot.nut_width + CAVITY_CLEARANCE) / 2.0;
    // A straight part under the lip as tall as the T-nut base, where it leaves a web to the
    // neighbouring slot's cavity; then 45° down to a floor as wide as the opening.
    let straight = slot.nut_height.min(half - lip - cw - WEB).max(0.0);
    let floor = lip + straight + (cw - s);
    let mouth = if v_slot { s + lip } else { s };
    let mut left = vec![[-mouth, 0.0], [-s, lip], [-cw, lip]];
    if straight > 0.0 {
        left.push([-cw, lip + straight]);
    }
    left.push([-s, floor]);
    let right: Vec<[f64; 2]> = left.iter().rev().map(|p| [-p[0], p[1]]).collect();
    left.extend(right);
    // A T-slot's opening walls are square to the face: drop the duplicate lip corner.
    if !v_slot {
        left.dedup_by(|a, b| (a[0] - b[0]).abs() < 1e-12 && (a[1] - b[1]).abs() < 1e-12);
    }
    left.into_iter()
        .map(|p| [round(p[0]), round(p[1])])
        .collect()
}

/// A face of the section: its start corner, direction of travel, inward normal and cell count.
type Face = ([f64; 2], [f64; 2], [f64; 2], usize);

/// The closed outline of the section, counter-clockwise, with every slot.
pub fn outline(sec: &Section, v_slot: bool) -> Vec<[f64; 2]> {
    let (w, h, p) = (sec.width(), sec.height(), sec.pitch);
    let slot = slot_points(&sec.slot, p, v_slot);
    // Each face: its start corner, its direction of travel, its inward normal, its cells.
    let faces: [Face; 4] = [
        ([-w / 2.0, -h / 2.0], [1.0, 0.0], [0.0, 1.0], sec.nx),
        ([w / 2.0, -h / 2.0], [0.0, 1.0], [-1.0, 0.0], sec.ny),
        ([w / 2.0, h / 2.0], [-1.0, 0.0], [0.0, -1.0], sec.nx),
        ([-w / 2.0, h / 2.0], [0.0, -1.0], [1.0, 0.0], sec.ny),
    ];
    let mut out = Vec::new();
    for (corner, t, n, cells) in faces {
        out.push([round(corner[0]), round(corner[1])]);
        for i in 0..cells {
            let along = (i as f64 + 0.5) * p;
            let c = [corner[0] + t[0] * along, corner[1] + t[1] * along];
            for q in &slot {
                out.push([
                    round(c[0] + t[0] * q[0] + n[0] * q[1]),
                    round(c[1] + t[1] * q[0] + n[1] * q[1]),
                ]);
            }
        }
    }
    out
}

/// The centre bore of each cell.
pub fn bores(sec: &Section) -> Vec<[f64; 2]> {
    let mut out = Vec::new();
    for ix in 0..sec.nx {
        for iy in 0..sec.ny {
            out.push([
                round((ix as f64 + 0.5) * sec.pitch - sec.width() / 2.0),
                round((iy as f64 + 0.5) * sec.pitch - sec.height() / 2.0),
            ]);
        }
    }
    out
}

/// The section's area (mm²): the outline less the bores.
pub fn area(sec: &Section, v_slot: bool) -> f64 {
    let pts = outline(sec, v_slot);
    let mut twice = 0.0;
    for (i, a) in pts.iter().enumerate() {
        if let Some(b) = pts.get((i + 1) % pts.len()) {
            twice += a[0] * b[1] - b[0] * a[1];
        }
    }
    let r = sec.bore / 2.0;
    twice.abs() / 2.0 - bores(sec).len() as f64 * std::f64::consts::PI * r * r
}

/// A picked sketch curve: its sketch (as the selection gives it) and its curve id.
#[derive(Debug, Clone, PartialEq)]
pub struct Pick {
    pub sketch: Value,
    pub id: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub profile: String,
    pub section: Section,
    pub v_slot: bool,
    pub corner: String,
    pub cut_allowance: f64,
    pub cut_list: bool,
    pub add_drawing: bool,
    pub units: String,
    pub picks: Vec<Pick>,
}

impl Request {
    /// What the members are named after: `2020 T-slot`.
    pub fn body_name(&self) -> String {
        format!(
            "{} {}",
            self.profile,
            if self.v_slot { "V-slot" } else { "T-slot" }
        )
    }
}

fn pick(v: &Value) -> Result<Pick, PlanError> {
    let kind = v.get("type").and_then(Value::as_str).unwrap_or("");
    if !matches!(kind, "external_sketch_curve" | "sketch_curve") {
        return Err(field(
            "lines",
            "pick straight sketch lines (model edges, faces and bodies are not frame lines)",
        ));
    }
    let sketch = match v.get("sketch") {
        Some(Value::Number(n)) => Value::Number(n.clone()),
        Some(Value::String(s)) if !s.trim().is_empty() => Value::String(s.clone()),
        _ => return Err(field("lines", "each picked line must name its sketch")),
    };
    let id = v
        .get("id")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| field("lines", "each picked line must have a curve id"))?;
    Ok(Pick {
        sketch,
        id: id.to_string(),
    })
}

pub fn request(params: &Value) -> Result<Request, PlanError> {
    if !params.is_object() {
        return Err(field("params", "must be an object"));
    }
    let profile = choice(params, "profile", "2020", PROFILES)?;
    let v_slot = choice(params, "slot_type", "t-slot", SLOTS)? == "v-slot";
    let section = section_for(&profile, v_slot)?;
    let corner = choice(params, "corner", "butt", CORNERS)?;
    let cut_allowance = number(params, "cut_allowance", 0.0, (0.0, 20.0))?;
    let cut_list = boolean(params, "cut_list", true)?;
    let add_drawing = boolean(params, "add_drawing", false)?;
    let units = choice(params, "units", "mm", &["mm", "in"])?;
    let picks = match params.get("lines") {
        None | Some(Value::Null) => return Err(field("lines", "pick the sketch lines to frame")),
        Some(Value::Array(a)) if a.is_empty() => {
            return Err(field("lines", "pick the sketch lines to frame"));
        }
        Some(Value::Array(a)) if a.len() > MAX_LINES => {
            return Err(field("lines", format!("at most {MAX_LINES} lines")));
        }
        Some(Value::Array(a)) => a.iter().map(pick).collect::<Result<Vec<_>, _>>()?,
        Some(_) => return Err(field("lines", "must be a list of picked sketch lines")),
    };
    let sketch = picks
        .first()
        .map(|p| p.sketch.clone())
        .unwrap_or(Value::Null);
    if picks.iter().any(|p| p.sketch != sketch) {
        return Err(field(
            "lines",
            "pick lines of one sketch (run the tool once per sketch)",
        ));
    }
    for (i, p) in picks.iter().enumerate() {
        if picks.iter().take(i).any(|q| q.id == p.id) {
            return Err(field("lines", format!("line `{}` is picked twice", p.id)));
        }
    }
    Ok(Request {
        profile,
        section,
        v_slot,
        corner,
        cut_allowance,
        cut_list,
        add_drawing,
        units,
        picks,
    })
}

/// A straight frame line in world coordinates.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub id: String,
    pub start: [f64; 3],
    pub end: [f64; 3],
}

impl Line {
    pub fn length(&self) -> f64 {
        dist(self.start, self.end)
    }
}

fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

fn vec3(v: Option<&Value>) -> Option<[f64; 3]> {
    let a = v?.as_array()?;
    let x = a.first()?.as_f64()?;
    let y = a.get(1)?.as_f64()?;
    let z = match a.get(2) {
        None => 0.0,
        Some(z) => z.as_f64()?,
    };
    (x.is_finite() && y.is_finite() && z.is_finite()).then_some([x, y, z])
}

/// The picked lines, found in the frame sketch as `sketch.inspect` reports it: 2D lines mapped
/// onto the sketch's plane, 3D-sketch lines (wires) as they are. Arcs, circles, splines,
/// construction lines and lines of no length are refused.
pub fn lines(inspect: &Value, picks: &[Pick]) -> Result<Vec<Line>, PlanError> {
    let plane = inspect.get("world_plane").or_else(|| inspect.get("plane"));
    let origin = vec3(plane.and_then(|p| p.get("origin"))).unwrap_or([0.0; 3]);
    let xd = vec3(plane.and_then(|p| p.get("x_dir"))).unwrap_or([1.0, 0.0, 0.0]);
    let yd = vec3(plane.and_then(|p| p.get("y_dir"))).unwrap_or([0.0, 1.0, 0.0]);
    let world = |p: [f64; 3]| {
        [
            origin[0] + p[0] * xd[0] + p[1] * yd[0],
            origin[1] + p[0] * xd[1] + p[1] * yd[1],
            origin[2] + p[0] * xd[2] + p[1] * yd[2],
        ]
    };
    let list = |key: &str| {
        inspect
            .get(key)
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
    };
    let (curves, wires) = (list("curves"), list("wires"));
    let mut out = Vec::new();
    for p in picks {
        let id = p.id.as_str();
        let line = if let Some(c) = curves
            .iter()
            .find(|c| c.get("id").and_then(Value::as_str) == Some(id))
        {
            let kind = c.get("type").and_then(Value::as_str).unwrap_or("curve");
            if kind != "line" {
                return Err(field(
                    "lines",
                    format!("`{id}` is a curved sketch curve ({kind}); pick straight lines only"),
                ));
            }
            if c.get("construction").and_then(Value::as_bool) == Some(true) {
                return Err(field("lines", format!("`{id}` is a construction line")));
            }
            let (Some(a), Some(b)) = (vec3(c.get("start_at")), vec3(c.get("end_at"))) else {
                return Err(field("lines", format!("`{id}` has no end points")));
            };
            Line {
                id: id.to_string(),
                start: world(a),
                end: world(b),
            }
        } else if let Some(w) = wires
            .iter()
            .find(|w| w.get("id").and_then(Value::as_str) == Some(id))
        {
            if w.get("arc").is_some_and(|a| !a.is_null())
                || w.get("points")
                    .and_then(Value::as_u64)
                    .is_some_and(|n| n != 2)
            {
                return Err(field(
                    "lines",
                    format!("`{id}` is a curved 3D sketch curve; pick straight lines only"),
                ));
            }
            let (Some(a), Some(b)) = (vec3(w.get("start")), vec3(w.get("end"))) else {
                return Err(field("lines", format!("`{id}` has no end points")));
            };
            Line {
                id: id.to_string(),
                start: a,
                end: b,
            }
        } else {
            return Err(field(
                "lines",
                format!("`{id}` is not a curve of the picked sketch"),
            ));
        };
        if line.length() < JOINT_TOL {
            return Err(field("lines", format!("`{id}` has no length")));
        }
        out.push(line);
    }
    Ok(out)
}

/// Where members meet, read from the lines: points where two or more end (corners), and ends on
/// the middle of another line (T-joints).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Joints {
    /// Points where members meet: corners and T-joints.
    pub joints: usize,
    /// Brackets for those joints: one per pair of members meeting at an angle.
    pub brackets: usize,
    /// Members ending in line with each other (a joining plate, not a bracket).
    pub inline: usize,
    /// Joints where an end is fitted to other members: three or more ending, or a T-joint.
    pub fitted: usize,
}

fn direction(l: &Line) -> [f64; 3] {
    let len = l.length();
    [
        (l.end[0] - l.start[0]) / len,
        (l.end[1] - l.start[1]) / len,
        (l.end[2] - l.start[2]) / len,
    ]
}

fn parallel(a: &Line, b: &Line) -> bool {
    let (da, db) = (direction(a), direction(b));
    let dot = da[0] * db[0] + da[1] * db[1] + da[2] * db[2];
    dot.abs() > 1.0 - 1e-9
}

/// Distance from `p` to the inside of segment `l`, if its foot lies strictly between the ends.
fn on_middle(p: [f64; 3], l: &Line) -> bool {
    let d = direction(l);
    let len = l.length();
    let t = (p[0] - l.start[0]) * d[0] + (p[1] - l.start[1]) * d[1] + (p[2] - l.start[2]) * d[2];
    if t <= JOINT_TOL || t >= len - JOINT_TOL {
        return false;
    }
    let foot = [
        l.start[0] + d[0] * t,
        l.start[1] + d[1] * t,
        l.start[2] + d[2] * t,
    ];
    dist(p, foot) < JOINT_TOL
}

pub fn joints(lines: &[Line]) -> Joints {
    // Every distinct end point, with the lines ending there.
    let mut points: Vec<([f64; 3], Vec<usize>)> = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        for p in [l.start, l.end] {
            match points.iter_mut().find(|(q, _)| dist(*q, p) < JOINT_TOL) {
                Some((_, members)) => {
                    if !members.contains(&i) {
                        members.push(i);
                    }
                }
                None => points.push((p, vec![i])),
            }
        }
    }
    let mut out = Joints::default();
    for (p, members) in &points {
        let through: Vec<usize> = (0..lines.len())
            .filter(|j| !members.contains(j))
            .filter(|j| lines.get(*j).is_some_and(|l| on_middle(*p, l)))
            .collect();
        if members.len() < 2 && through.is_empty() {
            continue;
        }
        out.joints += 1;
        if members.len() > 2 || !through.is_empty() {
            out.fitted += 1;
        }
        for (k, a) in members.iter().enumerate() {
            for b in members.iter().skip(k + 1) {
                match (lines.get(*a), lines.get(*b)) {
                    (Some(la), Some(lb)) if parallel(la, lb) => out.inline += 1,
                    (Some(_), Some(_)) => out.brackets += 1,
                    _ => {}
                }
            }
            for t in &through {
                if let (Some(la), Some(lt)) = (lines.get(*a), lines.get(*t))
                    && !parallel(la, lt)
                {
                    out.brackets += 1;
                }
            }
        }
    }
    out
}

/// A member's cut length (mm), from the body the host made on its line: along X, Y or Z its
/// extent on that axis (a mitre's long point), otherwise its volume over the section's area (its
/// mean length). The second value says whether it was measured from the volume.
///
/// Where three or more members end at a point, or a member ends on another's side, the host fits
/// the end to the other members' outline, so it reaches into their slots. A saw cuts it square at
/// their face: an end that lies inside the box of another member (`others`) that holds the joint
/// point is measured to that box's face toward the member's middle.
pub fn member_length(
    line: &Line,
    body: &Value,
    section_area: f64,
    others: &[Value],
) -> Option<(f64, bool)> {
    let d = direction(line);
    let bbox = |b: &Value| {
        let bb = b.get("bbox")?;
        Some((vec3(bb.get("min"))?, vec3(bb.get("max"))?))
    };
    if let Some((min, max)) = bbox(body)
        && let Some(axis) = (0..3).find(|i| d.get(*i).is_some_and(|c| c.abs() > 1.0 - 1e-9))
    {
        let (mut lo, mut hi) = (*min.get(axis)?, *max.get(axis)?);
        let (s, e) = (*line.start.get(axis)?, *line.end.get(axis)?);
        // The line end at each side of the member.
        let (lo_end, hi_end) = if s <= e {
            (line.start, line.end)
        } else {
            (line.end, line.start)
        };
        let holds = |b: &([f64; 3], [f64; 3]), p: [f64; 3]| {
            (0..3).all(|i| p[i] >= b.0[i] - JOINT_TOL && p[i] <= b.1[i] + JOINT_TOL)
        };
        const INSIDE: f64 = 0.01;
        for other in others.iter().filter_map(bbox) {
            let (omin, omax) = (other.0[axis], other.1[axis]);
            if holds(&other, lo_end) && lo > omin + INSIDE && lo < omax - INSIDE {
                lo = lo.max(omax);
            }
            if holds(&other, hi_end) && hi > omin + INSIDE && hi < omax - INSIDE {
                hi = hi.min(omin);
            }
        }
        let extent = hi - lo;
        if extent.is_finite() && extent > 0.0 {
            return Some((extent, false));
        }
    }
    let volume = body.get("volume_mm3").and_then(Value::as_f64)?;
    (volume.is_finite() && volume > 0.0 && section_area > 0.0)
        .then(|| (volume / section_area, true))
}

/// Rounded to the nearest 0.5 mm.
pub fn half_mm(v: f64) -> f64 {
    round((v * 2.0).round() / 2.0)
}

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub profile: String,
    pub length: f64,
    pub count: usize,
}

/// One row per cut length (each plus the allowance, rounded to 0.5 mm), longest first, and the
/// total of all cut lengths.
pub fn cut_list(profile: &str, lengths: &[f64], allowance: f64) -> (Vec<Row>, f64) {
    let mut rows: Vec<Row> = Vec::new();
    let mut total = 0.0;
    for l in lengths {
        let length = half_mm(l + allowance);
        total += length;
        match rows.iter_mut().find(|r| (r.length - length).abs() < 1e-9) {
            Some(r) => r.count += 1,
            None => rows.push(Row {
                profile: profile.to_string(),
                length,
                count: 1,
            }),
        }
    }
    rows.sort_by(|a, b| b.length.total_cmp(&a.length));
    (rows, round(total))
}

/// The `frame.member` call: the picked lines, the drawn section and the corner type.
pub fn member_params(r: &Request, section_sketch: &Value) -> Value {
    json!({
        "sketch": r.picks.first().map(|p| p.sketch.clone()).unwrap_or(Value::Null),
        "lines": r.picks.iter().map(|p| p.id.clone()).collect::<Vec<_>>(),
        "profile_sketch": section_sketch,
        "corner": r.corner,
        "body_name": r.body_name(),
    })
}

/// Where the section sketch goes: on a plane parallel to XY, beside the frame, so it never sits
/// inside a member.
pub fn section_origin(lines: &[Line], sec: &Section) -> [f64; 3] {
    let min = |i: usize| {
        lines
            .iter()
            .flat_map(|l| [l.start, l.end])
            .filter_map(|p| p.get(i).copied())
            .reduce(f64::min)
            .unwrap_or(0.0)
    };
    let size = sec.width().max(sec.height());
    [
        round(min(0) - 2.0 * size - 20.0),
        round(min(1)),
        round(min(2)),
    ]
}

#[allow(clippy::too_many_arguments)]
pub fn reply(
    r: &Request,
    feature: &Value,
    bodies: &[String],
    section_name: &str,
    lengths: &[f64],
    from_volume: bool,
    j: Joints,
    drawing: Option<&str>,
) -> Value {
    let mut out = json!({
        "feature": feature,
        "bodies": bodies,
        "members": bodies.len(),
        "profile": r.profile,
        "slot_type": if r.v_slot { "v-slot" } else { "t-slot" },
        "corner": r.corner,
        "section_sketch": section_name,
        "corner_joints": j.joints,
        "corner_brackets": j.brackets,
        "inline_joints": j.inline,
    });
    let mut notes = vec![
        "The section is simplified for design and cut lists (outline, slots, centre bore), not a vendor-exact profile."
            .to_string(),
        format!(
            "corner_brackets: one Corner Bracket per pair of members meeting at an angle ({}); use two per joint for a stiffer frame.",
            j.brackets
        ),
    ];
    if j.fitted > 0 {
        notes.push(format!(
            "At {} joint(s) three or more members meet or one ends on another's side: SolidCraft fits that end to the other members' outline, so in the model it reaches into their slots. The cut list gives the square saw cut at their face.",
            j.fitted
        ));
    }
    if j.inline > 0 {
        notes.push(format!(
            "{} joint(s) where members end in line: use a Joining Plate there.",
            j.inline
        ));
    }
    if r.cut_list {
        let (rows, total) = cut_list(&r.profile, lengths, r.cut_allowance);
        out["cut_list"] = json!(
            rows.iter()
                .map(|row| json!({"profile": r.body_name(), "length": row.length, "count": row.count}))
                .collect::<Vec<_>>()
        );
        out["total_length"] = json!(total);
        out["cut_allowance"] = json!(r.cut_allowance);
        if r.corner == "mitre" {
            notes.push("Mitred lengths are long-point (outside) lengths.".to_string());
        }
        if from_volume {
            notes.push(
                "Members not along X, Y or Z are listed at their mean length (volume over section): check their angled ends."
                    .to_string(),
            );
        }
    }
    if let Some(name) = drawing {
        out["drawing"] = json!(name);
        out["units"] = json!(r.units);
        notes.push(format!(
            "Drawing \"{name}\" added: open it from the Drawings panel to print or export as PDF."
        ));
    }
    notes.push(
        "The members follow the sketch when it changes; run the tool again only to change the profile or the cut list."
            .to_string(),
    );
    out["notes"] = json!(notes);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn segs_cross(a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]) -> bool {
        let o = |p: [f64; 2], q: [f64; 2], r: [f64; 2]| {
            (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0])
        };
        let (d1, d2, d3, d4) = (o(c, d, a), o(c, d, b), o(a, b, c), o(a, b, d));
        d1 * d2 < 0.0 && d3 * d4 < 0.0
    }

    fn assert_simple(pts: &[[f64; 2]]) {
        let n = pts.len();
        for i in 0..n {
            for j in i + 2..n {
                if i == 0 && j == n - 1 {
                    continue;
                }
                assert!(
                    !segs_cross(pts[i], pts[(i + 1) % n], pts[j], pts[(j + 1) % n]),
                    "edges {i} and {j} cross"
                );
            }
        }
        for i in 0..n {
            assert_ne!(pts[i], pts[(i + 1) % n], "repeated point {i}");
        }
    }

    #[test]
    fn every_section_is_a_simple_outline_inside_its_box() {
        for p in PROFILES {
            for v in [false, true] {
                let s = section(p).unwrap();
                let pts = outline(&s, v);
                assert_simple(&pts);
                for q in &pts {
                    assert!(
                        q[0].abs() <= s.width() / 2.0 + 1e-9
                            && q[1].abs() <= s.height() / 2.0 + 1e-9
                    );
                }
                let a = area(&s, v);
                assert!(
                    a > 0.3 * s.width() * s.height() && a < s.width() * s.height(),
                    "{p} {v} {a}"
                );
            }
        }
    }

    #[test]
    fn slots_use_the_series_slot_and_leave_webs() {
        let s20 = section("2020").unwrap();
        assert_eq!(s20.slot.opening, 6.2);
        assert_eq!(section("3030").unwrap().slot.opening, 8.2);
        assert_eq!(section("4040").unwrap().slot.opening, 8.2);
        let t = slot_points(&s20.slot, 20.0, false);
        // Opening 6.2 wide, lip 1.5, cavity 11 wide, straight part 1.8 (web), floor at 8.0 mm deep.
        assert_eq!(
            t,
            vec![
                [-3.1, 0.0],
                [-3.1, 1.5],
                [-5.5, 1.5],
                [-5.5, 3.3],
                [-3.1, 5.7],
                [3.1, 5.7],
                [5.5, 3.3],
                [5.5, 1.5],
                [3.1, 1.5],
                [3.1, 0.0]
            ]
        );
        let v = slot_points(&s20.slot, 20.0, true);
        assert_eq!(v.first(), Some(&[-4.6, 0.0]));
        assert_eq!(v.len(), 10);
        for p in PROFILES {
            let s = section(p).unwrap();
            let slot = slot_points(&s.slot, s.pitch, false);
            let floor = slot.iter().map(|q| q[1]).fold(0.0, f64::max);
            // The floor leaves material to the bore.
            assert!(s.pitch / 2.0 - floor - s.bore / 2.0 >= WEB - 1e-9, "{p}");
            // The cavity corner stays a web away from the neighbouring face's cavity (45° apart).
            let corner = slot.iter().map(|q| q[0] + q[1]).fold(f64::MIN, f64::max);
            assert!(s.pitch / 2.0 - corner >= WEB - 1e-9, "{p}");
        }
    }

    #[test]
    fn a_2040_has_six_slots_and_two_bores() {
        let s = section("2040").unwrap();
        assert_eq!((s.width(), s.height()), (20.0, 40.0));
        assert_eq!(outline(&s, false).len(), 4 + 6 * 10);
        assert_eq!(bores(&s), vec![[0.0, -10.0], [0.0, 10.0]]);
        assert_eq!(bores(&section("2020").unwrap()), vec![[0.0, 0.0]]);
    }

    #[test]
    fn a_4040_v_slot_has_two_slots_per_side_and_four_bores() {
        let s = section_for("4040", true).unwrap();
        assert_eq!((s.width(), s.height()), (40.0, 40.0));
        assert_eq!((s.pitch, s.nx, s.ny), (20.0, 2, 2));
        assert_eq!(s.slot.opening, 6.2);
        assert_eq!(outline(&s, true).len(), 4 + 8 * 10);
        assert_eq!(bores(&s).len(), 4);
        let slot = slot_points(&s.slot, s.pitch, true);
        let floor = slot.iter().map(|q| q[1]).fold(0.0, f64::max);
        assert!(s.pitch / 2.0 - floor - s.bore / 2.0 >= WEB - 1e-9);
    }

    #[test]
    fn area_of_a_2020_t_slot() {
        let s = section("2020").unwrap();
        // 400 less four slots (6.2*1.5 + 11*1.8 + (11 + 6.2)/2 * 2.4 = 49.74) less the bore.
        let expect = 400.0 - 4.0 * 49.74 - std::f64::consts::PI * 2.1 * 2.1;
        assert!(
            (area(&s, false) - expect).abs() < 1e-6,
            "{}",
            area(&s, false)
        );
        // A V-slot's mouth takes 4 × 2 × (1.5 × 1.5 / 2) more.
        assert!((area(&s, false) - area(&s, true) - 9.0).abs() < 1e-6);
    }

    fn line(id: &str, a: [f64; 3], b: [f64; 3]) -> Line {
        Line {
            id: id.into(),
            start: a,
            end: b,
        }
    }

    #[test]
    fn rectangle_and_cube_joints() {
        let r = [
            line("l1", [0.0, 0.0, 0.0], [500.0, 0.0, 0.0]),
            line("l2", [500.0, 0.0, 0.0], [500.0, 300.0, 0.0]),
            line("l3", [500.0, 300.0, 0.0], [0.0, 300.0, 0.0]),
            line("l4", [0.0, 300.0, 0.0], [0.0, 0.0, 0.0]),
        ];
        assert_eq!(
            joints(&r),
            Joints {
                joints: 4,
                brackets: 4,
                inline: 0,
                fitted: 0
            }
        );
        let c = [0.0, 400.0];
        let mut cube = Vec::new();
        for &x in &c {
            for &y in &c {
                cube.push(line("z", [x, y, 0.0], [x, y, 400.0]));
            }
            for &z in &c {
                cube.push(line("y", [x, 0.0, z], [x, 400.0, z]));
            }
        }
        for &y in &c {
            for &z in &c {
                cube.push(line("x", [0.0, y, z], [400.0, y, z]));
            }
        }
        assert_eq!(cube.len(), 12);
        assert_eq!(
            joints(&cube),
            Joints {
                joints: 8,
                brackets: 24,
                inline: 0,
                fitted: 8
            }
        );
        // A post standing on the middle of a rail, and a rail made of two lines in line.
        let t = [
            line("a", [0.0, 0.0, 0.0], [200.0, 0.0, 0.0]),
            line("b", [200.0, 0.0, 0.0], [400.0, 0.0, 0.0]),
            line("p", [100.0, 0.0, 0.0], [100.0, 0.0, 300.0]),
        ];
        assert_eq!(
            joints(&t),
            Joints {
                joints: 2,
                brackets: 1,
                inline: 1,
                fitted: 1
            }
        );
        // A single free line meets nothing.
        assert_eq!(joints(&r[..1]), Joints::default());
    }

    #[test]
    fn cut_list_groups_rounds_and_adds_the_allowance() {
        let (rows, total) = cut_list("2020", &[520.0, 280.0, 520.0, 280.0], 0.0);
        assert_eq!(
            rows,
            vec![
                Row {
                    profile: "2020".into(),
                    length: 520.0,
                    count: 2
                },
                Row {
                    profile: "2020".into(),
                    length: 280.0,
                    count: 2
                }
            ]
        );
        assert_eq!(total, 1600.0);
        let (rows, total) = cut_list("2020", &[100.2, 100.3, 99.74, 250.0], 2.0);
        assert_eq!(
            rows[0],
            Row {
                profile: "2020".into(),
                length: 252.0,
                count: 1
            }
        );
        // 102.2 → 102.0, 102.3 → 102.5, 101.74 → 101.5: three rows.
        assert_eq!(rows.len(), 4);
        assert_eq!(total, 252.0 + 102.0 + 102.5 + 101.5);
        assert_eq!(half_mm(0.25), 0.5);
        assert_eq!(half_mm(10.74), 10.5);
        assert_eq!(cut_list("2020", &[], 0.0), (vec![], 0.0));
    }

    #[test]
    fn member_length_along_an_axis_and_from_volume() {
        let l = line("l1", [0.0, 0.0, 0.0], [400.0, 0.0, 0.0]);
        let body =
            json!({"bbox": {"min": [-10, -10, -10], "max": [410, 10, 10]}, "volume_mm3": 1.0});
        assert_eq!(member_length(&l, &body, 300.0, &[]), Some((420.0, false)));
        let d = line("d", [0.0, 0.0, 0.0], [300.0, 400.0, 0.0]);
        let body =
            json!({"bbox": {"min": [0, 0, 0], "max": [300, 400, 20]}, "volume_mm3": 150000.0});
        assert_eq!(member_length(&d, &body, 300.0, &[]), Some((500.0, true)));
        assert_eq!(member_length(&d, &json!({}), 300.0, &[]), None);
        assert_eq!(
            member_length(&d, &json!({"volume_mm3": -1.0}), 300.0, &[]),
            None
        );
    }

    #[test]
    fn a_fitted_end_reaching_into_slots_is_cut_at_the_face() {
        let bb = |min: [f64; 3], max: [f64; 3]| json!({"bbox": {"min": min, "max": max}, "volume_mm3": 1.0});
        // A cube post fitted where three members end: the host's fit reaches 13.75 mm into the
        // rails' slots at both ends; the saw cut is at the rails' faces.
        let post = line("w9", [0.0, 0.0, 0.0], [0.0, 0.0, 400.0]);
        let body = bb([-20.0, -20.0, 6.25], [20.0, 20.0, 393.75]);
        let others = [
            bb([-20.0, -20.0, -20.0], [420.0, 20.0, 20.0]),
            bb([-20.0, -20.0, 380.0], [420.0, 20.0, 420.0]),
            bb([300.0, 300.0, -20.0], [340.0, 340.0, 420.0]),
        ];
        assert_eq!(
            member_length(&post, &body, 1.0, &others),
            Some((360.0, false))
        );
        // A butt corner: the through rail ends flush with the other's outside, the butting side
        // on the rail's face; neither is changed.
        let rail = line("l1", [0.0, 0.0, 0.0], [500.0, 0.0, 0.0]);
        let side = line("l2", [500.0, 0.0, 0.0], [500.0, 300.0, 0.0]);
        let rail_box = bb([-20.0, -20.0, -10.0], [520.0, 20.0, 10.0]);
        let side_box = bb([480.0, 20.0, -10.0], [520.0, 280.0, 10.0]);
        assert_eq!(
            member_length(&rail, &rail_box, 1.0, std::slice::from_ref(&side_box)),
            Some((540.0, false))
        );
        assert_eq!(
            member_length(&side, &side_box, 1.0, std::slice::from_ref(&rail_box)),
            Some((260.0, false))
        );
    }

    fn picks(ids: &[&str]) -> Value {
        json!(
            ids.iter()
                .map(|id| json!({"type": "external_sketch_curve", "sketch": 1, "id": id}))
                .collect::<Vec<_>>()
        )
    }

    #[test]
    fn request_reads_and_validates_every_field() {
        let r = request(&json!({"lines": picks(&["l1", "l2"])})).unwrap();
        assert_eq!(
            (r.profile.as_str(), r.v_slot, r.corner.as_str()),
            ("2020", false, "butt")
        );
        assert_eq!((r.cut_allowance, r.cut_list), (0.0, true));
        assert_eq!(r.body_name(), "2020 T-slot");
        let r = request(&json!({"lines": picks(&["w1"]), "profile": "4040", "slot_type": "v-slot", "corner": "mitre", "cut_allowance": 3, "cut_list": false})).unwrap();
        assert_eq!(r.body_name(), "4040 V-slot");
        assert_eq!(
            member_params(&r, &json!(7)),
            json!({"sketch": 1, "lines": ["w1"], "profile_sketch": 7, "corner": "mitre", "body_name": "4040 V-slot"})
        );
        let bad = [
            json!([]),
            json!({}),
            json!({"lines": []}),
            json!({"lines": "l1"}),
            json!({"lines": [{"type": "edge", "body": "B", "index": 0, "point": [0, 0, 0]}]}),
            json!({"lines": [{"type": "external_sketch_curve", "id": "l1"}]}),
            json!({"lines": [{"type": "external_sketch_curve", "sketch": 1, "id": ""}]}),
            json!({"lines": [{"type": "external_sketch_curve", "sketch": 1, "id": "l1"}, {"type": "external_sketch_curve", "sketch": 2, "id": "l2"}]}),
            json!({"lines": picks(&["l1", "l1"])}),
            json!({"lines": picks(&["l1"]), "profile": "2060"}),
            json!({"lines": picks(&["l1"]), "slot_type": "x"}),
            json!({"lines": picks(&["l1"]), "corner": "none"}),
            json!({"lines": picks(&["l1"]), "cut_allowance": -1}),
            json!({"lines": picks(&["l1"]), "cut_allowance": 21}),
            json!({"lines": picks(&["l1"]), "cut_allowance": "2"}),
            json!({"lines": picks(&["l1"]), "cut_list": 1}),
        ];
        for b in bad {
            assert!(request(&b).is_err(), "{b}");
        }
        let many: Vec<String> = (0..=MAX_LINES).map(|i| format!("l{i}")).collect();
        let many: Vec<&str> = many.iter().map(String::as_str).collect();
        assert!(request(&json!({"lines": picks(&many)})).is_err());
        assert!(request(&json!({"lines": picks(&many[..MAX_LINES])})).is_ok());
    }

    #[test]
    fn lines_are_read_from_sketch_inspect() {
        let inspect = json!({
            "world_plane": {"origin": [0, 0, 100], "x_dir": [1, 0, 0], "y_dir": [0, 0, 1]},
            "curves": [
                {"id": "l1", "type": "line", "construction": false, "start_at": [0, 0], "end_at": [400, 0]},
                {"id": "l2", "type": "line", "construction": false, "start_at": [400, 0], "end_at": [400, 300]},
                {"id": "a1", "type": "arc", "construction": false, "start_at": [0, 0], "end_at": [1, 1]},
                {"id": "k1", "type": "line", "construction": true, "start_at": [0, 0], "end_at": [5, 0]},
                {"id": "z1", "type": "line", "construction": false, "start_at": [5, 5], "end_at": [5, 5]}
            ],
            "wires": [
                {"id": "w1", "arc": null, "points": 2, "start": [0, 0, 0], "end": [0, 0, 300]},
                {"id": "w2", "arc": {"center": [0, 0, 0]}, "points": 2, "start": [0, 0, 0], "end": [1, 0, 0]}
            ]
        });
        let p = |id: &str| Pick {
            sketch: json!(1),
            id: id.into(),
        };
        let ls = lines(&inspect, &[p("l1"), p("l2"), p("w1")]).unwrap();
        assert_eq!(ls[1].start, [400.0, 0.0, 100.0]);
        assert_eq!(ls[1].end, [400.0, 0.0, 400.0]);
        assert_eq!(ls[2].length(), 300.0);
        for bad in ["a1", "k1", "z1", "w2", "nope"] {
            let e = lines(&inspect, &[p(bad)]).unwrap_err();
            let PlanError::Field { field, .. } = e;
            assert_eq!(field, "lines");
        }
        let PlanError::Field { reason, .. } = lines(&inspect, &[p("a1")]).unwrap_err();
        assert!(reason.contains("curved"), "{reason}");
        assert!(lines(&json!({}), &[p("l1")]).is_err());
    }

    #[test]
    fn section_sits_beside_the_frame() {
        let s = section("2040").unwrap();
        let ls = [line("l1", [10.0, 20.0, 5.0], [500.0, 20.0, 5.0])];
        assert_eq!(section_origin(&ls, &s), [10.0 - 80.0 - 20.0, 20.0, 5.0]);
    }

    #[test]
    fn reply_has_the_cut_list_or_leaves_it_out() {
        let r = request(&json!({"lines": picks(&["l1", "l2", "l3", "l4"]), "corner": "mitre"}))
            .unwrap();
        let j = Joints {
            joints: 4,
            brackets: 4,
            inline: 0,
            fitted: 0,
        };
        let names = vec!["2020 T-slot".to_string()];
        let v = reply(
            &r,
            &json!(3),
            &names,
            "S",
            &[520.0, 320.0, 520.0, 320.0],
            false,
            j,
            Some("Frame Cut List"),
        );
        assert_eq!(v["drawing"], json!("Frame Cut List"));
        assert_eq!(
            v["cut_list"][0],
            json!({"profile": "2020 T-slot", "length": 520.0, "count": 2})
        );
        assert_eq!(v["total_length"], json!(1680.0));
        assert_eq!(v["corner_brackets"], json!(4));
        assert!(v["notes"].to_string().contains("long-point"));
        let r = request(&json!({"lines": picks(&["l1"]), "cut_list": false})).unwrap();
        assert!(!r.add_drawing);
        let v = reply(&r, &json!(3), &names, "S", &[1.0], true, Joints::default(), None);
        assert!(v.get("cut_list").is_none() && v.get("total_length").is_none() && v.get("drawing").is_none());
    }
}
