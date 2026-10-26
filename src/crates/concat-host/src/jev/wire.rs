// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! What goes over the wire to Jev and what comes back: a request, written
//! in the order its caller gave it, and a response, read into typed
//! answers.

use serde::ser::{Serialize, SerializeMap, Serializer};

use super::Unavailable;

/// One call to Jev: the state it reads and the questions it answers.
///
/// Both are lists rather than maps and go out in the order given, since
/// Jev leans toward what comes first and the caller is the one who knows
/// what that should be. A value inside a state field goes out as
/// `serde_json` writes it, with an object's keys in alphabetical order; a
/// caller that needs an order there sends an array.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct JevRequest {
    /// The facts Jev reads, field by field.
    pub state: Vec<(String, serde_json::Value)>,
    /// The questions, each under the id its answer comes back under. The ids
    /// are distinct.
    pub questions: Vec<(String, Question)>,
}

/// A question for Jev.
#[derive(Clone, Debug, PartialEq)]
pub enum Question {
    /// Whether something holds, answered with the probability that it does.
    Noul {
        /// What to judge.
        instructions: String,
        /// What yes and no mean, where the instructions leave it open.
        criteria: Option<NoulCriteria>,
    },
    /// Which of a set of options, answered with the one chosen and the
    /// probability of each.
    Choice {
        /// What to choose.
        instructions: String,
        /// The options in the order Jev reads them, each with a description
        /// of what it covers, or none.
        options: Vec<(String, Option<String>)>,
    },
}

/// What yes and no mean for a [`Question::Noul`].
#[derive(Clone, Debug, PartialEq)]
pub struct NoulCriteria {
    /// What a yes means.
    pub yes: String,
    /// What a no means.
    pub no: String,
}

/// What Jev answered.
#[derive(Clone, Debug, PartialEq)]
pub struct JevReply {
    /// The model that answered, as the response names it, with the key
    /// replaced by `***` wherever it appears and cut to at most 100
    /// characters.
    pub model: String,
    /// The answers, in the order the request asked the questions.
    pub answers: Vec<(String, Answer)>,
    /// The input tokens the call was billed for. Output is free.
    pub input_tokens: u64,
    /// How long the call took, in seconds: from the moment it was made,
    /// waits for a place and to retry included.
    pub seconds: f64,
}

/// One answer from Jev.
#[derive(Clone, Debug, PartialEq)]
pub enum Answer {
    /// A Noul's answer.
    Noul {
        /// The probability that the answer is yes.
        yes: f64,
    },
    /// A Choice's answer.
    Choice {
        /// The option chosen.
        choice: String,
        /// The API's `confidence`: how concentrated the probabilities are,
        /// which is not how likely the choice is; for that, see
        /// [`Answer::jev_confidence`].
        confidence: f64,
        /// The probability of each option, in the order the question gave
        /// the options.
        probabilities: Vec<(String, f64)>,
    },
}

impl Answer {
    /// The answer's `jevConfidence`: the probability of yes for a Noul, and
    /// of the chosen option for a Choice. Not the API's `confidence`.
    pub fn jev_confidence(&self) -> f64 {
        match self {
            Answer::Noul { yes } => *yes,
            Answer::Choice {
                choice,
                probabilities,
                ..
            } => probabilities
                .iter()
                .find(|(option, _)| option == choice)
                .map_or(0.0, |(_, probability)| *probability),
        }
    }
}

/// The body of `request` for `model`, with its fields, questions and options
/// in the order the request gives them. Written straight to bytes: going
/// through a `serde_json::Value` would put every object's keys in
/// alphabetical order, as this workspace's `serde_json` keeps them.
pub(crate) fn body(model: &str, request: &JevRequest) -> Vec<u8> {
    // Strings and JSON values under string keys, written to memory: there
    // is nothing here that can fail.
    serde_json::to_vec(&Body { model, request }).expect("a request is always JSON")
}

/// The reply in the response `body` to `request`, with no duration yet.
///
/// `malformed` when the response does not name its model and its input
/// tokens, lacks an answer to a question asked, answers with another type,
/// chooses an option that was not offered, or gives something other than a
/// number where a probability belongs. Whatever it adds beyond that - an
/// answer to nothing asked, a field of a later API - is left unread.
pub(crate) fn reply(body: &[u8], request: &JevRequest) -> Result<JevReply, Unavailable> {
    read_reply(body, request).ok_or(Unavailable::Malformed)
}

