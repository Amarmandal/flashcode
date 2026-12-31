//! A small MCP server that lets AI apps send quizzes and cards to the inbox.
//!
//! AI apps start this executable with `--mcp` and exchange one JSON-RPC message
//! per line over stdin and stdout. Nothing else may be printed to stdout.

use std::io::{BufRead, Write};
use std::path::Path;

use serde::{de::DeserializeOwned, Deserialize};
use serde_json::{json, Value};

use crate::commands::{CreateOptionPayload, CreateQuestionPayload, CreateQuizPayload};
use crate::card_inbox::{CardSet, CodeCard, Flashcard, LANGUAGES, MAX_CARDS};
use crate::inbox::{self, Draft, InboxItem};
use crate::quiz_inbox::{MAX_OPTIONS, MAX_QUESTIONS, MIN_OPTIONS};

/// Newest first; the first is offered when a client asks for one we do not know.
const PROTOCOL_VERSIONS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

const PARSE_ERROR: i64 = -32700;
const INVALID_REQUEST: i64 = -32600;
const METHOD_NOT_FOUND: i64 = -32601;
const INVALID_PARAMS: i64 = -32602;

/// Option IDs are left out because Flashcode assigns them.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct QuizInput {
    title: String,
    questions: Vec<QuestionInput>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct QuestionInput {
    question_type: String,
    question_text: String,
    options: Vec<OptionInput>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct OptionInput {
    option_text: String,
    is_correct: bool,
}

impl From<QuizInput> for CreateQuizPayload {
    fn from(input: QuizInput) -> Self {
        CreateQuizPayload {
            title: input.title.trim().to_string(),
            questions: input
                .questions
                .into_iter()
                .map(|question| CreateQuestionPayload {
                    question_type: question.question_type,
                    question_text: question.question_text.trim().to_string(),
                    options: question
                        .options
                        .into_iter()
                        .enumerate()
                        .map(|(index, option)| CreateOptionPayload {
                            option_id: option_id(index),
                            option_text: option.option_text.trim().to_string(),
                            is_correct: option.is_correct,
                        })
                        .collect(),
                })
                .collect(),
        }
    }
}

/// a to z like the quiz editor, then numbers. Validation rejects lists that long.
fn option_id(index: usize) -> String {
    match u8::try_from(index) {
        Ok(i) if i < 26 => char::from(b'a' + i).to_string(),
        _ => index.to_string(),
    }
}

/// Every tool only adds to the inbox.
fn annotations() -> Value {
    json!({
        "readOnlyHint": false,
        "destructiveHint": false,
        "idempotentHint": false,
        "openWorldHint": false
    })
}

fn deck_name_schema() -> Value {
    json!({
        "type": "string",
        "description": "The deck the user named, or else a short topic name. Only a suggestion: the user chooses the deck."
    })
}

fn add_quiz_tool() -> Value {
    json!({
        "name": "add_quiz",
        "title": "Add quiz to Flashcode",
        "description": "Send a finished quiz to the user's Flashcode app. It goes to an inbox where the user reviews it before it is saved, so call this once with the whole quiz. Write plain text, not Markdown; put math in LaTeX between $ signs. Make wrong options plausible and vary the position of the correct one.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "title": { "type": "string", "description": "Short quiz title" },
                "questions": {
                    "type": "array",
                    "minItems": 1,
                    "maxItems": MAX_QUESTIONS,
                    "items": {
                        "type": "object",
                        "properties": {
                            "questionType": {
                                "type": "string",
                                "enum": ["single-choice", "multiple-choice"],
                                "description": "single-choice has exactly one correct option; multiple-choice has one or more"
                            },
                            "questionText": { "type": "string" },
                            "options": {
                                "type": "array",
                                "minItems": MIN_OPTIONS,
                                "maxItems": MAX_OPTIONS,
                                "items": {
                                    "type": "object",
                                    "properties": {
                                        "optionText": { "type": "string" },
                                        "isCorrect": { "type": "boolean" }
                                    },
                                    "required": ["optionText", "isCorrect"]
                                }
                            }
                        },
                        "required": ["questionType", "questionText", "options"]
                    }
                }
            },
            "required": ["title", "questions"]
        },
        "annotations": annotations()
    })
}

