use crate::backend::{action_catalog, Action, Request};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::mpsc::{self, Sender};
use std::time::Duration;

pub fn socket_path() -> PathBuf {
    if let Ok(dir) = std::env::var("XDG_RUNTIME_DIR") {
        if !dir.is_empty() {
            return PathBuf::from(dir).join("nu-audio-control.sock");
        }
    }
    let user = std::env::var("USER").unwrap_or_else(|_| "user".into());
    std::env::temp_dir().join(format!("nu-audio-control-{user}.sock"))
}

fn parse_action_line(line: &str) -> Result<Action, String> {
    let mut value: Value = serde_json::from_str(line).map_err(|e| format!("invalid JSON: {e}"))?;
    if let Some(obj) = value.as_object_mut() {
        if let Some(Value::Object(params)) = obj.remove("params") {
            for (k, v) in params {
                obj.entry(k).or_insert(v);
            }
        }
        if let Some(Value::Object(args)) = obj.remove("args") {
            for (k, v) in args {
                obj.entry(k).or_insert(v);
            }
        }
    }
    serde_json::from_value::<Action>(value).map_err(|e| format!("invalid action: {e}"))
}

fn handle_stream(mut stream: UnixStream, tx: Sender<Request>) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(120)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(10)));
    let reader_stream = match stream.try_clone() {
        Ok(s) => s,
        Err(_) => return,
    };
    let reader = BufReader::new(reader_stream);
    for line in reader.lines() {
        let Ok(line) = line else { break; };
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let response = match parse_action_line(line) {
            Ok(action) => {
                let (reply_tx, reply_rx) = mpsc::sync_channel::<Value>(1);
                if tx.send(Request::Agent { action, reply: reply_tx }).is_err() {
                    json!({"ok": false, "error": "control panel backend is not running"})
                } else {
                    match reply_rx.recv_timeout(Duration::from_secs(120)) {
                        Ok(v) => v,
                        Err(_) => json!({"ok": false, "error": "backend timed out"}),
                    }
                }
            }
            Err(e) => json!({"ok": false, "error": e}),
        };
        let mut text = serde_json::to_string(&response).unwrap_or_else(|_| "{\"ok\":false}".into());
        text.push('\n');
        if stream.write_all(text.as_bytes()).is_err() {
            break;
        }
        let _ = stream.flush();
    }
}

pub fn start_server(tx: Sender<Request>) -> Result<PathBuf, String> {
    let path = socket_path();
    if path.exists() {
        let _ = std::fs::remove_file(&path);
    }
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let listener = UnixListener::bind(&path).map_err(|e| format!("bind {}: {e}", path.display()))?;
    let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    let path_clone = path.clone();
    std::thread::Builder::new()
        .name("nu-audio-control-agent".into())
        .spawn(move || {
            for stream in listener.incoming() {
                match stream {
                    Ok(s) => {
                        let tx = tx.clone();
                        std::thread::spawn(move || handle_stream(s, tx));
                    }
                    Err(_) => break,
                }
            }
            let _ = std::fs::remove_file(path_clone);
        })
        .map_err(|e| format!("spawn agent server: {e}"))?;
    Ok(path)
}

pub fn send_cli(payload: &str) -> Result<Value, String> {
    let path = socket_path();
    let mut stream = UnixStream::connect(&path)
        .map_err(|e| format!("control panel is not running at {}: {e}. Start nu-audio-control first.", path.display()))?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(130)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(10)));
    let mut line = payload.trim().replace('\n', " ");
    line.push('\n');
    stream.write_all(line.as_bytes()).map_err(|e| format!("send failed: {e}"))?;
    let _ = stream.flush();
    let mut reader = BufReader::new(stream);
    let mut out = String::new();
    reader.read_line(&mut out).map_err(|e| format!("read failed: {e}"))?;
    if out.trim().is_empty() {
        return Err("empty response from control panel".into());
    }
    serde_json::from_str(&out).map_err(|e| format!("bad response: {e}"))
}

fn mcp_tool_result(value: &Value, is_error: bool) -> Value {
    let text = serde_json::to_string_pretty(value).unwrap_or_else(|_| "{}".into());
    json!({
        "content": [{"type": "text", "text": text}],
        "isError": is_error
    })
}