/// The names of the models a `GET /v1/models` response lists, in its
/// order. An entry without a name is passed over; a response without the
/// list is not one.
pub(crate) fn models(body: &[u8]) -> Option<Vec<String>> {
    let response: serde_json::Value = serde_json::from_slice(body).ok()?;
    let listed = response.get("models")?.as_array()?;
    Some(
        listed
            .iter()
            .filter_map(|model| model.get("name")?.as_str().map(str::to_owned))
            .collect(),
    )
}

/// The input tokens the response `body` was billed for, and the model it
/// names, when it says. Read apart from the answers, so that a call is
/// counted against the budget even when its answers cannot be read.
pub(crate) fn billed(body: &[u8]) -> Option<(Option<String>, u64)> {
    let response: serde_json::Value = serde_json::from_slice(body).ok()?;
    let tokens = response.get("usage")?.get("input_tokens")?.as_u64()?;
    let model = response
        .get("model")
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned);
    Some((model, tokens))
}

fn read_reply(body: &[u8], request: &JevRequest) -> Option<JevReply> {
    let response: serde_json::Value = serde_json::from_slice(body).ok()?;
    let model = response.get("model")?.as_str()?.to_owned();
    let given = response.get("answers")?.as_object()?;
    let answers = request
        .questions
        .iter()
        .map(|(id, question)| Some((id.clone(), read_answer(given.get(id)?, question)?)))
        .collect::<Option<Vec<_>>>()?;
    let input_tokens = response.get("usage")?.get("input_tokens")?.as_u64()?;
    Some(JevReply {
        model,
        answers,
        input_tokens,
        seconds: 0.0,
    })
}

/// `given` read as the answer to `question`.
fn read_answer(given: &serde_json::Value, question: &Question) -> Option<Answer> {
    let kind = given.get("type")?.as_str()?;
    match question {
        Question::Noul { .. } => {
            if kind != "noul" {
                return None;
            }
            Some(Answer::Noul {
                yes: given.get("noul")?.as_f64()?,
            })
        }
        Question::Choice { options, .. } => {
            if kind != "choice" {
                return None;
            }
            let choice = given.get("choice")?.as_str()?;
            if !options.iter().any(|(option, _)| option == choice) {
                return None;
            }
            let confidence = given.get("confidence")?.as_f64()?;
            let probabilities = given.get("probabilities")?.as_object()?;
            let probabilities = options
                .iter()
                .map(|(option, _)| Some((option.clone(), probabilities.get(option)?.as_f64()?)))
                .collect::<Option<Vec<_>>>()?;
            Some(Answer::Choice {
                choice: choice.to_owned(),
                confidence,
                probabilities,
            })
        }
    }
}

/// A request as Jev reads it.
struct Body<'a> {
    model: &'a str,
    request: &'a JevRequest,
}

impl Serialize for Body<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut body = serializer.serialize_map(Some(3))?;
        body.serialize_entry("model", self.model)?;
        body.serialize_entry("state", &InOrder(&self.request.state))?;
        body.serialize_entry("questions", &Questions(&self.request.questions))?;
        body.end()
    }
}

/// Pairs written as one JSON object, in their order.
struct InOrder<'a, V>(&'a [(String, V)]);

impl<V: Serialize> Serialize for InOrder<'_, V> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.0.len()))?;
        for (key, value) in self.0 {
            map.serialize_entry(key, value)?;
        }
        map.end()
    }
}

/// The questions, written as one JSON object in their order.
struct Questions<'a>(&'a [(String, Question)]);

impl Serialize for Questions<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.0.len()))?;
        for (id, question) in self.0 {
            map.serialize_entry(id, &Asked(question))?;
        }
        map.end()
    }
}

/// A question as Jev reads it. A wrapper, so that how a question is
/// written stays this module's business and not a promise of the type.
struct Asked<'a>(&'a Question);

impl Serialize for Asked<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(None)?;
        match self.0 {
            Question::Noul {
                instructions,
                criteria,
            } => {
                map.serialize_entry("type", "noul")?;
                map.serialize_entry("instructions", instructions)?;
                if let Some(criteria) = criteria {
                    map.serialize_entry("criteria", &YesNo(criteria))?;
                }
            }
            Question::Choice {
                instructions,
                options,
            } => {
                map.serialize_entry("type", "choice")?;
                map.serialize_entry("instructions", instructions)?;
                map.serialize_entry("criteria", &InOrder(options))?;
            }
        }
        map.end()
    }
}

/// A Noul's criteria as Jev reads them: under `true` and `false`.
struct YesNo<'a>(&'a NoulCriteria);

