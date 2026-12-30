use serde_json::Value;

pub const PANEL: &str = "extrusion-bom";

#[derive(Debug, Clone, PartialEq)]
pub enum Cell {
    Text(String),
    Number(f64),
}

#[derive(Debug, Clone, PartialEq)]
pub struct BomSummary {
    pub data: Vec<(String, Cell)>,
    pub members: usize,
    pub hardware: usize,
    pub total_length_mm: f64,
}

fn vec3(v: Option<&Value>) -> Option<[f64; 3]> {
    let a = v?.as_array()?;
    let x = a.first()?.as_f64()?;
    let y = a.get(1)?.as_f64()?;
    let z = a.get(2)?.as_f64()?;
    (x.is_finite() && y.is_finite() && z.is_finite()).then_some([x, y, z])
}

fn classify_body(name: &str) -> Option<&'static str> {
    if name.contains("T-slot") || name.contains("V-slot") {
        return Some("Extrusion");
    }
    let low = name.to_lowercase();
    for (needle, kind) in [
        ("corner bracket", "Bracket"),
        ("end cap", "End cap"),
        ("t-slot nut", "T-nut"),
        ("joining plate", "Plate"),
        ("mount plate", "Plate"),
        ("cable clip", "Clip"),
        ("slot cover", "Cover"),
        ("panel clip", "Clip"),
    ] {
        if low.contains(needle) {
            return Some(kind);
        }
    }
    None
}

pub fn build_data(measure: &Value) -> BomSummary {
    let mut rows: Vec<(String, String, f64, usize)> = Vec::new();
    let mut members = 0usize;
    let mut hardware = 0usize;
    let mut total_length_mm = 0.0;

    if let Some(bodies) = measure.get("bodies").and_then(Value::as_array) {
        for b in bodies {
            let Some(name) = b.get("name").and_then(Value::as_str) else {
                continue;
            };
            let Some(kind) = classify_body(name) else {
                continue;
            };
            let Some(bb) = b.get("bbox") else {
                continue;
            };
            let (Some(min), Some(max)) = (vec3(bb.get("min")), vec3(bb.get("max"))) else {
                continue;
            };
            let sx = (max[0] - min[0]).max(0.0);
            let sy = (max[1] - min[1]).max(0.0);
            let sz = (max[2] - min[2]).max(0.0);
            let longest = ((sx.max(sy).max(sz)) * 2.0).round() / 2.0;

            if kind == "Extrusion" {
                members += 1;
                total_length_mm += longest;
                let base_name = name
                    .split(" (")
                    .next()
                    .unwrap_or(name)
                    .to_string();
                if let Some(existing) = rows.iter_mut().find(|r| {
                    r.0 == base_name && r.1 == kind && (r.2 - longest).abs() < 0.25
                }) {
                    existing.3 += 1;
                } else {
                    rows.push((base_name, kind.into(), longest, 1));
                }
            } else {
                hardware += 1;
                let base_name = name
                    .split(" (")
                    .next()
                    .unwrap_or(name)
                    .to_string();
                if let Some(existing) = rows.iter_mut().find(|r| r.0 == base_name && r.1 == kind) {
                    existing.3 += 1;
                } else {
                    rows.push((base_name, kind.into(), longest, 1));
                }
            }
        }
    }

    let mut data = Vec::new();
    for (i, (part, kind, length, qty)) in rows.iter().enumerate() {
        let prefix = format!("/parts/{i}");
        data.push((format!("{prefix}/id"), Cell::Text(format!("e:{i}"))));
        data.push((format!("{prefix}/part"), Cell::Text(part.clone())));
        data.push((format!("{prefix}/kind"), Cell::Text(kind.clone())));
        data.push((format!("{prefix}/length"), Cell::Number(*length)));
        data.push((format!("{prefix}/qty"), Cell::Text(qty.to_string())));
    }
    data.push((
        "/summary/state".into(),
        Cell::Text(if rows.is_empty() {
            "No extrusion parts yet".into()
        } else {
            "Up to date".into()
        }),
    ));
    data.push((
        "/summary/totals".into(),
        Cell::Text(format!(
            "{members} bar(s) ({:.0} mm total) | {hardware} printed hardware part(s)",
            total_length_mm
        )),
    ));
    BomSummary {
        data,
        members,
        hardware,
        total_length_mm,
    }
}

pub fn stale_data() -> Vec<(String, Cell)> {
    vec![(
        "/summary/state".into(),
        Cell::Text("Design changed - click Refresh".into()),
    )]
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn groups_extrusion_bars_and_hardware() {
        let measure = json!({
            "bodies": [
                {"name": "2020 T-slot", "bbox": {"min": [0.0, 0.0, 0.0], "max": [500.0, 20.0, 20.0]}},
                {"name": "2020 T-slot (2)", "bbox": {"min": [0.0, 0.0, 0.0], "max": [500.0, 20.0, 20.0]}},
                {"name": "Extrusion corner bracket", "bbox": {"min": [0.0, 0.0, 0.0], "max": [28.0, 28.0, 20.0]}}
            ]
        });
        let s = build_data(&measure);
        assert_eq!(s.members, 2);
        assert_eq!(s.hardware, 1);
        assert_eq!(s.total_length_mm, 1000.0);
        assert!(s.data.contains(&("/parts/0/qty".into(), Cell::Text("2".into()))));
        assert_eq!(stale_data().len(), 1);
    }
}
