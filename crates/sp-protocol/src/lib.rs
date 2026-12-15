//! The contract between the Rust core and the browser worker.
//!
//! Messages are JSON-RPC 2.0, one JSON object per line, on the worker's stdin
//! and stdout (docs/protocol/README.md, docs/adr/0002). The TypeScript side
//! mirrors these types in `worker/src/protocol.ts`, and both sides test against
//! the same example files in `docs/protocol/examples`.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sp_core::{RunEvent, Scenario};

/// Bumped whenever a message changes shape. Core and worker must agree.
pub const PROTOCOL_VERSION: u32 = 2;

/// Method names.
pub mod methods {
    /// Handshake: the core sends its protocol version, the worker answers with its own.
    pub const HELLO: &str = "worker.hello";
    /// Asks the worker to finish and exit cleanly.
    pub const SHUTDOWN: &str = "worker.shutdown";
    /// Starts a run. The worker answers at once and reports with notifications.
    pub const RUN_START: &str = "run.start";
    /// Stops the run and closes the browser.
    pub const RUN_CANCEL: &str = "run.cancel";
    /// Notification: one fact from the run.
    pub const RUN_EVENT: &str = "run.event";
    /// Notification: the run is over. Always the last message of a run.
    pub const RUN_FINISHED: &str = "run.finished";
}

/// Standard JSON-RPC error codes. ScreenPilot's own codes will use the
/// implementation-defined range, -32000 to -32099.
pub mod error_codes {
    pub const PARSE_ERROR: i64 = -32700;
    pub const INVALID_REQUEST: i64 = -32600;
    pub const METHOD_NOT_FOUND: i64 = -32601;
    pub const INVALID_PARAMS: i64 = -32602;
    pub const INTERNAL_ERROR: i64 = -32603;
}

/// The literal `"2.0"` that every JSON-RPC 2.0 message carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
pub enum JsonRpcVersion {
    #[default]
    #[serde(rename = "2.0")]
    V2,
}

/// A request from the core to the worker.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Request<P> {
    pub jsonrpc: JsonRpcVersion,
    pub id: u64,
    pub method: String,
    // A missing `Option` field already reads as `None`. Adding `default` on a
    // generic field would make serde demand `P: Default`, so it is left out.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub params: Option<P>,
}

impl<P> Request<P> {
    pub fn new(id: u64, method: &str, params: P) -> Self {
        Self {
            jsonrpc: JsonRpcVersion::V2,
            id,
            method: method.to_owned(),
            params: Some(params),
        }
    }
}

/// The worker's answer to one request: exactly one of `result` or `error`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Response<R> {
    pub jsonrpc: JsonRpcVersion,
    /// `None` only when the worker could not read the request's id.
    pub id: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<R>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<RpcError>,
}

impl<R> Response<R> {
    /// Turns the wire shape into an ordinary Rust `Result`.
    pub fn into_result(self) -> Result<R, RpcError> {
        match (self.result, self.error) {
            (_, Some(error)) => Err(error),
            (Some(result), None) => Ok(result),
            (None, None) => Err(RpcError {
                code: error_codes::INTERNAL_ERROR,
                message: "response had neither a result nor an error".to_owned(),
                data: None,
            }),
        }
    }
}

/// A JSON-RPC error object.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, thiserror::Error)]
#[error("worker error {code}: {message}")]
pub struct RpcError {
    pub code: i64,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<serde_json::Value>,
}

/// Parameters of `worker.hello`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct HelloParams {
    pub protocol: u32,
}

/// Result of `worker.hello`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct HelloResult {
    pub protocol: u32,
    pub worker_version: String,
    pub node_version: String,
}

/// Parameters of `run.start`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct RunStartParams {
    pub run_id: String,
    pub base_url: String,
    /// The worker blocks requests to every other origin.
    pub allowed_origins: Vec<String>,
    pub scenario: Scenario,
    /// `false` shows the browser window.
    pub headless: bool,
    /// A pause after each step, so that a person can follow along.
    pub step_delay_ms: u32,
}

/// Result of `run.start`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct RunStartResult {
    pub accepted: bool,
}

/// Parameters of `run.cancel`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct RunCancelParams {
    pub run_id: String,
}

/// Parameters of `run.event`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct RunEventParams {
    pub run_id: String,
    /// Counts from 0 without gaps, so a lost message is noticed.
    pub seq: u32,
    /// Milliseconds since the Unix epoch.
    pub at_ms: i64,
    pub event: RunEvent,
}

/// How a run ended, from the worker's point of view. The core decides whether
/// it passed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum RunOutcome {
    /// The scenario ran to its end or to its first failed step.
    Completed,
    Cancelled,
    /// The run could not continue, for example because the app is not running.
    Broken,
}

/// Parameters of `run.finished`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct RunFinishedParams {
    pub run_id: String,
    pub outcome: RunOutcome,
    /// What to tell the user. Present when the outcome is `broken`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

