//! The extrusion frame cut list as a printable Drawing sheet in SolidCraft.
//! SolidCraft prints a drawing or saves it as PDF; each table column is one note with one line
//! per table row.

use serde_json::{Value, json};

use crate::common::{PlanError, field, round};
use crate::frame_builder::{Joints, Request, Row};

/// The option that asks for the drawing.
pub const FIELD: &str = "add_drawing";
/// The new drawing's base name, numbered when the design already has one.
pub const NAME: &str = "Frame Cut List";

const TITLE_CAP: f64 = 5.0;
const CAP: f64 = 3.0;
const A4_HEIGHT: f64 = 297.0;
const LETTER_HEIGHT: f64 = 279.4;
/// Table lines per sheet below the heading; fits comfortably on A4 and US Letter portrait.
const LINES: usize = 40;
/// A plugin run may send at most 256 commands; each sheet takes 8 commands.
const MAX_SHEETS: usize = 25;

type Column = (&'static str, f64, &'static str);

fn columns(inches: bool) -> [Column; 5] {
    if inches {
        [
            ("Item", 26.0, "right"),
            ("Count", 44.0, "right"),
            ("Length (in)", 76.0, "right"),
            ("Profile", 86.0, "left"),
            ("Subtotal (in)", 175.0, "right"),
        ]
    } else {
        [
            ("Item", 26.0, "right"),
            ("Count", 44.0, "right"),
            ("Length (mm)", 76.0, "right"),
            ("Profile", 86.0, "left"),
            ("Subtotal (mm)", 175.0, "right"),
        ]
    }
}

type Line = [String; 5];

fn format_mm(v: f64) -> String {
    let r = round(v);
    if (r - r.round()).abs() < 1e-6 {
        format!("{}", r.round() as i64)
    } else {
        format!("{r:.1}")
    }
}

fn format_dim(mm: f64, inches: bool) -> String {
    if inches {
        let v = (mm / 25.4 * 100.0).round() / 100.0;
        if (v - v.round()).abs() < 1e-6 {
            format!("{}", v.round() as i64)
        } else {
            format!("{v:.2}")
                .trim_end_matches('0')
                .trim_end_matches('.')
                .to_string()
        }
    } else {
        format_mm(mm)
    }
}

/// Returns `base`, or `base 2`, `base 3`, ... if `drawings` already contains that name.
pub fn unique_name(drawings: &Value, base: &str) -> String {
    let taken: Vec<&str> = drawings
        .get("drawings")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|d| d.get("name").and_then(Value::as_str))
                .collect()
        })
        .unwrap_or_default();
    if !taken.contains(&base) {
        return base.to_string();
    }
    (2..1000)
        .map(|n| format!("{base} {n}"))
        .find(|candidate| !taken.contains(&candidate.as_str()))
        .unwrap_or_else(|| base.to_string())
}

fn table(
    r: &Request,
    rows: &[Row],
    total_length: f64,
    members: usize,
    joints: Joints,
    inches: bool,
) -> Vec<Line> {
    let mut lines: Vec<Line> = Vec::new();
    let profile_label = r.body_name();
    for (i, row) in rows.iter().enumerate() {
        let subtotal = round(row.length * row.count as f64);
        lines.push([
            (i + 1).to_string(),
            row.count.to_string(),
            format_dim(row.length, inches),
            profile_label.clone(),
            format_dim(subtotal, inches),
        ]);
    }
    lines.push(Line::default());
    lines.push([
        "Total".into(),
        members.to_string(),
        String::new(),
        profile_label,
        format_dim(total_length, inches),
    ]);
    lines.push(Line::default());
    lines.push([
        String::new(),
        joints.joints.to_string(),
        String::new(),
        "Corner joints".into(),
        String::new(),
    ]);
    lines.push([
        String::new(),
        joints.brackets.to_string(),
        String::new(),
        "Corner brackets (1 per angle)".into(),
        String::new(),
    ]);
    lines.push([
        String::new(),
        (joints.brackets * 2).to_string(),
        String::new(),
        "T-nuts & bolts (2 per bracket)".into(),
        String::new(),
    ]);
    if joints.inline > 0 {
        lines.push([
            String::new(),
            joints.inline.to_string(),
            String::new(),
            "Inline joints (joining plates)".into(),
            String::new(),
        ]);
    }
    lines
}

