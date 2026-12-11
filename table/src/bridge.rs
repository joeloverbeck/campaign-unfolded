//! The seat-bound MCP bridge: the tools one agent session uses to play one seat.
//!
//! The bridge speaks MCP's stdio transport to its client (newline-delimited JSON-RPC
//! 2.0) and sends the table one request line per tool call through a [`Gateway`]. It
//! holds the seat's credential, given when it is launched, and never a tool argument:
//! no tool names a seat. It joins the table on its first tool call, through the shared
//! seat registry, and presents the identity the registry gave on every later request.

use crate::table::{Table, View};
use serde_json::{Value, json};
use std::io::{self, BufRead, Write};

/// The MCP revision answered when a client asks for one this bridge does not know.
const LATEST: &str = "2025-11-25";
const KNOWN: [&str; 3] = ["2025-11-25", "2025-06-18", "2025-03-26"];

const INSTRUCTIONS: &str = "You play one PC at a tabletop RPG table. Call get_context to see \
     your PC, who hears you and what needs your response. Speak in character with speak, and \
     answer a decision with choose_option.";

/// How the bridge reaches the table: one request line in, one answer line out.
pub trait Gateway {
    fn ask(&mut self, line: &str) -> Result<String, String>;
}

/// The table in this process.
impl Gateway for Table {
    fn ask(&mut self, line: &str) -> Result<String, String> {
        Ok(self.receive(line))
    }
}

/// One seat's bridge.
pub struct Bridge {
    credential: String,
    /// The client tool's own identifiers of its session, if it gives any.
    session: Option<String>,
    /// What the shared seat registry knows this session by, once it has joined.
    identity: Option<String>,
}

impl Bridge {
    pub fn new(credential: String, session: Option<String>) -> Self {
        Self {
            credential,
            session,
            identity: None,
        }
    }

    /// Answer one JSON-RPC message: the answer's line, or `None` for a notification.
    pub fn handle(&mut self, message: &str, gateway: &mut impl Gateway) -> Option<String> {
        let Ok(message) = serde_json::from_str::<Value>(message) else {
            return Some(error(&Value::Null, -32700, "Parse error").to_string());
        };
        let id = message.get("id")?.clone();
        let Some(method) = message["method"].as_str() else {
            if message.get("result").is_some() || message.get("error").is_some() {
                return None;
            }
            return Some(error(&id, -32600, "Invalid request").to_string());
        };
        let params = &message["params"];
        let answer = match method {
            "initialize" => {
                let asked = params["protocolVersion"].as_str().unwrap_or(LATEST);
                let version = KNOWN.into_iter().find(|known| *known == asked);
                result(
                    &id,
                    json!({
                        "protocolVersion": version.unwrap_or(LATEST),
                        "capabilities": {"tools": {}},
                        "serverInfo": {
                            "name": "campaign-seat",
                            "version": env!("CARGO_PKG_VERSION"),
                        },
                        "instructions": INSTRUCTIONS,
                    }),
                )
            }
            "ping" => result(&id, json!({})),
            "tools/list" => result(&id, json!({"tools": tools()})),
            "tools/call" => match self.call(params, gateway) {
                Some(called) => result(&id, called),
                None => error(
                    &id,
                    -32602,
                    &format!("Unknown tool: {}", params["name"].as_str().unwrap_or("")),
                ),
            },
            _ => error(&id, -32601, "Method not found"),
        };
        Some(answer.to_string())
    }