/// Everything the worker may write to its stdout.
#[derive(Debug, Clone, PartialEq)]
pub enum WorkerMessage {
    Response(Response<serde_json::Value>),
    Event(RunEventParams),
    Finished(RunFinishedParams),
}

/// Reads one line from the worker. Anything that is not protocol is an error.
pub fn parse_worker_line(line: &str) -> serde_json::Result<WorkerMessage> {
    use serde::de::Error;

    #[derive(Deserialize)]
    struct Notification {
        #[serde(rename = "jsonrpc")]
        _jsonrpc: JsonRpcVersion,
        method: String,
        params: serde_json::Value,
    }

    let value: serde_json::Value = serde_json::from_str(line)?;
    if value.get("method").is_none() {
        return serde_json::from_value(value).map(WorkerMessage::Response);
    }
    let Notification { method, params, .. } = serde_json::from_value(value)?;
    match method.as_str() {
        methods::RUN_EVENT => serde_json::from_value(params).map(WorkerMessage::Event),
        methods::RUN_FINISHED => serde_json::from_value(params).map(WorkerMessage::Finished),
        other => Err(serde_json::Error::custom(format!(
            "unknown notification: {other}"
        ))),
    }
}

/// Serializes a message as one protocol line: compact JSON plus a newline.
pub fn to_line<T: Serialize>(message: &T) -> serde_json::Result<String> {
    let mut line = serde_json::to_string(message)?;
    line.push('\n');
    Ok(line)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HELLO_REQUEST: &str = include_str!("../../../docs/protocol/examples/hello.request.json");
    const HELLO_RESPONSE: &str =
        include_str!("../../../docs/protocol/examples/hello.response.json");

    #[test]
    fn hello_request_matches_the_shared_example() {
        let ours = Request::new(
            1,
            methods::HELLO,
            HelloParams {
                protocol: PROTOCOL_VERSION,
            },
        );
        let example: Request<HelloParams> = serde_json::from_str(HELLO_REQUEST).unwrap();
        assert_eq!(ours, example);
    }

    #[test]
    fn hello_response_example_parses() {
        let response: Response<HelloResult> = serde_json::from_str(HELLO_RESPONSE).unwrap();
        assert_eq!(response.into_result().unwrap().protocol, PROTOCOL_VERSION);
    }

    #[test]
    fn run_start_matches_the_shared_example() {
        let raw = include_str!("../../../docs/protocol/examples/run-start.request.json");
        let example: Request<RunStartParams> = serde_json::from_str(raw).unwrap();
        assert_eq!(example.method, methods::RUN_START);
        // Nothing is lost or renamed on the way back out.
        assert_eq!(
            serde_json::to_value(&example).unwrap(),
            serde_json::from_str::<serde_json::Value>(raw).unwrap()
        );
    }

    #[test]
    fn notifications_match_the_shared_examples() {
        let events = include_str!("../../../docs/protocol/examples/run-events.jsonl");
        let messages: Vec<WorkerMessage> = events
            .lines()
            .map(|line| parse_worker_line(line).unwrap())
            .collect();
        assert!(matches!(
            &messages[0],
            WorkerMessage::Event(RunEventParams {
                seq: 0,
                event: RunEvent::StepStarted { index: 0 },
                ..
            })
        ));
        assert!(matches!(
            messages.last(),
            Some(WorkerMessage::Finished(RunFinishedParams {
                outcome: RunOutcome::Completed,
                ..
            }))
        ));
    }

    #[test]
    fn lines_that_are_not_protocol_are_errors() {
        for line in [
            "hello",
            "{}",
            r#"{"jsonrpc":"2.0","method":"run.surprise","params":{}}"#,
            r#"{"jsonrpc":"2.0","method":"run.event","params":{"runId":"a"}}"#,
        ] {
            assert!(parse_worker_line(line).is_err(), "{line}");
        }
    }

    #[test]
    fn a_line_is_one_json_object_and_a_newline() {
        let line = to_line(&Request::new(7, methods::SHUTDOWN, serde_json::json!({}))).unwrap();
        assert_eq!(
            line,
            "{\"jsonrpc\":\"2.0\",\"id\":7,\"method\":\"worker.shutdown\",\"params\":{}}\n"
        );
    }

    #[test]
    fn error_responses_become_rust_errors() {
        let raw =
            r#"{"jsonrpc":"2.0","id":3,"error":{"code":-32601,"message":"Unknown method: nope"}}"#;
        let response: Response<HelloResult> = serde_json::from_str(raw).unwrap();
        assert_eq!(
            response.into_result().unwrap_err().code,
            error_codes::METHOD_NOT_FOUND
        );
    }

    #[test]
    fn other_json_rpc_versions_are_rejected() {
        let raw = r#"{"jsonrpc":"1.0","id":1,"method":"worker.hello"}"#;
        assert!(serde_json::from_str::<Request<HelloParams>>(raw).is_err());
    }

    #[test]
    fn schemas_export_with_wire_field_names() {
        let schema = schemars::schema_for!(Response<HelloResult>);
        let json = serde_json::to_string(&schema).unwrap();
        assert!(json.contains("workerVersion"));
    }
}
