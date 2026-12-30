#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]

mod cable_clip;
mod common;
mod corner_bracket;
mod cut_sheet;
mod end_cap;
mod frame_builder;
mod host;
mod joining_plate;
mod mount_plate;
mod panel;
mod panel_clip;
mod slot_cover;
mod t_nut;

#[cfg(target_arch = "wasm32")]
mod component {
    wit_bindgen::generate!({ path: "wit", world: "panel-plugin" });

    use craft::plugin::types::{Datum, FieldFailure, PluginError, Value as Cell};
    use craft::plugin::{forms, storage, ui};
    use exports::craft::plugin::entry::Guest;
    use exports::craft::plugin::ui_provider;
    use serde_json::{Value, json};

    use crate::cable_clip;
    use crate::common::{self, PlanError, Step};
    use crate::corner_bracket;
    use crate::cut_sheet;
    use crate::end_cap;
    use crate::frame_builder;
    use crate::host::commands;
    use crate::joining_plate;
    use crate::mount_plate;
    use crate::panel;
    use crate::panel_clip;
    use crate::slot_cover;
    use crate::t_nut;

    struct Plugin;

    impl Guest for Plugin {
        fn execute(entry: String, params: String) -> Result<String, PluginError> {
            commands::start();
            run_entry(&entry, &params).map_err(|e| commands::name_field(&entry, e))
        }
    }

    fn run_entry(entry: &str, params: &str) -> Result<String, PluginError> {
        let params: Value =
            serde_json::from_str(params).map_err(|e| invalid("params", e.to_string()))?;
        let result = match entry {
            "end-cap" => run_end_cap(&params),
            "corner-bracket" => run_corner_bracket(&params),
            "t-nut" => run_t_nut(&params),
            "cable-clip" => run_cable_clip(&params),
            "slot-cover" => run_slot_cover(&params),
            "joining-plate" => run_joining_plate(&params),
            "panel-clip" => run_panel_clip(&params),
            "mount-plate" => run_mount_plate(&params),
            "frame-builder" => run_frame_builder(&params),
            "frame-panel" => run_frame_panel(),
            "frame-changed" => {
                ui::set_data(panel::PANEL, &to_data(panel::stale_data()))?;
                Ok("{}".into())
            }
            "edit-last" => run_edit_last(),
            other => Err(invalid("entry", format!("unknown entry: {other}"))),
        };
        if result.is_ok() && !matches!(entry, "frame-panel" | "frame-changed" | "edit-last") {
            let _ = commands::run("view.fit", "{}");
            let saved = json!({ "entry": entry, "params": params });
            let _ = storage::put_blob("last_run.json", saved.to_string().as_bytes(), false, false);
        }
        result
    }