    /// The result of calling a tool, or `None` when there is no such tool.
    fn call(&mut self, params: &Value, gateway: &mut impl Gateway) -> Option<Value> {
        let arguments = &params["arguments"];
        let tool = params["name"].as_str()?;
        if !matches!(tool, "get_context" | "speak" | "choose_option") {
            return None;
        }
        let identity = match self.join(gateway) {
            Ok(identity) => identity,
            Err(reason) => return Some(tool_result(&reason, true)),
        };
        let key = crate::key::fresh(16);
        let request = match tool {
            "get_context" => json!({"op": "context", "identity": identity}),
            "speak" => {
                let Some(words) = arguments["words"].as_str() else {
                    return Some(tool_result("speak needs your words.", true));
                };
                json!({"op": "speak", "identity": identity, "key": key, "words": words})
            }
            _ => {
                let (Some(decision), Some(option)) =
                    (arguments["decision"].as_u64(), arguments["option"].as_u64())
                else {
                    return Some(tool_result(
                        "choose_option needs the decision number and an option number.",
                        true,
                    ));
                };
                json!({
                    "op": "choose", "identity": identity, "key": key,
                    "decision": decision, "option": option,
                })
            }
        };
        let answer = match ask(gateway, &request) {
            Ok(answer) => answer,
            Err(reason) => return Some(tool_result(&reason, true)),
        };
        Some(match answer["status"].as_str() {
            Some("context") => match serde_json::from_value::<View>(answer["view"].clone()) {
                Ok(view) => tool_result(&crate::render::view(&view), false),
                Err(_) => tool_result("The table's answer was not a view.", true),
            },
            Some("accepted") => tool_result(answer["text"].as_str().unwrap_or(""), false),
            _ => tool_result(answer["reason"].as_str().unwrap_or("Refused."), true),
        })
    }

    /// This session's identity, joining the table first if it has not.
    fn join(&mut self, gateway: &mut impl Gateway) -> Result<String, String> {
        if let Some(identity) = &self.identity {
            return Ok(identity.clone());
        }
        let answer = ask(
            gateway,
            &json!({"op": "join", "credential": self.credential, "session": self.session}),
        )?;
        let identity = answer["identity"]
            .as_str()
            .filter(|_| answer["status"] == "joined")
            .ok_or_else(|| {
                answer["reason"]
                    .as_str()
                    .unwrap_or("The table refused this seat.")
                    .to_owned()
            })?;
        self.identity = Some(identity.to_owned());
        Ok(identity.to_owned())
    }
}

/// Serve MCP's stdio transport: one JSON-RPC message per line in, one per line out.
pub fn serve(
    input: impl BufRead,
    mut output: impl Write,
    bridge: &mut Bridge,
    gateway: &mut impl Gateway,
) -> io::Result<()> {
    for line in input.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        if let Some(answer) = bridge.handle(&line, gateway) {
            writeln!(output, "{answer}")?;
            output.flush()?;
        }
    }
    Ok(())
}

fn ask(gateway: &mut impl Gateway, request: &Value) -> Result<Value, String> {
    let line = gateway
        .ask(&request.to_string())
        .map_err(|reason| format!("The table cannot be reached: {reason}"))?;
    serde_json::from_str(&line).map_err(|_| "The table's answer was not understood.".to_owned())
}

fn tools() -> Value {
    json!([
        {
            "name": "get_context",
            "description": "Your seat at the table: the PC you play, who hears you, what \
                            has happened in your hearing and the decision that needs your \
                            response.",
            "inputSchema": {"type": "object", "properties": {}, "additionalProperties": false},
        },
        {
            "name": "speak",
            "description": "Say something in character. Everyone get_context lists as \
                            hearing you hears it.",
            "inputSchema": {
                "type": "object",
                "properties": {"words": {"type": "string", "description": "What your PC says."}},
                "required": ["words"],
                "additionalProperties": false,
            },
        },
        {
            "name": "choose_option",
            "description": "Answer the decision that needs your response with one of its \
                            numbered options.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "decision": {
                        "type": "integer",
                        "minimum": 0,
                        "description": "The decision number get_context shows.",
                    },
                    "option": {"type": "integer", "minimum": 1, "description": "The option's number."},
                },
                "required": ["decision", "option"],
                "additionalProperties": false,
            },
        },
    ])
}

fn tool_result(text: &str, is_error: bool) -> Value {
    json!({"content": [{"type": "text", "text": text}], "isError": is_error})
}

fn result(id: &Value, result: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": result})
}

fn error(id: &Value, code: i64, message: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
}