fn add_flashcards_tool() -> Value {
    json!({
        "name": "add_flashcards",
        "title": "Add flashcards to Flashcode",
        "description": "Send finished question-and-answer flashcards to the user's Flashcode app. When the user asks for code cards, or wants to practice writing code, use add_code_cards instead. They go to an inbox where the user picks a deck and reviews them before they are saved, so call this once with all the cards. Test one idea per card, and make the front specific enough to have one clear answer. Put math in LaTeX between $ signs.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "deckName": deck_name_schema(),
                "cards": {
                    "type": "array",
                    "minItems": 1,
                    "maxItems": MAX_CARDS,
                    "items": {
                        "type": "object",
                        "properties": {
                            "front": { "type": "string", "description": "The question, as plain text without Markdown" },
                            "back": {
                                "type": "string",
                                "description": "A short answer. Only this Markdown works: `code`, ``` code blocks, **bold**, and lists starting with - or 1. HTML is shown as text."
                            }
                        },
                        "required": ["front", "back"]
                    }
                }
            },
            "required": ["deckName", "cards"]
        },
        "annotations": annotations()
    })
}

fn add_code_cards_tool() -> Value {
    json!({
        "name": "add_code_cards",
        "title": "Add code cards to Flashcode",
        "description": "Send finished code cards to the user's Flashcode app. The front asks for a piece of code, the user recalls it, and the back shows only code. They go to an inbox where the user picks a deck and reviews them before they are saved, so call this once with all the cards. Test one idea per card, keep the code short enough to recall, and make sure it is correct.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "deckName": deck_name_schema(),
                "cards": {
                    "type": "array",
                    "minItems": 1,
                    "maxItems": MAX_CARDS,
                    "items": {
                        "type": "object",
                        "properties": {
                            "front": { "type": "string", "description": "What to write, as plain text without Markdown or LaTeX, e.g. Reverse a list in place" },
                            "code": { "type": "string", "description": "Only the code, with line breaks and indentation, without a Markdown fence. Put any explanation in short code comments." },
                            "language": { "type": "string", "enum": LANGUAGES }
                        },
                        "required": ["front", "code", "language"]
                    }
                }
            },
            "required": ["deckName", "cards"]
        },
        "annotations": annotations()
    })
}

/// Checks the content and puts it in the inbox, or explains every problem to the AI.
fn send<T: InboxItem>(root: &Path, content: T) -> Result<Draft<T>, String> {
    content.validate().map_err(|problems| {
        format!("Nothing was added. Fix these problems and try again:\n- {}", problems.join("\n- "))
    })?;
    inbox::add(root, content)
}

fn parse<T: DeserializeOwned>(arguments: Value) -> Result<T, String> {
    serde_json::from_value(arguments)
        // Serde quotes the unexpected value, which can be the whole content.
        .map_err(|e| format!("The content does not match the expected format: {:.300}", e.to_string()))
}

fn add_quiz(root: &Path, arguments: Value) -> Result<String, String> {
    let quiz = send(root, CreateQuizPayload::from(parse::<QuizInput>(arguments)?))?.content;
    Ok(format!(
        "Sent \"{}\" ({} questions) to the Flashcode inbox. It is not saved yet: the user reviews it on the Quizzes page in Flashcode and clicks Add quiz.",
        quiz.title,
        quiz.questions.len()
    ))
}

fn add_flashcards(root: &Path, arguments: Value) -> Result<String, String> {
    let mut set: CardSet<Flashcard> = parse(arguments)?;
    set.deck_name = set.deck_name.trim().to_string();
    for card in &mut set.cards {
        card.front = card.front.trim().to_string();
        card.back = card.back.trim().to_string();
    }
    let count = send(root, set)?.content.cards.len();
    Ok(format!(
        "Sent {count} flashcards to the Flashcode inbox. They are not saved yet: the user opens the Flashcards page in Flashcode, picks a deck and adds them."
    ))
}

fn add_code_cards(root: &Path, arguments: Value) -> Result<String, String> {
    let mut set: CardSet<CodeCard> = parse(arguments)?;
    set.deck_name = set.deck_name.trim().to_string();
    for card in &mut set.cards {
        card.front = card.front.trim().to_string();
        card.language = card.language.trim().to_lowercase();
    }
    let count = send(root, set)?.content.cards.len();
    Ok(format!(
        "Sent {count} code cards to the Flashcode inbox. They are not saved yet: the user opens the Code decks page in Flashcode, picks a deck and adds them."
    ))
}

