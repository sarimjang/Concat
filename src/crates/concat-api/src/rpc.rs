// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah

//! The JSON-RPC 2.0 envelope: what a line transport - stdin, a socket -
//! puts around a [`Request`], a [`Response`] and an [`Event`].
//!
//! A call is `{"jsonrpc": "2.0", "id": 1, "method": "edit.apply", "params":
//! {...}}`; its response is `{"jsonrpc": "2.0", "id": 1, "result": ...}` or
//! `{"jsonrpc": "2.0", "id": 1, "error": {"code": -32001, "message": "...",
//! "data": {"code": "notOpen"}}}`; an event is a notification, `{"jsonrpc":
//! "2.0", "method": "export.progress", "params": {...}}`. The id is the
//! caller's and comes back as given, so a caller with several requests in
//! flight tells the responses apart; every call gets a response, id or
//! not, because a transport that never answers is not one a script can
//! drive.
//!
//! For a person typing at the stdin transport, the bare shape
//! `{"method": "...", ...fields}` is accepted too: it is the request with no
//! envelope, and it is answered with a null id.

use serde_json::{Map, Value, json};

use crate::message::{ApiError, ErrorCode, Event, Request, Response};

/// A caller's id: a string, a number or null, echoed back as given.
pub type Id = Value;

/// One incoming line, parsed.
#[derive(Clone, PartialEq, Debug)]
pub struct Call {
    /// The caller's id, when it gave one.
    pub id: Option<Id>,
    /// What it asked for.
    pub request: Request,
}

impl Call {
    /// Parses one line. A line that is not a call comes back as the error
    /// to answer it with, alongside whatever id could be read from it, so
    /// the caller that sent it can still match the refusal.
    pub fn parse(line: &str) -> Result<Call, (Option<Id>, ApiError)> {
        let value: Value = serde_json::from_str(line)
            .map_err(|error| (None, ApiError::new(ErrorCode::Parse, error.to_string())))?;
        let Value::Object(mut object) = value else {
            return Err((None, ApiError::invalid("a request is a JSON object")));
        };
        let id = match object.remove("id") {
            None => None,
            Some(id @ (Value::String(_) | Value::Number(_) | Value::Null)) => Some(id),
            Some(_) => {
                return Err((
                    None,
                    ApiError::invalid("an id is a string, a number or null"),
                ));
            }
        };
        let refuse = |message: String| (id.clone(), ApiError::invalid(message));

        let flat = match object.remove("jsonrpc") {
            None => object,
            Some(Value::String(version)) if version == "2.0" => {
                let Some(Value::String(method)) = object.remove("method") else {
                    return Err(refuse("a call names its method".to_owned()));
                };
                let mut flat = match object.remove("params") {
                    None | Some(Value::Null) => Map::new(),
                    Some(Value::Object(params)) => params,
                    Some(_) => return Err(refuse("params is an object".to_owned())),
                };
                flat.insert("method".to_owned(), Value::String(method));
                flat
            }
            Some(_) => return Err(refuse("jsonrpc is \"2.0\"".to_owned())),
        };
        let request = serde_json::from_value::<Request>(Value::Object(flat))
            .map_err(|error| refuse(error.to_string()))?;
        Ok(Call { id, request })
    }
}

/// One outgoing line.
#[derive(Clone)]
#[allow(clippy::large_enum_variant)]
pub enum Message {
    /// The answer to a call.
    Reply {
        /// The call's id; null when it gave none.
        id: Option<Id>,
        /// The answer.
        response: Response,
    },
    /// Something that happened to a job.
    Event(Event),
}

impl Message {
    /// The line, without its newline.
    pub fn to_json(&self) -> String {
        self.to_value().to_string()
    }

