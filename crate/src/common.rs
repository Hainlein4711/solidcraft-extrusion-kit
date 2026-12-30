use serde_json::{Value, json};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlanError {
    Field { field: &'static str, reason: String },
}

pub fn field(field: &'static str, reason: impl Into<String>) -> PlanError {
    PlanError::Field {
        field,
        reason: reason.into(),
    }
}

pub fn round(v: f64) -> f64 {
    let r = (v * 1e9).round() / 1e9;
    if r == 0.0 { 0.0 } else { r }
}

pub fn number(
    params: &Value,
    key: &'static str,
    default: f64,
    range: (f64, f64),
) -> Result<f64, PlanError> {
    match params.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(v) => {
            let n = v.as_f64().ok_or_else(|| field(key, "must be a number"))?;
            if n.is_finite() && n >= range.0 && n <= range.1 {
                Ok(n)
            } else {
                Err(field(
                    key,
                    format!("must be between {} and {}", range.0, range.1),
                ))
            }
        }
    }
}

pub fn boolean(params: &Value, key: &'static str, default: bool) -> Result<bool, PlanError> {
    match params.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(v) => v
            .as_bool()
            .ok_or_else(|| field(key, "must be true or false")),
    }
}

pub fn choice(
    params: &Value,
    key: &'static str,
    default: &str,
    allowed: &[&str],
) -> Result<String, PlanError> {
    match params.get(key) {
        None | Some(Value::Null) => Ok(default.to_string()),
        Some(v) => {
            let s = v.as_str().ok_or_else(|| field(key, "must be a string"))?;
            if allowed.contains(&s) {
                Ok(s.to_string())
            } else {
                Err(field(
                    key,
                    format!("must be one of: {}", allowed.join(", ")),
                ))
            }
        }
    }
}

pub fn origin_x(measure: &Value) -> f64 {
    let max_x = measure
        .get("bodies")
        .and_then(Value::as_array)
        .and_then(|arr| {
            arr.iter()
                .filter_map(|b| b.get("bbox")?.get("max")?.get(0)?.as_f64())
                .reduce(f64::max)
        });
    round(max_x.map(|x| x + 10.0).unwrap_or(0.0))
}

#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub command: &'static str,
    pub params: Value,
    pub creates: bool,
    pub uses_sketch: bool,
}

pub fn box_step(
    creates: bool,
    body_name: Option<&str>,
    corner: [f64; 3],
    size: [f64; 3],
    op: Option<&str>,
) -> Step {
    let mut params = json!({
        "length": round(size[0]),
        "width": round(size[1]),
        "height": round(size[2]),
        "corner": corner.map(round),
    });
    if let Some(name) = body_name.filter(|_| creates) {
        params["body_name"] = json!(name);
    }
    if let Some(op) = op {
        params["operation"] = json!(op);
    }
    Step {
        command: "solid.box",
        params,
        creates,
        uses_sketch: false,
    }
}

pub fn cylinder_step(
    base: [f64; 3],
    diameter: f64,
    height: f64,
    axis: Option<&str>,
    op: &str,
) -> Step {
    let mut params = json!({
        "base": base.map(round),
        "diameter": round(diameter),
        "height": round(height),
        "operation": op,
    });
    if let Some(ax) = axis {
        params["axis"] = json!(ax);
    }
    Step {
        command: "solid.cylinder",
        params,
        creates: false,
        uses_sketch: false,
    }
}

/// Nominal slot sizes of a series (20, 30 or 40 mm pitch), shared by the T-nut, the end cap and
/// the frame sections: the slot opening, the lip it passes, and the T-nut that sits under the lip.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SlotDims {
    /// Width of the slot opening in the face (mm): 6.2 for slot 6, 8.2 for slot 8.
    pub opening: f64,
    /// Thickness of the lip either side of the opening (mm).
    pub lip: f64,
    /// Width of a T-nut that fits under the lip (mm, nominal, before fit clearance).
    pub nut_width: f64,
    /// Height of that T-nut's wide base (mm).
    pub nut_height: f64,
}

/// The nominal slot of a series by its pitch in mm: slot 6 for 20, slot 8 for 30 and 40.
pub fn slot_dims(pitch: u32) -> SlotDims {
    match pitch {
        30 => SlotDims {
            opening: 8.2,
            lip: 2.2,
            nut_width: 15.5,
            nut_height: 4.2,
        },
        40 => SlotDims {
            opening: 8.2,
            lip: 3.2,
            nut_width: 19.0,
            nut_height: 5.0,
        },
        _ => SlotDims {
            opening: 6.2,
            lip: 1.5,
            nut_width: 10.5,
            nut_height: 3.2,
        },
    }
}