fn mcp_call(arguments: &Value) -> Result<Value, String> {
    let action = match arguments.get("action").and_then(|v| v.as_str()) {
        Some(a) => {
            let mut obj = serde_json::Map::new();
            obj.insert("action".into(), json!(a));
            if let Some(params) = arguments.get("params").and_then(|v| v.as_object()) {
                for (k, v) in params {
                    obj.insert(k.clone(), v.clone());
                }
            } else if let Some(map) = arguments.as_object() {
                for (k, v) in map {
                    if k != "action" && k != "params" {
                        obj.insert(k.clone(), v.clone());
                    }
                }
            }
            Value::Object(obj)
        }
        None => json!({"action": "get_state"}),
    };
    send_cli(&action.to_string())
}

pub fn run_mcp() -> i32 {
    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break; };
        if line.trim().is_empty() {
            continue;
        }
        let req: Value = match serde_json::from_str(&line) {
            Ok(v) => v,
            Err(_) => continue,
        };
        let id = req.get("id").cloned();
        let method = req.get("method").and_then(|v| v.as_str()).unwrap_or("");
        if id.is_none() {
            continue; // notification
        }
        let result: Value = match method {
            "initialize" => json!({
                "protocolVersion": "2024-11-05",
                "capabilities": {"tools": {}},
                "serverInfo": {"name": "nu-audio-control", "version": env!("CARGO_PKG_VERSION")}
            }),
            "ping" => json!({}),
            "tools/list" => json!({
                "tools": [
                    {
                        "name": "nu_audio_control",
                        "description": "Control every part of NU AUDIO CONTROL. Provide an action and its parameters. Use action=describe to list all actions. Examples: {\"action\":\"get_state\"}, {\"action\":\"set_reverb_room\",\"room\":\"Cave\"}, {\"action\":\"set_eq_band\",\"index\":5,\"value\":4}, {\"action\":\"set_zone_color\",\"zone\":\"led_a\",\"color\":\"#ff0000\"}.",
                        "inputSchema": {
                            "type": "object",
                            "properties": {
                                "action": {"type": "string", "description": "One of the actions from describe."},
                                "params": {"type": "object", "description": "Action parameters."}
                            },
                            "required": ["action"]
                        }
                    },
                    {
                        "name": "nu_audio_state",
                        "description": "Return the current control panel state and detected hardware info.",
                        "inputSchema": {"type": "object", "properties": {}}
                    },
                    {
                        "name": "nu_audio_describe",
                        "description": "List every action supported by NU AUDIO CONTROL.",
                        "inputSchema": {"type": "object", "properties": {}}
                    }
                ]
            }),
            "tools/call" => {
                let name = req.pointer("/params/name").and_then(|v| v.as_str()).unwrap_or("");
                let arguments = req.pointer("/params/arguments").cloned().unwrap_or_else(|| json!({}));
                match name {
                    "nu_audio_control" => match mcp_call(&arguments) {
                        Ok(v) => {
                            let is_error = v.get("ok").and_then(|x| x.as_bool()) == Some(false);
                            mcp_tool_result(&v, is_error)
                        }
                        Err(e) => mcp_tool_result(&json!({"ok": false, "error": e}), true),
                    },
                    "nu_audio_state" => match send_cli(r#"{"action":"get_state"}"#) {
                        Ok(v) => mcp_tool_result(&v, false),
                        Err(e) => mcp_tool_result(&json!({"ok": false, "error": e}), true),
                    },
                    "nu_audio_describe" => mcp_tool_result(&json!({"ok": true, "actions": action_catalog()}), false),
                    _ => mcp_tool_result(&json!({"ok": false, "error": format!("unknown tool: {name}")}), true),
                }
            }
            "resources/list" => json!({"resources": []}),
            "prompts/list" => json!({"prompts": []}),
            _ => json!({}),
        };
        let resp = json!({"jsonrpc": "2.0", "id": id, "result": result});
        let mut text = serde_json::to_string(&resp).unwrap_or_else(|_| "{}".into());
        text.push('\n');
        let _ = out.write_all(text.as_bytes());
        let _ = out.flush();
    }
    0
}