/// Commands that create the printable cut-list drawing `name` with one or more A4 sheets.
pub fn steps(
    r: &Request,
    rows: &[Row],
    total_length: f64,
    members: usize,
    joints: Joints,
    design: &str,
    name: &str,
) -> Result<Vec<(&'static str, Value)>, PlanError> {
    let inches = r.units == "in";
    let unit_label = if inches { "in" } else { "mm" };
    let lines = table(r, rows, total_length, members, joints, inches);
    let sheets = lines.len().div_ceil(LINES).max(1);
    if sheets > MAX_SHEETS {
        return Err(field(
            FIELD,
            format!("the cut list needs {sheets} sheets, at most {MAX_SHEETS} are possible"),
        ));
    }
    let title = match design.trim() {
        "" => NAME.to_string(),
        d => format!("{NAME}: {}", d.chars().take(45).collect::<String>()),
    };
    let allowance_note = if r.cut_allowance > 0.0 {
        format!(", +{} {unit_label} allowance", format_dim(r.cut_allowance, inches))
    } else {
        String::new()
    };
    let (paper_size, page_height) = if inches {
        (json!({"custom": {"sides_mm": [215.9, 279.4]}}), LETTER_HEIGHT)
    } else {
        (json!({"standard": "a4"}), A4_HEIGHT)
    };
    let cols = columns(inches);
    let mut out = Vec::new();
    for (i, page) in lines.chunks(LINES).enumerate() {
        let sheet = format!("{NAME} {}", i + 1);
        if i == 0 {
            out.push((
                "drawing.create",
                json!({
                    "name": name,
                    "template": "iso-a4-part",
                    "reply": "short",
                    "first_sheet_name": sheet,
                    "first_sheet_paper": {
                        "size": paper_size,
                        "orientation": "portrait"
                    },
                    "omit_first_sheet_title_block": true,
                }),
            ));
        } else {
            out.push(("drawing.sheet.add", json!({"name": sheet})));
        }

        let note = |x: f64, y: f64, cap: f64, align: &str, text: String| {
            (
                "drawing.note.add",
                json!({
                    "anchor": {"sheet": sheet},
                    "at": [x, y],
                    "content": text,
                    "cap_mm": cap,
                    "align": align,
                }),
            )
        };
        out.push(note(17.0, page_height - 20.0, TITLE_CAP, "left", title.clone()));
        out.push(note(
            17.0,
            page_height - 28.0,
            CAP,
            "left",
            format!(
                "{}, {} corners | Members: {members} | Total: {} {unit_label}{allowance_note} | Sheet {} of {sheets}.",
                r.body_name(),
                r.corner,
                format_dim(total_length, inches),
                i + 1,
            ),
        ));
        for (c, (head, x, align)) in cols.iter().enumerate() {
            // Blank lines need a non-breaking space so every column keeps identical line spacing.
            let cells = page
                .iter()
                .map(|l| if l[c].is_empty() { "\u{a0}" } else { l[c].as_str() });
            let text: Vec<&str> = std::iter::once(*head).chain(cells).collect();
            let middle = page.len() as f64 * CAP * 5.0 / 6.0;
            out.push(note(
                *x,
                page_height - 37.0 - middle,
                CAP,
                align,
                text.join("\n"),
            ));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame_builder::{cut_list, request};

    fn picks() -> Value {
        json!([
            {"type": "external_sketch_curve", "sketch": 1, "id": "l1"},
            {"type": "external_sketch_curve", "sketch": 1, "id": "l2"},
            {"type": "external_sketch_curve", "sketch": 1, "id": "l3"},
            {"type": "external_sketch_curve", "sketch": 1, "id": "l4"}
        ])
    }

    #[test]
    fn unique_name_avoids_existing_drawings() {
        let empty = json!({"drawings": []});
        assert_eq!(unique_name(&empty, NAME), "Frame Cut List");
        let one = json!({"drawings": [{"name": "Frame Cut List"}]});
        assert_eq!(unique_name(&one, NAME), "Frame Cut List 2");
        let two = json!({"drawings": [{"name": "Frame Cut List"}, {"name": "Frame Cut List 2"}]});
        assert_eq!(unique_name(&two, NAME), "Frame Cut List 3");
    }

    #[test]
    fn single_sheet_contains_cut_list_and_hardware_counts() {
        let r = request(&json!({"lines": picks(), "add_drawing": true})).unwrap();
        let (rows, total) = cut_list(&r.profile, &[520.0, 280.0, 520.0, 280.0], 0.0);
        let j = Joints {
            joints: 4,
            brackets: 4,
            inline: 1,
            fitted: 0,
        };
        let cmds = steps(&r, &rows, total, 4, j, "Printer Enclosure", NAME).unwrap();
        assert_eq!(cmds[0].0, "drawing.create");
        let notes: Vec<String> = cmds
            .iter()
            .filter(|(c, _)| *c == "drawing.note.add")
            .map(|(_, p)| p["content"].as_str().unwrap_or_default().to_string())
            .collect();
        assert_eq!(notes.len(), 2 + columns(false).len());
        assert_eq!(notes[0], "Frame Cut List: Printer Enclosure");
        assert!(notes[1].contains("2020 T-slot, butt corners | Members: 4 | Total: 1600 mm"));
        assert!(notes[4].contains("520\n280"));
        assert!(notes[5].contains("Corner brackets (1 per angle)"));
        assert!(notes[5].contains("T-nuts & bolts (2 per bracket)"));
        assert!(notes[5].contains("Inline joints (joining plates)"));
        assert!(notes[3].contains("\n4\n4\n8\n1"));
    }

    #[test]
    fn single_sheet_in_inches_uses_letter() {
        let r = request(&json!({"lines": picks(), "profile": "1010", "add_drawing": true, "units": "in"})).unwrap();
        let (rows, total) = cut_list(&r.profile, &[508.0, 254.0, 508.0, 254.0], 0.0);
        let cmds = steps(&r, &rows, total, 4, Joints::default(), "US Frame", NAME).unwrap();
        assert_eq!(
            cmds[0].1["first_sheet_paper"]["size"]["custom"]["sides_mm"],
            json!([215.9, 279.4])
        );
        let notes: Vec<String> = cmds
            .iter()
            .filter(|(c, _)| *c == "drawing.note.add")
            .map(|(_, p)| p["content"].as_str().unwrap_or_default().to_string())
            .collect();
        assert!(notes[1].contains("1010 T-slot, butt corners | Members: 4 | Total: 60 in"));
        assert!(notes[4].contains("Length (in)"));
        assert!(notes[4].contains("20\n10"));
    }

    #[test]
    fn too_many_rows_fail_with_add_drawing_field() {
        let r = request(&json!({"lines": picks(), "add_drawing": true})).unwrap();
        let rows: Vec<Row> = (0..(MAX_SHEETS * LINES + 5))
            .map(|i| Row {
                profile: "2020".into(),
                length: 100.0 + i as f64,
                count: 1,
            })
            .collect();
        let err = steps(&r, &rows, 1000.0, rows.len(), Joints::default(), "", NAME).unwrap_err();
        assert_eq!(
            err,
            PlanError::Field {
                field: FIELD,
                reason: format!(
                    "the cut list needs {} sheets, at most {MAX_SHEETS} are possible",
                    (rows.len() + 6).div_ceil(LINES)
                ),
            }
        );
    }
}