    fn run_edit_last() -> Result<String, PluginError> {
        let Ok(bytes) = storage::get_blob(None, "last_run.json", 0, 1_048_576) else {
            return Err(invalid(
                "edit-last",
                "no previous part found in this design yet: create a part or frame first",
            ));
        };
        if bytes.is_empty() {
            return Err(invalid(
                "edit-last",
                "no previous part found in this design yet: create a part or frame first",
            ));
        }
        let text = String::from_utf8(bytes)
            .map_err(|e| invalid("edit-last", format!("invalid stored UTF-8: {e}")))?;
        let saved: Value = serde_json::from_str(&text)
            .map_err(|e| invalid("edit-last", format!("invalid stored JSON: {e}")))?;
        let entry = saved
            .get("entry")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| invalid("edit-last", "stored run has no entry name"))?;
        let params = saved.get("params").cloned().unwrap_or_else(|| json!({}));
        match forms::open(entry, &params.to_string()) {
            Ok(()) => Ok(json!({"opened": true, "entry": entry, "params": params}).to_string()),
            Err(_) => Ok(json!({
                "opened": false,
                "entry": entry,
                "params": params,
                "note": "Run Edit Last Part interactively in SolidCraft to reopen the pre-filled dialog."
            })
            .to_string()),
        }
    }

    fn run_steps(steps: &[Step], fallback: &str) -> Result<String, PluginError> {
        let mut body = fallback.to_string();
        let mut sketch = Value::Null;
        for step in steps {
            let mut call = step.params.clone();
            if !step.creates && !step.uses_sketch && step.command.starts_with("solid.") {
                if step.command == "solid.chamfer" || step.command == "solid.fillet" {
                    call["body"] = json!(body);
                } else {
                    call["targets"] = json!([body]);
                }
            }
            if step.uses_sketch {
                if call.get("sketch").is_some_and(Value::is_null)
                    || step.command.starts_with("sketch.")
                {
                    call["sketch"] = sketch.clone();
                }
                if step.command == "solid.extrude" {
                    call["targets"] = json!([body]);
                }
            }
            let reply = commands::run(step.command, &call.to_string())?;
            if step.creates {
                body = created(&reply, fallback);
            }
            if step.command == "sketch.create" {
                sketch = parse(&reply)?.get("sketch").cloned().unwrap_or(Value::Null);
            }
        }
        Ok(body)
    }

    fn run_end_cap(params: &Value) -> Result<String, PluginError> {
        let r = end_cap::request(params).map_err(from_plan)?;
        let origin = common::origin_x(&parse(&commands::run("inspect.measure", "{}")?)?);
        let body = run_steps(&end_cap::steps(&r, origin), end_cap::BODY)?;
        Ok(end_cap::reply(&r, &body).to_string())
    }

    fn run_corner_bracket(params: &Value) -> Result<String, PluginError> {
        let r = corner_bracket::request(params).map_err(from_plan)?;
        let origin = common::origin_x(&parse(&commands::run("inspect.measure", "{}")?)?);
        let body = run_steps(&corner_bracket::steps(&r, origin), corner_bracket::BODY)?;
        Ok(corner_bracket::reply(&r, &body).to_string())
    }

    fn run_t_nut(params: &Value) -> Result<String, PluginError> {
        let r = t_nut::request(params).map_err(from_plan)?;
        let origin = common::origin_x(&parse(&commands::run("inspect.measure", "{}")?)?);
        let body = run_steps(&t_nut::steps(&r, origin), t_nut::BODY)?;
        Ok(t_nut::reply(&r, &body).to_string())
    }

    fn run_cable_clip(params: &Value) -> Result<String, PluginError> {
        let r = cable_clip::request(params).map_err(from_plan)?;
        let origin = common::origin_x(&parse(&commands::run("inspect.measure", "{}")?)?);
        let body = run_steps(&cable_clip::steps(&r, origin), cable_clip::BODY)?;
        Ok(cable_clip::reply(&r, &body).to_string())
    }

    fn run_slot_cover(params: &Value) -> Result<String, PluginError> {
        let r = slot_cover::request(params).map_err(from_plan)?;
        let origin = common::origin_x(&parse(&commands::run("inspect.measure", "{}")?)?);
        let body = run_steps(&slot_cover::steps(&r, origin), slot_cover::BODY)?;
        Ok(slot_cover::reply(&r, &body).to_string())
    }

    fn run_joining_plate(params: &Value) -> Result<String, PluginError> {
        let r = joining_plate::request(params).map_err(from_plan)?;
        let origin = common::origin_x(&parse(&commands::run("inspect.measure", "{}")?)?);
        let body = run_steps(&joining_plate::steps(&r, origin), joining_plate::BODY)?;
        Ok(joining_plate::reply(&r, &body).to_string())
    }

    fn run_panel_clip(params: &Value) -> Result<String, PluginError> {
        let r = panel_clip::request(params).map_err(from_plan)?;
        let origin = common::origin_x(&parse(&commands::run("inspect.measure", "{}")?)?);
        let body = run_steps(&panel_clip::steps(&r, origin), panel_clip::BODY)?;
        Ok(panel_clip::reply(&r, &body).to_string())
    }

    fn run_mount_plate(params: &Value) -> Result<String, PluginError> {
        let r = mount_plate::request(params).map_err(from_plan)?;
        let origin = common::origin_x(&parse(&commands::run("inspect.measure", "{}")?)?);
        let body = run_steps(&mount_plate::steps(&r, origin), mount_plate::BODY)?;
        Ok(mount_plate::reply(&r, &body).to_string())
    }

    fn run(command: &str, params: &Value) -> Result<Value, PluginError> {
        parse(&commands::run(command, &params.to_string())?)
    }

    fn run_frame_builder(params: &Value) -> Result<String, PluginError> {
        let r = frame_builder::request(params).map_err(from_plan)?;
        let frame_sketch = r
            .picks
            .first()
            .map(|p| p.sketch.clone())
            .unwrap_or(Value::Null);
        let inspect = run("sketch.inspect", &json!({ "sketch": frame_sketch }))?;
        let lines = frame_builder::lines(&inspect, &r.picks).map_err(from_plan)?;

        // The section, drawn beside the frame in a sketch of its own.
        let origin = frame_builder::section_origin(&lines, &r.section);
        let created = run(
            "sketch.create",
            &json!({"plane": {"origin": origin, "x_dir": [1.0, 0.0, 0.0], "y_dir": [0.0, 1.0, 0.0]}}),
        )?;
        let section = created.get("sketch").cloned().unwrap_or(Value::Null);
        let outline = frame_builder::outline(&r.section, r.v_slot);
        run(
            "sketch.line",
            &json!({"sketch": section, "points": outline, "closed": true}),
        )?;
        for c in frame_builder::bores(&r.section) {
            run(
                "sketch.circle.center",
                &json!({"sketch": section, "center": c, "radius": common::round(r.section.bore / 2.0)}),
            )?;
        }
        run("sketch.finish", &json!({}))?;
        let section_name = format!("{} section #{}", r.body_name(), section);
        run(
            "timeline.rename",
            &json!({"feature": section, "name": section_name}),
        )?;

        let member = run("frame.member", &frame_builder::member_params(&r, &section))?;
        let bodies: Vec<String> = member
            .get("created_bodies")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        let feature = member.get("feature").cloned().unwrap_or(Value::Null);

        let measure = run("inspect.measure", &json!({}))?;
        let measured = measure
            .get("bodies")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let area = frame_builder::area(&r.section, r.v_slot);
        // Members are made in line order; where the host splits a member (crossing lines) the
        // bodies no longer match the lines one to one, and each is measured by its volume.
        let one_to_one = bodies.len() == lines.len();
        let mut lengths = Vec::new();
        let mut from_volume = false;
        for (i, name) in bodies.iter().enumerate() {
            let Some(body) = measured
                .iter()
                .find(|b| b.get("name").and_then(Value::as_str) == Some(name.as_str()))
            else {
                continue;
            };
            let found = match lines.get(i).filter(|_| one_to_one) {
                Some(line) => {
                    let others: Vec<Value> = bodies
                        .iter()
                        .filter(|n| *n != name)
                        .filter_map(|n| {
                            measured
                                .iter()
                                .find(|b| b.get("name").and_then(Value::as_str) == Some(n.as_str()))
                                .cloned()
                        })
                        .collect();
                    frame_builder::member_length(line, body, area, &others)
                }
                None => body
                    .get("volume_mm3")
                    .and_then(Value::as_f64)
                    .filter(|v| v.is_finite() && *v > 0.0 && area > 0.0)
                    .map(|v| (v / area, true)),
            };
            if let Some((length, volume)) = found {
                lengths.push(length);
                from_volume |= volume;
            }
        }
        let joints = frame_builder::joints(&lines);
        let drawing = if r.add_drawing {
            let (rows, total) = frame_builder::cut_list(&r.profile, &lengths, r.cut_allowance);
            let design = run(
                "document.inspect",
                &json!({"timeline": "summary", "bodies": false, "sketches": false}),
            )?;
            let drawings = run("drawing.list", &json!({}))?;
            let name = cut_sheet::unique_name(&drawings, cut_sheet::NAME);
            let title = design.get("name").and_then(Value::as_str).unwrap_or_default();
            for (cmd, call) in
                cut_sheet::steps(&r, &rows, total, bodies.len(), joints, title, &name)
                    .map_err(from_plan)?
            {
                commands::run(cmd, &call.to_string())?;
            }
            commands::run("drawing.close", "{}")?;
            Some(name)
        } else {
            None
        };
        Ok(frame_builder::reply(
            &r,
            &feature,
            &bodies,
            &section_name,
            &lengths,
            from_volume,
            joints,
            drawing.as_deref(),
        )
        .to_string())
    }

    fn created(reply: &str, fallback: &str) -> String {
        serde_json::from_str::<Value>(reply)
            .ok()
            .and_then(|v| {
                v.get("created_bodies")?
                    .get(0)?
                    .as_str()
                    .map(str::to_string)
            })
            .unwrap_or_else(|| fallback.to_string())
    }

    fn parse(text: &str) -> Result<Value, PluginError> {
        serde_json::from_str(text).map_err(|e| invalid("reply", e.to_string()))
    }

    fn from_plan(e: PlanError) -> PluginError {
        match e {
            PlanError::Field { field, reason } => invalid(field, reason),
        }
    }

    fn invalid(field: &str, reason: impl Into<String>) -> PluginError {
        PluginError::InvalidInput(FieldFailure {
            field: field.into(),
            reason: reason.into(),
        })
    }

    fn run_frame_panel() -> Result<String, PluginError> {
        let measure = run("inspect.measure", &json!({}))?;
        let summary = panel::build_data(&measure);
        ui::clear_data(panel::PANEL)?;
        ui::set_data(panel::PANEL, &to_data(summary.data))?;
        ui::show_panel(panel::PANEL, true)?;
        Ok(json!({
            "members": summary.members,
            "hardware": summary.hardware,
            "total_length_mm": summary.total_length_mm,
        })
        .to_string())
    }

    fn to_data(cells: Vec<(String, panel::Cell)>) -> Vec<Datum> {
        cells
            .into_iter()
            .map(|(path, cell)| Datum {
                path,
                value: match cell {
                    panel::Cell::Text(t) => Cell::Text(t),
                    panel::Cell::Number(n) => Cell::Number(n),
                },
            })
            .collect()
    }

    impl ui_provider::Guest for Plugin {
        fn describe() -> ui::Declarations {
            declarations()
        }
        fn on_event(_event: ui::UiEvent) -> Result<(), PluginError> {
            Ok(())
        }
        fn on_enter(_workspace: String) -> Result<(), PluginError> {
            Ok(())
        }
        fn on_exit(_workspace: String) -> Result<(), PluginError> {
            Ok(())
        }
    }

    fn declarations() -> ui::Declarations {
        use ui::{
            ButtonSpec, Column, Declarations, DockZone, Field, FieldKind, FormSpec, Layout, Node,
            PanelSpec, SelectionMode, TableSpec, Widget,
        };
        let col = |key: &str, label: &str, unit: Option<&str>| Column {
            key: key.into(),
            label: label.into(),
            unit: unit.map(str::to_string),
        };
        let field = |key: &str, label: &str| Field {
            key: key.into(),
            label: label.into(),
            kind: FieldKind::Text,
            choices: Vec::new(),
            on_change: None,
        };
        Declarations {
            ui_version: 1,
            panels: vec![PanelSpec {
                id: panel::PANEL.into(),
                title: "Extrusion BOM".into(),
                zones: vec![DockZone::Bottom, DockZone::Right],
                layout: Layout {
                    root: 0,
                    nodes: vec![
                        Node {
                            widget: Widget::Group(vec![1, 2, 3]),
                        },
                        Node {
                            widget: Widget::Toolbar(vec![
                                ButtonSpec {
                                    label: "Refresh".into(),
                                    icon: None,
                                    entry: "frame-panel".into(),
                                },
                                ButtonSpec {
                                    label: "Edit Last".into(),
                                    icon: None,
                                    entry: "edit-last".into(),
                                },
                            ]),
                        },
                        Node {
                            widget: Widget::Table(TableSpec {
                                bind: "/parts".into(),
                                row_id: "id".into(),
                                columns: vec![
                                    col("part", "Part", None),
                                    col("kind", "Type", None),
                                    col("length", "Length", Some("length")),
                                    col("qty", "Qty", None),
                                ],
                                select: SelectionMode::None,
                                on_select: None,
                                on_edit: None,
                            }),
                        },
                        Node {
                            widget: Widget::Form(FormSpec {
                                bind: "/summary".into(),
                                fields: vec![
                                    field("state", "Status"),
                                    field("totals", "Totals"),
                                ],
                            }),
                        },
                    ],
                },
            }],
            workspaces: Vec::new(),
        }
    }

    export!(Plugin);
}