impl Serialize for YesNo<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(2))?;
        map.serialize_entry("true", &self.0.yes)?;
        map.serialize_entry("false", &self.0.no)?;
        map.end()
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use serde_json::json;

    /// A search like the spike's, with its fields and options in an order
    /// that is not alphabetical.
    pub(crate) fn search() -> JevRequest {
        JevRequest {
            state: vec![
                (
                    "context".to_owned(),
                    json!("A video editor's effect library."),
                ),
                ("search".to_owned(), json!("模糊轉場")),
                ("catalogue".to_owned(), json!(["Zoom", "Blur", "Fade"])),
            ],
            questions: vec![
                (
                    "best".to_owned(),
                    Question::Choice {
                        instructions: "Which effect gives the result the search asks for?"
                            .to_owned(),
                        options: vec![
                            (
                                "zoom".to_owned(),
                                Some("Pushes into the next shot.".to_owned()),
                            ),
                            ("blur".to_owned(), None),
                            (
                                "fade".to_owned(),
                                Some("Dissolves through black.".to_owned()),
                            ),
                        ],
                    },
                ),
                (
                    "exists".to_owned(),
                    Question::Noul {
                        instructions: "Does any effect give the result the search asks for?"
                            .to_owned(),
                        criteria: Some(NoulCriteria {
                            yes: "One of them does.".to_owned(),
                            no: "None of them does.".to_owned(),
                        }),
                    },
                ),
            ],
        }
    }

    /// The body of [`search`], byte for byte.
    pub(crate) const SEARCH_BODY: &str = concat!(
        r#"{"model":"jev-1.14.0","#,
        r#""state":{"context":"A video editor's effect library.","search":"模糊轉場","#,
        r#""catalogue":["Zoom","Blur","Fade"]},"#,
        r#""questions":{"best":{"type":"choice","#,
        r#""instructions":"Which effect gives the result the search asks for?","#,
        r#""criteria":{"zoom":"Pushes into the next shot.","blur":null,"#,
        r#""fade":"Dissolves through black."}},"#,
        r#""exists":{"type":"noul","#,
        r#""instructions":"Does any effect give the result the search asks for?","#,
        r#""criteria":{"true":"One of them does.","false":"None of them does."}}}}"#,
    );

    #[test]
    fn the_callers_order_reaches_the_wire() {
        let body = String::from_utf8(body("jev-1.14.0", &search())).expect("UTF-8");
        assert_eq!(body, SEARCH_BODY);
        // And it reads back whole.
        let read: serde_json::Value = serde_json::from_str(&body).expect("JSON");
        assert_eq!(read["model"], "jev-1.14.0");
        assert_eq!(read["state"]["search"], "模糊轉場");
        assert_eq!(read["questions"]["best"]["criteria"]["blur"], json!(null));
        assert_eq!(
            read["questions"]["exists"]["criteria"]["false"],
            "None of them does."
        );
    }

    #[test]
    fn a_noul_without_criteria_sends_none() {
        let request = JevRequest {
            state: Vec::new(),
            questions: vec![(
                "urgent".to_owned(),
                Question::Noul {
                    instructions: "Is it urgent?".to_owned(),
                    criteria: None,
                },
            )],
        };
        assert_eq!(
            String::from_utf8(body("jev-1.13.0", &request)).expect("UTF-8"),
            r#"{"model":"jev-1.13.0","state":{},"questions":{"urgent":{"type":"noul","instructions":"Is it urgent?"}}}"#
        );
    }

    /// A filter search asking a Choice and a Noul, as the spec's example
    /// table has them.
    fn warm_or_cool() -> JevRequest {
        JevRequest {
            state: vec![("search".to_owned(), json!("讓畫面暖一點"))],
            questions: vec![
                (
                    "best".to_owned(),
                    Question::Choice {
                        instructions: "Which filter gives the result the search asks for?"
                            .to_owned(),
                        options: vec![("warm".to_owned(), None), ("cool".to_owned(), None)],
                    },
                ),
                (
                    "exists".to_owned(),
                    Question::Noul {
                        instructions: "Does any filter give the result the search asks for?"
                            .to_owned(),
                        criteria: None,
                    },
                ),
            ],
        }
    }

    /// Jev's answer to [`warm_or_cool`], as the table gives it.
    fn warm() -> serde_json::Value {
        json!({
            "model": "jev-1.14.0",
            "answers": {
                "exists": {"type": "noul", "noul": 0.22},
                "best": {
                    "type": "choice",
                    "choice": "warm",
                    "confidence": 0.4,
                    "probabilities": {"cool": 0.3, "warm": 0.7}
                }
            },
            "usage": {"input_tokens": 2563, "output_tokens": 0}
        })
    }

    fn read(response: &serde_json::Value) -> Result<JevReply, Unavailable> {
        reply(response.to_string().as_bytes(), &warm_or_cool())
    }

    #[test]
    fn a_choice_and_a_noul_are_read_with_their_jev_confidence() {
        let reply = read(&warm()).expect("read");
        assert_eq!(reply.model, "jev-1.14.0");
        assert_eq!(reply.input_tokens, 2563);
        // In the order asked, the options in the order offered.
        assert_eq!(
            reply.answers,
            vec![
                (
                    "best".to_owned(),
                    Answer::Choice {
                        choice: "warm".to_owned(),
                        confidence: 0.4,
                        probabilities: vec![("warm".to_owned(), 0.7), ("cool".to_owned(), 0.3)],
                    }
                ),
                ("exists".to_owned(), Answer::Noul { yes: 0.22 }),
            ]
        );
        assert_eq!(reply.answers[0].1.jev_confidence(), 0.7);
        assert_eq!(reply.answers[1].1.jev_confidence(), 0.22);
    }

    #[test]
    fn the_answering_model_is_reported() {
        let mut response = warm();
        response["model"] = json!("jev-1.14.1");
        assert_eq!(read(&response).expect("read").model, "jev-1.14.1");
    }

    /// What a later API might add is left unread.
    #[test]
    fn the_models_listed_are_read_by_name() {
        let listed = r#"{"models":[
            {"name":"jev-latest","description":"…","release_date":"2026-10-14"},
            {"description":"no name"},
            {"name":"jev-1.14.0"}
        ]}"#;
        assert_eq!(
            models(listed.as_bytes()),
            Some(vec!["jev-latest".to_owned(), "jev-1.14.0".to_owned()])
        );
        assert_eq!(models(br#"{"models":[]}"#), Some(Vec::new()));
        for unlisted in ["{}", r#"{"models":{}}"#, "not json"] {
            assert_eq!(models(unlisted.as_bytes()), None, "{unlisted}");
        }
    }

    #[test]
    fn what_was_not_asked_is_left_unread() {
        let mut response = warm();
        response["answers"]["other"] = json!({"type": "score", "score": 3});
        response["answers"]["best"]["probabilities"]["sepia"] = json!(0.0);
        response["answers"]["best"]["rationale"] = json!("warmer light");
        response["request_id"] = json!("req_1");
        assert_eq!(read(&response), read(&warm()));
    }

    /// Each way of not answering what was asked.
    #[test]
    fn a_reply_that_does_not_answer_what_was_asked_is_malformed() {
        let breaks: [fn(&mut serde_json::Value); 9] = [
            |r| {
                r["answers"]
                    .as_object_mut()
                    .expect("answers")
                    .remove("exists");
            },
            |r| {
                r["answers"]["exists"] = json!({
                    "type": "choice", "choice": "warm", "confidence": 1.0,
                    "probabilities": {"warm": 1.0, "cool": 0.0}
                });
            },
            |r| r["answers"]["exists"]["noul"] = json!("0.22"),
            |r| r["answers"]["best"]["choice"] = json!("sepia"),
            |r| {
                r["answers"]["best"]["probabilities"]
                    .as_object_mut()
                    .expect("probabilities")
                    .remove("cool");
            },
            |r| r["answers"]["best"]["confidence"] = json!(null),
            |r| {
                r["usage"]
                    .as_object_mut()
                    .expect("usage")
                    .remove("input_tokens");
            },
            |r| {
                r.as_object_mut().expect("a response").remove("model");
            },
            |r| *r = json!("not an answer"),
        ];
        for (case, broken) in breaks.iter().enumerate() {
            let mut response = warm();
            broken(&mut response);
            assert_eq!(read(&response), Err(Unavailable::Malformed), "case {case}");
        }
        assert_eq!(
            reply(b"<html>not json</html>", &warm_or_cool()),
            Err(Unavailable::Malformed)
        );
    }

    /// Only the top level is the caller's order; inside a field, an object
    /// is written as `serde_json` writes it.
    #[test]
    fn a_nested_object_keeps_serde_jsons_order() {
        let request = JevRequest {
            state: vec![("clip".to_owned(), json!({"zeta": 1, "alpha": 2}))],
            questions: Vec::new(),
        };
        assert_eq!(
            String::from_utf8(body("jev-1.14.0", &request)).expect("UTF-8"),
            r#"{"model":"jev-1.14.0","state":{"clip":{"alpha":2,"zeta":1}},"questions":{}}"#
        );
    }
}
