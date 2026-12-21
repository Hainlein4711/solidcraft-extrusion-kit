#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]

mod cable_clip;
mod common;
mod corner_bracket;
mod end_cap;
mod joining_plate;
mod mount_plate;
mod panel_clip;
mod slot_cover;
mod t_nut;

#[cfg(target_arch = "wasm32")]
mod component {
    wit_bindgen::generate!({ path: "wit", world: "command-plugin" });

    use craft::plugin::commands;
    use craft::plugin::types::{FieldFailure, PluginError};
    use exports::craft::plugin::entry::Guest;
    use serde_json::{Value, json};

    use crate::cable_clip;
    use crate::common::{self, PlanError, Step};
    use crate::corner_bracket;
    use crate::end_cap;
    use crate::joining_plate;
    use crate::mount_plate;
    use crate::panel_clip;
    use crate::slot_cover;
    use crate::t_nut;

    struct Plugin;

    impl Guest for Plugin {
        fn execute(entry: String, params: String) -> Result<String, PluginError> {
            let params: Value =
                serde_json::from_str(&params).map_err(|e| invalid("params", e.to_string()))?;
            let result = match entry.as_str() {
                "end-cap" => run_end_cap(&params),
                "corner-bracket" => run_corner_bracket(&params),
                "t-nut" => run_t_nut(&params),
                "cable-clip" => run_cable_clip(&params),
                "slot-cover" => run_slot_cover(&params),
                "joining-plate" => run_joining_plate(&params),
                "panel-clip" => run_panel_clip(&params),
                "mount-plate" => run_mount_plate(&params),
                other => Err(invalid("entry", format!("unknown entry: {other}"))),
            };
            if result.is_ok() {
                let _ = commands::run("view.fit", "{}");
            }
            result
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
                if call.get("sketch").is_some_and(Value::is_null) || step.command.starts_with("sketch.") {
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

    export!(Plugin);
}