fn success(id: Value, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

fn failure(id: Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

fn initialize(params: &Value) -> Value {
    let requested = params["protocolVersion"].as_str().unwrap_or_default();
    let version = PROTOCOL_VERSIONS
        .into_iter()
        .find(|version| *version == requested)
        .unwrap_or(PROTOCOL_VERSIONS[0]);
    json!({
        "protocolVersion": version,
        "capabilities": { "tools": {} },
        "serverInfo": { "name": "flashcode", "title": "Flashcode", "version": env!("CARGO_PKG_VERSION") }
    })
}

/// Returns `None` for notifications, which must not be answered.
fn handle_message(root: &Path, line: &[u8]) -> Option<Value> {
    let Ok(message) = serde_json::from_slice::<Value>(line) else {
        return Some(failure(Value::Null, PARSE_ERROR, "Message is not valid UTF-8 JSON"));
    };
    let Some(method) = message["method"].as_str() else {
        return Some(failure(Value::Null, INVALID_REQUEST, "Message has no method"));
    };
    let id = message.get("id")?.clone();
    let params = &message["params"];

    Some(match method {
        "initialize" => success(id, initialize(params)),
        "ping" => success(id, json!({})),
        "tools/list" => success(id, json!({ "tools": [add_quiz_tool(), add_flashcards_tool(), add_code_cards_tool()] })),
        "tools/call" => {
            let arguments = params["arguments"].clone();
            let outcome = match params["name"].as_str() {
                Some("add_quiz") => add_quiz(root, arguments),
                Some("add_flashcards") => add_flashcards(root, arguments),
                Some("add_code_cards") => add_code_cards(root, arguments),
                _ => return Some(failure(id, INVALID_PARAMS, "Unknown tool")),
            };
            // Problems go back as a tool result, not a protocol error, so the AI can fix them.
            let (text, is_error) = match outcome {
                Ok(text) => (text, false),
                Err(text) => (text, true),
            };
            success(id, json!({ "content": [{ "type": "text", "text": text }], "isError": is_error }))
        }
        _ => failure(id, METHOD_NOT_FOUND, "Method not found"),
    })
}

fn serve(root: &Path, input: impl BufRead, mut output: impl Write) -> std::io::Result<()> {
    // Bytes, not `lines()`, which fails on text that is not UTF-8 and would end the connection.
    for line in input.split(b'\n') {
        let line = line?;
        if line.trim_ascii().is_empty() {
            continue;
        }
        if let Some(response) = handle_message(root, &line) {
            writeln!(output, "{response}")?;
            output.flush()?;
        }
    }
    Ok(())
}

pub fn run() -> Result<(), String> {
    let root = inbox::root()?;
    serve(&root, std::io::stdin().lock(), std::io::stdout().lock())
        .map_err(|e| format!("Connection to the AI app failed: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inbox::tests::TempInbox;

    fn call(root: &Path, tool: &str, arguments: Value) -> Value {
        let request = json!({
            "jsonrpc": "2.0", "id": 7, "method": "tools/call",
            "params": { "name": tool, "arguments": arguments }
        });
        handle_message(root, request.to_string().as_bytes()).unwrap()
    }

    fn arguments(second_is_correct: bool) -> Value {
        json!({
            "title": "Ownership",
            "questions": [{
                "questionType": "single-choice",
                "questionText": "What does a move do?",
                "options": [
                    { "optionText": "Transfers ownership", "isCorrect": true },
                    { "optionText": "Copies the heap data", "isCorrect": second_is_correct }
                ]
            }]
        })
    }

    #[test]
    fn answers_requests_line_by_line_and_ignores_notifications() {
        let inbox = TempInbox::new();
        let input = concat!(
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}"#, "\n",
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#, "\n\n",
            r#"{"jsonrpc":"2.0","id":"two","method":"tools/list"}"#, "\n",
            r#"{"jsonrpc":"2.0","id":3,"method":"resources/list"}"#, "\n",
            "not json\n",
        );
        let mut output = Vec::new();
        serve(&inbox.0, input.as_bytes(), &mut output).unwrap();

        let replies: Vec<Value> = String::from_utf8(output)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        assert_eq!(replies.len(), 4);
        assert_eq!(replies[0]["result"]["protocolVersion"], "2025-06-18");
        assert_eq!(replies[1]["id"], "two");
        assert_eq!(replies[1]["result"]["tools"][0]["name"], "add_quiz");
        assert_eq!(replies[2]["error"]["code"], METHOD_NOT_FOUND);
        assert_eq!(replies[3]["error"]["code"], PARSE_ERROR);
    }

    #[test]
    fn keeps_running_after_a_badly_encoded_message() {
        let inbox = TempInbox::new();
        let input = [
            &b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\",\"params\":{\"text\":\"\xff\"}}\n"[..],
            b"\xff\xfe\n \r\n",
            b"{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"ping\"}\r\n",
        ]
        .concat();
        let mut output = Vec::new();
        serve(&inbox.0, &input[..], &mut output).unwrap();

        let replies: Vec<Value> = serde_json::Deserializer::from_slice(&output)
            .into_iter()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(replies.len(), 3);
        assert_eq!(replies[0]["error"]["code"], PARSE_ERROR);
        assert_eq!(replies[1]["error"]["code"], PARSE_ERROR);
        assert_eq!(replies[2], success(json!(2), json!({})));
    }

    #[test]
    fn offers_the_newest_version_to_unknown_clients() {
        let result = initialize(&json!({ "protocolVersion": "2099-01-01" }));
        assert_eq!(result["protocolVersion"], PROTOCOL_VERSIONS[0]);
    }

    #[test]
    fn a_valid_quiz_reaches_the_inbox_with_option_ids() {
        let inbox = TempInbox::new();
        let reply = call(&inbox.0, "add_quiz", arguments(false));
        assert_eq!(reply["result"]["isError"], false);

        let drafts = inbox::list::<CreateQuizPayload>(&inbox.0).unwrap();
        assert_eq!(drafts.len(), 1);
        let options = &drafts[0].content.questions[0].options;
        assert_eq!(options[0].option_id, "a");
        assert_eq!(options[1].option_id, "b");
    }

    #[test]
    fn a_bad_quiz_is_explained_and_not_stored() {
        let inbox = TempInbox::new();
        let two_correct = call(&inbox.0, "add_quiz", arguments(true));
        assert_eq!(two_correct["result"]["isError"], true);
        let text = two_correct["result"]["content"][0]["text"].as_str().unwrap();
        assert!(text.contains("Question 1"), "{text}");

        let wrong_shape = call(&inbox.0, "add_quiz", json!({ "title": "No questions" }));
        assert_eq!(wrong_shape["result"]["isError"], true);
        assert!(inbox::list::<CreateQuizPayload>(&inbox.0).unwrap().is_empty());
    }

    #[test]
    fn flashcards_are_trimmed_checked_and_stored() {
        let inbox = TempInbox::new();
        let card = |front: &str| json!({ "front": front, "back": " It moves ownership. " });

        let repeated = json!({ "deckName": "Rust", "cards": [card("What is a move?"), card(" What is a move? ")] });
        let reply = call(&inbox.0, "add_flashcards", repeated);
        assert_eq!(reply["result"]["isError"], true);
        assert!(inbox::list::<CardSet<Flashcard>>(&inbox.0).unwrap().is_empty());

        let good = json!({ "deckName": " Rust ", "cards": [card(" What is a move? ")] });
        assert_eq!(call(&inbox.0, "add_flashcards", good)["result"]["isError"], false);
        let drafts = inbox::list::<CardSet<Flashcard>>(&inbox.0).unwrap();
        assert_eq!(drafts[0].content.deck_name, "Rust");
        assert_eq!(drafts[0].content.cards[0].front, "What is a move?");
        assert_eq!(drafts[0].content.cards[0].back, "It moves ownership.");
        assert!(inbox::list::<CreateQuizPayload>(&inbox.0).unwrap().is_empty());
    }

    #[test]
    fn code_cards_keep_their_indentation() {
        let inbox = TempInbox::new();
        let cards = |language: &str| {
            json!({ "deckName": "Python", "cards": [{ "front": " Loop ", "code": "    for x in xs:\n        print(x)", "language": language }] })
        };

        let refused = call(&inbox.0, "add_code_cards", cards("cobol"));
        assert_eq!(refused["result"]["isError"], true);
        assert!(refused["result"]["content"][0]["text"].as_str().unwrap().contains("python"));

        assert_eq!(call(&inbox.0, "add_code_cards", cards("Python"))["result"]["isError"], false);
        let drafts = inbox::list::<CardSet<CodeCard>>(&inbox.0).unwrap();
        let card = &drafts[0].content.cards[0];
        assert_eq!((card.front.as_str(), card.language.as_str()), ("Loop", "python"));
        assert_eq!(card.code, "    for x in xs:\n        print(x)");
    }

    #[test]
    fn unknown_tools_are_refused() {
        let inbox = TempInbox::new();
        assert_eq!(call(&inbox.0, "delete_deck", json!({}))["error"]["code"], INVALID_PARAMS);
    }
}