/// Nominal slot dimensions by series key (`"20"`, `"30"`, `"40"`, or imperial `"10"` / `"15"`).
pub fn slot_dims_series(series: &str) -> Option<SlotDims> {
    match series {
        "20" => Some(slot_dims(20)),
        "30" => Some(slot_dims(30)),
        "40" => Some(slot_dims(40)),
        "10" => Some(SlotDims {
            opening: 6.5,
            lip: 1.8,
            nut_width: 11.2,
            nut_height: 3.2,
        }),
        "15" => Some(SlotDims {
            opening: 8.2,
            lip: 3.0,
            nut_width: 16.0,
            nut_height: 4.6,
        }),
        _ => None,
    }
}

/// The extrusion series offered by the series-based entries, by pitch in mm.
pub const SERIES: &[&str] = &["20", "30", "40"];

/// Reads the `series` choice as its pitch in mm (20, 30 or 40).
pub fn series(params: &Value) -> Result<u32, PlanError> {
    let s = choice(params, "series", "20", SERIES)?;
    Ok(match s.as_str() {
        "30" => 30,
        "40" => 40,
        _ => 20,
    })
}

/// Recommended screw clearance hole (mm) for a flat plate on this series.
pub fn series_hole(series: u32) -> f64 {
    match series {
        40 => 6.4,
        _ => 5.3,
    }
}

/// Width (mm) of an anti-rotation tab that registers in this series' slot.
pub fn series_tab_width(series: u32) -> f64 {
    match series {
        30 | 40 => 7.6,
        _ => 5.6,
    }
}

/// Length (mm) of an anti-rotation tab along the slot.
pub fn series_tab_length(series: u32) -> f64 {
    (series as f64 * 0.45).min(10.0)
}

/// How far an anti-rotation tab stands off the plate face (mm).
pub const TAB_HEIGHT: f64 = 1.8;
/// Head recess diameter over the clearance hole (mm).
pub const HEAD_ALLOWANCE: f64 = 3.6;
/// Depth of a screw-head counterbore (mm).
pub const COUNTERBORE_DEPTH: f64 = 2.4;
const RECESS_OVERRUN: f64 = 1.0;

/// An anti-rotation slot tab centred on `centre`, standing on the face at height `z`.
pub fn slot_tab_step(centre: [f64; 2], z: f64, length: f64, width: f64) -> Step {
    box_step(
        false,
        None,
        [
            round(centre[0] - length / 2.0),
            round(centre[1] - width / 2.0),
            z,
        ],
        [length, width, TAB_HEIGHT],
        Some("join"),
    )
}

/// Countersink cut into the Z = 0 face around a clearance hole through a plate.
pub fn countersink_step(centre: [f64; 2], hole_diameter: f64, thickness: f64) -> Step {
    Step {
        command: "solid.cone",
        params: json!({
            "base": [centre[0], centre[1], -0.1],
            "diameter": round(hole_diameter + HEAD_ALLOWANCE),
            "top_diameter": round(hole_diameter),
            "height": round((thickness * 0.45).clamp(1.4, 3.0) + 0.1),
            "operation": "cut",
        }),
        creates: false,
        uses_sketch: false,
    }
}

/// Counterbore cut into the Z = 0 face around a clearance hole.
pub fn counterbore_step(centre: [f64; 2], hole_diameter: f64) -> Step {
    cylinder_step(
        [centre[0], centre[1], -RECESS_OVERRUN],
        round(hole_diameter + HEAD_ALLOWANCE),
        COUNTERBORE_DEPTH + RECESS_OVERRUN,
        None,
        "cut",
    )
}

/// Reads a whole-number field such as a hole or row count.
pub fn count(
    params: &Value,
    key: &'static str,
    default: u32,
    range: (u32, u32),
) -> Result<u32, PlanError> {
    match params.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(v) => {
            let n = v
                .as_f64()
                .ok_or_else(|| field(key, "must be a whole number"))?;
            if n.fract() == 0.0 && n >= f64::from(range.0) && n <= f64::from(range.1) {
                Ok(n as u32)
            } else {
                Err(field(
                    key,
                    format!("must be a whole number between {} and {}", range.0, range.1),
                ))
            }
        }
    }
}