    /// The envelope as a JSON value.
    pub fn to_value(&self) -> Value {
        match self {
            Message::Reply { id, response } => {
                let id = id.clone().unwrap_or(Value::Null);
                match response {
                    Response::Result(reply) => {
                        json!({ "jsonrpc": "2.0", "id": id, "result": reply })
                    }
                    Response::Error(error) => json!({
                        "jsonrpc": "2.0",
                        "id": id,
                        "error": {
                            "code": error.code.number(),
                            "message": error.message,
                            "data": { "code": error.code },
                        },
                    }),
                }
            }
            Message::Event(event) => {
                // The event's tag becomes the notification's method and the
                // rest of its fields its params, so an event reads like a
                // call the server made.
                let mut params = match serde_json::to_value(event) {
                    Ok(Value::Object(fields)) => fields,
                    _ => Map::new(),
                };
                let method = params.remove("event").unwrap_or(Value::Null);
                json!({ "jsonrpc": "2.0", "method": method, "params": params })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::message::{Done, Reply};
    use crate::message::{SourceHit, SourceTime, SourceTimes};

    #[test]
    fn an_envelope_parses_to_the_request_it_wraps() {
        let call = Call::parse(
            r#"{"jsonrpc":"2.0","id":7,"method":"project.open","params":{"path":"/p"}}"#,
        )
        .expect("a call");
        assert_eq!(call.id, Some(json!(7)));
        assert_eq!(
            call.request,
            Request::ProjectOpen {
                path: "/p".to_owned()
            }
        );
    }

    #[test]
    fn a_bare_request_is_a_call_without_an_id() {
        let call = Call::parse(r#"{"method":"project.list"}"#).expect("a call");
        assert_eq!(call.id, None);
        assert_eq!(call.request, Request::ProjectList);
        let named = Call::parse(r#"{"id":"a","method":"project.list"}"#).expect("a call");
        assert_eq!(named.id, Some(json!("a")));
    }

    #[test]
    fn a_bad_line_says_why_and_keeps_the_id() {
        let (id, error) = Call::parse("{").expect_err("not JSON");
        assert_eq!((id, error.code), (None, ErrorCode::Parse));
        let (id, error) =
            Call::parse(r#"{"jsonrpc":"2.0","id":3,"method":"nope"}"#).expect_err("no such method");
        assert_eq!((id, error.code), (Some(json!(3)), ErrorCode::Invalid));
        assert!(error.message.contains("nope"), "{}", error.message);
        let (_, error) =
            Call::parse(r#"{"jsonrpc":"1.0","method":"version"}"#).expect_err("wrong version");
        assert_eq!(error.code, ErrorCode::Invalid);
        let (_, error) = Call::parse(r#"{"id":{},"method":"version"}"#).expect_err("bad id");
        assert_eq!(error.code, ErrorCode::Invalid);
    }

    #[test]
    fn a_reply_carries_the_id_and_an_error_its_code_twice() {
        let ok = Message::Reply {
            id: Some(json!(1)),
            response: Response::Result(Reply::Done(Done {})),
        };
        assert_eq!(
            ok.to_value(),
            json!({ "jsonrpc": "2.0", "id": 1, "result": {} })
        );
        let refused = Message::Reply {
            id: None,
            response: Response::Error(ApiError::new(ErrorCode::NotOpen, "/p is not open")),
        };
        assert_eq!(
            refused.to_value(),
            json!({
                "jsonrpc": "2.0",
                "id": null,
                "error": {
                    "code": -32001,
                    "message": "/p is not open",
                    "data": { "code": "notOpen" }
                }
            })
        );
    }

    #[test]
    fn an_event_is_a_notification_named_after_its_tag() {
        let event = Message::Event(Event::ExportDone {
            job: "j1".to_owned(),
            path: "/p".to_owned(),
            output: "/o.mp4".to_owned(),
            width: 16,
            height: 9,
            bytes: Some(1_234_567),
        });
        assert_eq!(
            event.to_value(),
            json!({
                "jsonrpc": "2.0",
                "method": "export.done",
                "params": {
                    "job": "j1", "path": "/p", "output": "/o.mp4", "width": 16, "height": 9,
                    "bytes": 1_234_567
                }
            })
        );
    }

    #[test]
    fn mapping_source_times_has_its_shape_on_the_wire() {
        let call = Call::parse(
            r#"{"jsonrpc":"2.0","id":2,"method":"timeline.mapSourceTime","params":{"path":"/p","mediaId":"m1","sourceTimes":[17,30.5],"timelineId":"tl2"}}"#,
        )
        .expect("a call");
        assert_eq!(
            call.request,
            Request::TimelineMapSourceTime {
                path: "/p".to_owned(),
                media_id: "m1".to_owned(),
                source_times: vec![17.0, 30.5],
                timeline_id: Some("tl2".to_owned()),
            }
        );
        let bare = Call::parse(
            r#"{"method":"timeline.mapSourceTime","path":"/p","mediaId":"m1","sourceTimes":[1]}"#,
        )
        .expect("a call");
        assert!(matches!(
            bare.request,
            Request::TimelineMapSourceTime {
                timeline_id: None,
                ..
            }
        ));

        let reply = Message::Reply {
            id: Some(json!(2)),
            response: Response::Result(Reply::SourceTimes(SourceTimes {
                times: vec![
                    SourceTime {
                        source_time: 17.0,
                        hits: vec![SourceHit {
                            clip_id: "c1".to_owned(),
                            track_id: "T1".to_owned(),
                            timeline_time: 7.0,
                            clip_start: 0.0,
                            clip_end: 10.0,
                            hidden: false,
                            continued_by: Vec::new(),
                            run_end: None,
                        }],
                    },
                    SourceTime {
                        source_time: 30.5,
                        hits: Vec::new(),
                    },
                ],
            })),
        };
        assert_eq!(
            reply.to_value(),
            json!({
                "jsonrpc": "2.0",
                "id": 2,
                "result": { "times": [
                    { "sourceTime": 17.0, "hits": [{
                        "clipId": "c1", "trackId": "T1", "timelineTime": 7.0,
                        "clipStart": 0.0, "clipEnd": 10.0, "hidden": false
                    }] },
                    { "sourceTime": 30.5, "hits": [] }
                ] }
            })
        );
    }

    #[test]
    fn transcription_has_its_shape_on_the_wire() {
        use crate::message::{
            ApiError, SourceSegment, TranscriptionModels, TranscriptionStarted, TranscriptionState,
            TranscriptionStatus,
        };
        use crate::transcription::TranscriptionModel;

        let call = Call::parse(
            r#"{"jsonrpc":"2.0","id":3,"method":"transcription.start","params":{"path":"/p","mediaId":"m1","audioStream":2,"sourceStart":600,"duration":60.5,"model":"tiny","language":"zh"}}"#,
        )
        .expect("a call");
        assert_eq!(
            call.request,
            Request::TranscriptionStart {
                path: "/p".to_owned(),
                media_id: "m1".to_owned(),
                audio_stream: Some(2),
                source_start: Some(600.0),
                duration: Some(60.5),
                model: Some("tiny".to_owned()),
                language: Some("zh".to_owned()),
            }
        );
        for (line, request) in [
            (
                r#"{"method":"transcription.models"}"#,
                Request::TranscriptionModels,
            ),
            (
                r#"{"method":"transcription.start","path":"/p","mediaId":"m1"}"#,
                Request::TranscriptionStart {
                    path: "/p".to_owned(),
                    media_id: "m1".to_owned(),
                    audio_stream: None,
                    source_start: None,
                    duration: None,
                    model: None,
                    language: None,
                },
            ),
            (
                r#"{"method":"transcription.status"}"#,
                Request::TranscriptionStatus {
                    job: None,
                    from: None,
                },
            ),
            (
                r#"{"method":"transcription.status","job":"t2","from":80}"#,
                Request::TranscriptionStatus {
                    job: Some("t2".to_owned()),
                    from: Some(80),
                },
            ),
            (
                r#"{"method":"transcription.cancel"}"#,
                Request::TranscriptionCancel { job: None },
            ),
        ] {
            assert_eq!(
                Call::parse(line).expect("a call").request,
                request,
                "{line}"
            );
        }

        let result = |reply: Reply| {
            Message::Reply {
                id: Some(json!(3)),
                response: Response::Result(reply),
            }
            .to_value()["result"]
                .clone()
        };
        assert_eq!(
            result(Reply::TranscriptionModels(TranscriptionModels {
                models: vec![TranscriptionModel {
                    id: "tiny".to_owned(),
                    label: "Tiny (Multilingual)".to_owned(),
                    bytes: 77_691_713,
                    english_only: false,
                    installed: true,
                }],
                default_model: "large-v3-turbo-q8_0".to_owned(),
            })),
            json!({
                "models": [{
                    "id": "tiny", "label": "Tiny (Multilingual)", "bytes": 77_691_713,
                    "englishOnly": false, "installed": true
                }],
                "default": "large-v3-turbo-q8_0"
            })
        );
        assert_eq!(
            result(Reply::TranscriptionStarted(TranscriptionStarted {
                job: "t1".to_owned(),
                media_id: "m1".to_owned(),
                source_start: 600.0,
                duration: 60.5,
                model: "tiny".to_owned(),
                language: "zh".to_owned(),
            })),
            json!({
                "job": "t1", "mediaId": "m1", "sourceStart": 600.0, "duration": 60.5,
                "model": "tiny", "language": "zh"
            })
        );

        let finished = TranscriptionStatus {
            job: "t1".to_owned(),
            state: TranscriptionState::Finished,
            media_id: "m1".to_owned(),
            source_start: 600.0,
            duration: 60.5,
            model: "tiny".to_owned(),
            language: "zh".to_owned(),
            received: None,
            total: None,
            stage: None,
            done: None,
            segments: Some(vec![SourceSegment {
                source_start: 612.5,
                source_end: 615.0,
                text: "你好。".to_owned(),
            }]),
            count: Some(3),
            next: Some(1),
            error: None,
        };
        let job = json!({
            "job": "t1", "mediaId": "m1", "sourceStart": 600.0, "duration": 60.5,
            "model": "tiny", "language": "zh"
        });
        let with = |fields: Value| {
            let mut whole = job.clone();
            if let (Some(whole), Some(fields)) = (whole.as_object_mut(), fields.as_object()) {
                whole.extend(fields.clone());
            }
            whole
        };
        assert_eq!(
            result(Reply::Transcription(finished.clone())),
            with(json!({
                "state": "finished",
                "segments": [{ "sourceStart": 612.5, "sourceEnd": 615.0, "text": "你好。" }],
                "count": 3, "next": 1
            }))
        );
        let bare = TranscriptionStatus {
            segments: None,
            count: None,
            next: None,
            ..finished
        };
        assert_eq!(
            result(Reply::Transcription(TranscriptionStatus {
                state: TranscriptionState::Fetching,
                received: Some(512),
                total: Some(874_188_075),
                ..bare.clone()
            })),
            with(json!({ "state": "fetching", "received": 512, "total": 874_188_075 }))
        );
        assert_eq!(
            result(Reply::Transcription(TranscriptionStatus {
                state: TranscriptionState::Running,
                stage: Some("working".to_owned()),
                done: Some(0.25),
                ..bare.clone()
            })),
            with(json!({ "state": "running", "stage": "working", "done": 0.25 }))
        );
        assert_eq!(
            result(Reply::Transcription(TranscriptionStatus {
                state: TranscriptionState::Failed,
                error: Some(ApiError::failed("no source had the model")),
                ..bare.clone()
            })),
            with(json!({
                "state": "failed",
                "error": { "code": "failed", "message": "no source had the model" }
            }))
        );
        assert_eq!(
            result(Reply::Transcription(TranscriptionStatus {
                state: TranscriptionState::Cancelled,
                ..bare
            })),
            with(json!({ "state": "cancelled" }))
        );
    }

    #[test]
    fn jev_status_has_its_shape_on_the_wire() {
        use concat_host::jev::{Disabled, JevState, JevStatus, KeySource, Spend};

        for line in [
            r#"{"jsonrpc":"2.0","id":4,"method":"jev.status"}"#,
            r#"{"jsonrpc":"2.0","id":4,"method":"jev.status","params":{}}"#,
            r#"{"method":"jev.status"}"#,
        ] {
            assert_eq!(
                Call::parse(line).expect("a call").request,
                Request::JevStatus,
                "{line}"
            );
        }

        let status = |state: JevState, usage: Option<Spend>| {
            Message::Reply {
                id: Some(json!(4)),
                response: Response::Result(Reply::JevStatus(JevStatus {
                    state,
                    key_source: KeySource::Environment,
                    model: "jev-1.14.0".to_owned(),
                    usage,
                })),
            }
            .to_value()["result"]
                .clone()
        };
        assert_eq!(
            status(
                JevState::Disabled {
                    reason: Disabled::NoKey
                },
                Some(Spend {
                    month: "2026-11".to_owned(),
                    input_tokens: 0,
                    usd: 0.0,
                    budget_usd: 1.0,
                }),
            ),
            json!({
                "state": "disabled",
                "reason": "no_key",
                "keySource": "environment",
                "model": "jev-1.14.0",
                "usage": { "month": "2026-11", "inputTokens": 0, "usd": 0.0, "budgetUsd": 1.0 },
            })
        );
        assert_eq!(
            status(JevState::Enabled, None),
            json!({ "state": "enabled", "keySource": "environment", "model": "jev-1.14.0" })
        );
    }

    #[test]
    fn a_catalogue_search_has_its_shape_on_the_wire() {
        use crate::{Search, Searched};
        use concat_host::jev::{JevBand, JevJudgement};

        assert_eq!(
            Call::parse(r#"{"method":"catalogue.list","kind":"effect"}"#)
                .expect("a call")
                .request,
            Request::CatalogueList {
                kind: Some("effect".to_owned()),
                query: None
            }
        );
        assert_eq!(
            Call::parse(
                r#"{"jsonrpc":"2.0","id":5,"method":"catalogue.list","params":{"query":"馬賽克"}}"#
            )
            .expect("a call")
            .request,
            Request::CatalogueList {
                kind: None,
                query: Some("馬賽克".to_owned())
            }
        );
        let result = |jev: Searched| {
            Message::Reply {
                id: Some(json!(5)),
                response: Response::Result(Reply::Search(Search {
                    packages: Vec::new(),
                    jev,
                })),
            }
            .to_value()["result"]
                .clone()
        };
        assert_eq!(
            result(Searched::Ranked {
                model: "jev-1.14.0".to_owned(),
                judgement: JevJudgement {
                    decision: "no_match".to_owned(),
                    jev_confidence: 0.54,
                    jev_band: JevBand::Review,
                },
            }),
            json!({"packages": [], "jev": {"state": "ranked", "model": "jev-1.14.0",
                   "judgement": {"decision": "no_match", "jevConfidence": 0.54, "jevBand": "review"}}})
        );
        assert_eq!(
            result(Searched::Fallback {
                reason: "no_key".to_owned()
            }),
            json!({"packages": [], "jev": {"state": "fallback", "reason": "no_key"}})
        );
    }

    #[test]
    fn timeline_chapters_has_its_shape_on_the_wire() {
        let call = Call::parse(
            r#"{"jsonrpc":"2.0","id":5,"method":"timeline.chapters","params":{"path":"/p","timelineId":"tl2"}}"#,
        )
        .expect("a call");
        assert_eq!(
            call.request,
            Request::TimelineChapters {
                path: "/p".to_owned(),
                timeline_id: Some("tl2".to_owned()),
            }
        );
        let bare = Call::parse(r#"{"method":"timeline.chapters","path":"/p"}"#).expect("a call");
        assert_eq!(
            bare.request,
            Request::TimelineChapters {
                path: "/p".to_owned(),
                timeline_id: None,
            }
        );
    }

    /// A hit carries the clips that continue its clip only when there are
    /// some (time-mapping, "timeline.mapSourceTime request and reply").
    #[test]
    fn a_hit_names_the_clips_that_continue_it() {
        let hit = |continued_by: Vec<String>, run_end| SourceHit {
            clip_id: "c1".to_owned(),
            track_id: "T1".to_owned(),
            timeline_time: 3.0,
            clip_start: 0.0,
            clip_end: 5.0,
            hidden: false,
            continued_by,
            run_end,
        };
        let plain = serde_json::to_value(hit(Vec::new(), None)).expect("JSON");
        assert!(
            plain.get("continuedBy").is_none() && plain.get("runEnd").is_none(),
            "{plain}"
        );
        let run = serde_json::to_value(hit(vec!["c2".to_owned()], Some(10.0))).expect("JSON");
        assert_eq!(run["continuedBy"], json!(["c2"]));
        assert_eq!(run["runEnd"], json!(10.0));
        let back: SourceHit = serde_json::from_value(plain).expect("read back");
        assert!(back.continued_by.is_empty() && back.run_end.is_none());
    }
}
