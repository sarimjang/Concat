// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The MCP server as an agent meets it: a process spoken to over its
//! standard input and output, from the handshake through edits, a frame
//! and an export to the end of the session - headless, and through a
//! running server as the window's Automation page runs one.

use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

use serde_json::{Value, json};

/// The server process and its two pipes.
struct Agent {
    child: Child,
    input: ChildStdin,
    lines: mpsc::Receiver<Value>,
    next: i64,
}

impl Agent {
    /// The MCP server with a scratch folder for a home, so it reads and
    /// writes nowhere real.
    fn spawn(home: &Path, mode: &str, extra: &[(&str, String)]) -> Agent {
        Self::spawn_with_log(home, mode, extra, None)
    }

    fn spawn_with_log(
        home: &Path,
        mode: &str,
        extra: &[(&str, String)],
        log: Option<&Path>,
    ) -> Agent {
        let mut command = Command::new(env!("CARGO_BIN_EXE_concat-mcp"));
        command
            .arg(mode)
            .env("HOME", home)
            .env("USERPROFILE", home)
            .env("APPDATA", home.join("AppData"))
            .env("LOCALAPPDATA", home.join("LocalAppData"))
            .env("XDG_CONFIG_HOME", home.join(".config"))
            .env("XDG_DATA_HOME", home.join(".local/share"))
            .env_remove("CONCAT_API_ADDRESS")
            .env_remove("CONCAT_API_TOKEN")
            .env_remove("CONCAT_MCP_ROOTS")
            .env_remove("CONCAT_JEV_API_KEY")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit());
        for (key, value) in extra {
            command.env(key, value);
        }
        if let Some(path) = log {
            command.stderr(Stdio::from(
                std::fs::File::create(path).expect("scratch log"),
            ));
        }
        let mut child = command.spawn().expect("the MCP server starts");
        let input = child.stdin.take().expect("stdin");
        let output: ChildStdout = child.stdout.take().expect("stdout");
        let (send, lines) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(output).lines() {
                let Ok(line) = line else { return };
                let value: Value = serde_json::from_str(&line)
                    .unwrap_or_else(|_| panic!("stdout carries only JSON-RPC: {line:?}"));
                if send.send(value).is_err() {
                    return;
                }
            }
        });
        Agent {
            child,
            input,
            lines,
            next: 1,
        }
    }

    fn send(&mut self, message: &Value) {
        writeln!(self.input, "{message}").expect("writes");
        self.input.flush().expect("flushes");
    }

    fn line(&self) -> Value {
        self.lines
            .recv_timeout(Duration::from_secs(120))
            .expect("the server answers")
    }

    /// A request, and every line up to its answer: the notifications on
    /// the way, then the answer.
    fn ask(&mut self, method: &str, params: Value) -> (Vec<Value>, Value) {
        let id = self.next;
        self.next += 1;
        self.send(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
        let mut notes = Vec::new();
        loop {
            let line = self.line();
            if line.get("id") == Some(&json!(id)) {
                return (notes, line);
            }
            notes.push(line);
        }
    }

    /// A tool's result: its structured content when it has some, its text
    /// otherwise. Fails on a protocol error.
    fn tool(&mut self, name: &str, arguments: Value) -> Value {
        let (_, reply) = self.ask(
            "tools/call",
            json!({ "name": name, "arguments": arguments }),
        );
        let result = reply
            .get("result")
            .unwrap_or_else(|| panic!("{name}: {reply}"))
            .clone();
        assert_eq!(result["isError"], false, "{name}: {result}");
        result
    }

    /// Closes the server's input and waits for it to go.
    fn end(mut self) {
        drop(self.input);
        for _ in 0..200 {
            if let Ok(Some(status)) = self.child.try_wait() {
                assert!(status.success(), "{status}");
                return;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        let _ = self.child.kill();
        panic!("the server did not exit when its input closed");
    }
}

#[test]
fn an_agent_edits_previews_and_exports_a_project_headless() {
    let scratch = tempfile::tempdir().expect("scratch");
    let home = scratch.path();
    let mut agent = Agent::spawn(home, "headless", &[]);

    let (_, welcome) = agent.ask(
        "initialize",
        json!({
            "protocolVersion": "2025-06-18",
            "capabilities": {},
            "clientInfo": { "name": "e2e", "version": "1" },
        }),
    );
    let welcome = &welcome["result"];
    assert_eq!(welcome["protocolVersion"], "2025-06-18");
    assert_eq!(welcome["serverInfo"]["name"], "concat");
    assert!(welcome["capabilities"]["tools"].is_object());
    assert!(
        welcome["instructions"]
            .as_str()
            .is_some_and(|text| text.contains("project"))
    );
    agent.send(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));

    let (_, listed) = agent.ask("tools/list", json!({}));
    let tools = listed["result"]["tools"].as_array().expect("tools");
    for name in [
        "project_create",
        "edit_apply",
        "title_add",
        "preview_frame",
        "export_wait",
    ] {
        let tool = tools
            .iter()
            .find(|tool| tool["name"] == name)
            .unwrap_or_else(|| panic!("no {name}"));
        assert_eq!(tool["inputSchema"]["type"], "object");
    }

    let version = agent.tool("concat_version", json!({}));
    assert_eq!(version["structuredContent"]["mcp"]["mode"], "headless");
    // Decoding as the window does, with no settings pane to turn it on
    // (concat-egy.1.3); Linux has no default device.
    let capabilities = version["structuredContent"]["capabilities"].to_string();
    assert_eq!(
        capabilities.contains("\"hardware-decode\""),
        concat_media::HwDevice::platform_default().is_some(),
        "{capabilities}"
    );

    let created = agent.tool(
        "project_create",
        json!({
            "location": home.to_string_lossy(),
            "name": "Agent Cut",
            "video": { "width": 320, "height": 180, "rateNum": 30, "rateDen": 1 },
        }),
    );
    assert_eq!(created["structuredContent"]["project"]["name"], "Agent Cut");
    let path = home.join("Agent Cut").to_string_lossy().into_owned();

    // A size change keeps the canvas colour and colour space it does not
    // mention (concat-egy.13): they were reset to black and SDR.
    agent.tool(
        "project_set_video",
        json!({ "path": path, "video": { "width": 320, "height": 180, "rateNum": 30, "rateDen": 1, "canvas": "#336699" } }),
    );
    agent.tool(
        "project_set_video",
        json!({ "path": path, "video": { "width": 640, "height": 360, "rateNum": 30, "rateDen": 1 } }),
    );
    let got = agent.tool("project_get", json!({ "path": path }));
    let video = got["structuredContent"]["project"]["timelines"][0]["video"].clone();
    assert_eq!(video["width"], 640, "{video}");
    assert_eq!(video["canvas"], "#336699", "{video}");
    agent.tool(
        "project_set_video",
        json!({ "path": path, "video": { "width": 320, "height": 180, "rateNum": 30, "rateDen": 1 } }),
    );

    let titled = agent.tool(
        "title_add",
        json!({
            "path": path,
            "start": 0.0,
            "duration": 1.0,
            "above": true,
            "style": { "content": "Hello, agent", "background": "#202020ff" },
        }),
    );
    let title = titled["structuredContent"]["createdId"].clone();
    assert!(title.is_string(), "{titled}");

    // "agent" in yellow, and the summary says which words wear what.
    let styled = agent.tool(
        "title_style_words",
        json!({
            "path": path,
            "clipId": title,
            "start": 7,
            "end": 12,
            "patch": { "color": "#ffd400" },
        }),
    );
    let clips = styled["structuredContent"]["timeline"]["clips"]
        .as_array()
        .expect("clips");
    let runs = clips
        .iter()
        .find(|clip| clip["id"] == title)
        .map(|clip| clip["textRuns"].clone())
        .expect("the title");
    assert_eq!(
        runs,
        json!([{ "start": 7, "end": 12, "color": "#ffd400" }]),
        "{styled}"
    );

    let captioned = agent.tool(
        "captions_add",
        json!({
            "path": path,
            "captions": [
                { "start": 0.0, "end": 0.5, "text": "one" },
                { "start": 0.5, "end": 1.0, "text": "two" },
            ],
        }),
    );
    assert_eq!(captioned["structuredContent"]["canUndo"], true);

    let keyed = agent.tool(
        "keyframe_set",
        json!({ "path": path, "clipId": title, "property": "opacity", "at": 1.0, "value": 0.25 }),
    );
    let read = agent.tool("timeline_read", json!({ "path": path }));
    let clips = read["structuredContent"]["timeline"]["clips"]
        .as_array()
        .expect("clips")
        .clone();
    assert_eq!(clips.len(), 3, "{read}");
    let first = clips
        .iter()
        .find(|clip| clip["id"] == title)
        .expect("the title");
    assert_eq!(first["text"], "Hello, agent");
    assert_eq!(first["keyframed"], json!(["opacity"]));
    assert_eq!(
        keyed["structuredContent"]["timeline"],
        read["structuredContent"]["timeline"]
    );
    // Linkage, on by default, is in the summary, and so is turning it off.
    let timeline = &read["structuredContent"]["timeline"];
    assert_eq!(timeline["linkage"], true, "{read}");
    let unlinked = agent.tool(
        "timeline_linkage",
        json!({ "path": path, "timelineId": timeline["id"], "on": false }),
    );
    assert_eq!(
        unlinked["structuredContent"]["timeline"]["linkage"], false,
        "{unlinked}"
    );
    let reread = agent.tool("timeline_read", json!({ "path": path }));
    assert_eq!(reread["structuredContent"]["timeline"]["linkage"], false);
    // Turning it off is one undoable step, so the edits below see it on.
    let relinked = agent.tool("edit_undo", json!({ "path": path }));
    assert_eq!(relinked["structuredContent"]["timeline"]["linkage"], true);

    // A wrong argument is the agent's to correct: a tool error, not a
    // protocol one.
    let (_, wrong) = agent.ask(
        "tools/call",
        json!({ "name": "clip_speed", "arguments": { "path": path, "clipId": title, "speed": "fast" } }),
    );
    assert_eq!(wrong["result"]["isError"], true, "{wrong}");
    let (_, unknown) = agent.ask(
        "tools/call",
        json!({ "name": "make_it_pop", "arguments": {} }),
    );
    assert_eq!(unknown["error"]["code"], -32602);

    let undone = agent.tool("edit_undo", json!({ "path": path }));
    let after_undo = undone["structuredContent"]["timeline"]["clips"]
        .as_array()
        .and_then(|clips| clips.iter().find(|clip| clip["id"] == title))
        .expect("the title")
        .clone();
    assert!(
        after_undo.get("keyframed").is_none(),
        "the key is undone: {after_undo}"
    );

    let frame = agent.tool("preview_frame", json!({ "path": path, "time": 0.25 }));
    let image = &frame["content"][0];
    assert_eq!(image["type"], "image");
    assert_eq!(image["mimeType"], "image/png");
    assert!(
        image["data"]
            .as_str()
            .is_some_and(|data| data.starts_with("iVBORw0KGgo")),
        "a PNG"
    );
    assert_eq!(
        frame["structuredContent"]["width"], 320,
        "the timeline's own size fits"
    );

    agent.tool("project_save", json!({ "path": path }));
    let saved = std::fs::read_to_string(Path::new(&path).join("concat.json")).expect("saved");
    assert!(saved.contains("Hello, agent"));

    let output = home.join("agent.mp4").to_string_lossy().into_owned();
    let started = agent.tool(
        "export_start",
        json!({ "path": path, "output": output, "preset": "ultrafast" }),
    );
    let job = started["structuredContent"]["job"].clone();
    assert_eq!(job, "j1");
    let (notes, waited) = agent.ask(
        "tools/call",
        json!({
            "name": "export_wait",
            "arguments": { "job": job, "timeoutSeconds": 120 },
            "_meta": { "progressToken": "export" },
        }),
    );
    let status = &waited["result"]["structuredContent"];
    assert_ne!(status["state"], "running", "{waited}");
    assert!(!notes.is_empty(), "progress was reported");
    let mut last = -1.0;
    for note in &notes {
        assert_eq!(note["method"], "notifications/progress");
        assert_eq!(note["params"]["progressToken"], "export");
        let progress = note["params"]["progress"].as_f64().expect("a number");
        assert!(progress > last, "progress rises");
        last = progress;
    }
    if status["state"] == "done" {
        assert!(Path::new(&output).exists());
    }

    // Writes stay under the home this server was given.
    let (_, outside) = agent.ask(
        "tools/call",
        json!({ "name": "project_create", "arguments": { "location": "/", "name": "nope" } }),
    );
    assert_eq!(outside["result"]["isError"], true, "{outside}");

    let (_, pong) = agent.ask("ping", json!({}));
    assert_eq!(pong["result"], json!({}));
    agent.end();
}

/// Two timelines of one project, an episode each, sent in one call: they
/// render one after the other while the project is let go at once.
#[test]
fn an_agent_queues_a_series_and_lets_go_of_the_project() {
    let scratch = tempfile::tempdir().expect("scratch");
    let home = scratch.path();
    let mut agent = Agent::spawn(home, "headless", &[]);
    agent.ask(
        "initialize",
        json!({
            "protocolVersion": "2025-06-18",
            "capabilities": {},
            "clientInfo": { "name": "e2e", "version": "1" },
        }),
    );
    agent.send(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
    let version = agent.tool("concat_version", json!({}));
    let capabilities = version["structuredContent"]["capabilities"].to_string();
    assert!(capabilities.contains("\"export-queue\""), "{capabilities}");

    agent.tool(
        "project_create",
        json!({
            "location": home.to_string_lossy(),
            "name": "Series",
            "video": { "width": 160, "height": 90, "rateNum": 30, "rateDen": 1 },
        }),
    );
    let path = home.join("Series").to_string_lossy().into_owned();
    let mut timelines = Vec::new();
    for (index, words) in ["Episode one", "Episode two"].into_iter().enumerate() {
        if index > 0 {
            agent.tool(
                "edit_apply",
                json!({ "path": path, "command": { "op": "addTimeline" } }),
            );
        }
        let titled = agent.tool(
            "title_add",
            json!({ "path": path, "start": 0.0, "duration": 0.5, "style": { "content": words } }),
        );
        let read = agent.tool("project_get", json!({ "path": path }));
        let active = read["structuredContent"]["project"]["activeTimelineId"]
            .as_str()
            .or_else(|| read["structuredContent"]["activeTimelineId"].as_str())
            .unwrap_or_else(|| panic!("an active timeline: {read} after {titled}"))
            .to_owned();
        timelines.push(active);
    }
    assert_ne!(timelines[0], timelines[1]);
    agent.tool("project_save", json!({ "path": path }));

    let outputs: Vec<String> = ["ep1.mp4", "ep2.mp4"]
        .iter()
        .map(|file| home.join(file).to_string_lossy().into_owned())
        .collect();
    let queued = agent.tool(
        "export_queue",
        json!({ "path": path, "jobs": [
            { "output": outputs[0], "timelineId": timelines[0], "preset": "ultrafast" },
            { "output": outputs[1], "timelineId": timelines[1], "preset": "ultrafast" },
        ] }),
    );
    let reply = &queued["structuredContent"];
    assert_eq!(reply["released"], true, "{queued}");
    assert_eq!(reply["jobs"][0]["job"], "j1");
    assert_eq!(reply["jobs"][1]["job"], "j2");

    for job in ["j1", "j2"] {
        let waited = agent.tool("export_wait", json!({ "job": job, "timeoutSeconds": 120 }));
        assert_eq!(waited["structuredContent"]["state"], "done", "{waited}");
        assert!(
            waited["structuredContent"]["bytes"]
                .as_u64()
                .is_some_and(|bytes| bytes > 0)
        );
    }
    for output in &outputs {
        assert!(Path::new(output).exists(), "{output}");
    }
    let listed = agent.tool("export_list", json!({}));
    // A list is not an object, so it comes as the text alone.
    let text = listed["content"][0]["text"].as_str().expect("text");
    let listed: Value = serde_json::from_str(text).expect("JSON");
    let jobs: Vec<_> = listed
        .as_array()
        .unwrap_or_else(|| panic!("a list: {listed}"))
        .iter()
        .map(|status| (status["job"].clone(), status["state"].clone()))
        .collect();
    assert_eq!(
        jobs,
        [(json!("j2"), json!("done")), (json!("j1"), json!("done"))],
        "finished, newest first"
    );
    agent.end();
}

#[test]
fn a_modern_client_discovers_and_is_told_which_versions_are_spoken() {
    let scratch = tempfile::tempdir().expect("scratch");
    let mut agent = Agent::spawn(scratch.path(), "headless", &[]);
    let meta = |version: &str| {
        json!({
            "io.modelcontextprotocol/protocolVersion": version,
            "io.modelcontextprotocol/clientInfo": { "name": "e2e", "version": "1" },
            "io.modelcontextprotocol/clientCapabilities": {},
        })
    };
    let (_, discovered) = agent.ask("server/discover", json!({ "_meta": meta("2026-07-28") }));
    let result = &discovered["result"];
    assert_eq!(result["resultType"], "complete");
    assert_eq!(result["ttlMs"], 0);
    assert_eq!(result["cacheScope"], "public");
    assert!(
        result["supportedVersions"]
            .as_array()
            .is_some_and(|versions| versions.contains(&json!("2026-07-28")))
    );
    assert_eq!(
        result["_meta"]["io.modelcontextprotocol/serverInfo"]["name"],
        "concat"
    );

    let (_, listed) = agent.ask("tools/list", json!({ "_meta": meta("2026-07-28") }));
    assert_eq!(listed["result"]["resultType"], "complete");
    assert_eq!(listed["result"]["ttlMs"], 0);
    assert_eq!(listed["result"]["cacheScope"], "public");
    assert!(
        listed["result"]["tools"]
            .as_array()
            .is_some_and(|tools| tools.len() > 20)
    );

    let (_, refused) = agent.ask("tools/list", json!({ "_meta": meta("1900-01-01") }));
    assert_eq!(refused["error"]["code"], -32022);
    assert_eq!(refused["error"]["data"]["requested"], "1900-01-01");

    let (_, malformed) = agent.ask(
        "tools/list",
        json!({ "_meta": { "io.modelcontextprotocol/protocolVersion": "2026-07-28" } }),
    );
    assert_eq!(malformed["error"]["code"], -32602);

    agent.send(&json!({ "jsonrpc": "2.0", "id": 99, "method": "no/such" }));
    let missing = agent.line();
    assert_eq!(missing["error"]["code"], -32601);
    agent.send(&json!("not an object"));
    assert_eq!(agent.line()["error"]["code"], -32600);
    writeln!(agent.input, "{{ not json").expect("writes");
    assert_eq!(agent.line()["error"]["code"], -32700);
    agent.end();
}

#[test]
fn through_a_running_server_the_agent_shares_its_api() {
    use concat_api::{Api, AppDirs};
    let scratch = tempfile::tempdir().expect("scratch");
    let home = scratch.path().to_path_buf();
    let dirs = AppDirs {
        config: home.join("server-config"),
        data: home.join("server-data"),
    };
    let server = concat_server::Server::start(
        concat_server::Config {
            json: Some("127.0.0.1:0".parse().expect("an address")),
            roots: vec![home.clone()],
            ..concat_server::Config::default()
        },
        move |events| Ok(Api::with_dirs(dirs, events)),
    )
    .expect("a server");
    let address = server.json_addr().expect("listening").to_string();
    let mut agent = Agent::spawn(
        &home,
        "window",
        &[
            ("CONCAT_API_ADDRESS", address.clone()),
            ("CONCAT_API_TOKEN", server.token().to_owned()),
        ],
    );
    let version = agent.tool("concat_version", json!({}));
    assert_eq!(version["structuredContent"]["mcp"]["mode"], "window");
    assert_eq!(version["structuredContent"]["mcp"]["address"], address);
    agent.tool(
        "project_create",
        json!({ "location": home.to_string_lossy(), "name": "Shared" }),
    );
    // The project the agent made is open in the server's API: another
    // caller of that server sees it.
    let mut other = concat_server::client::Client::connect(
        server.json_addr().expect("listening"),
        server.token(),
        Duration::from_secs(5),
    )
    .expect("in");
    let seen = other
        .call(&concat_api::Request::ProjectGet {
            path: home.join("Shared").to_string_lossy().into_owned(),
        })
        .expect("open there");
    assert!(seen["project"].is_object());
    agent.end();
    drop(other);
    server.stop();
}

/// Captions timed by the footage's own seconds, as a transcript gives
/// them, land where a cut and retimed timeline plays those moments. The
/// footage is described rather than probed: the map reads only ids and
/// clips, never the file.
#[test]
fn an_agent_captions_footage_by_its_own_seconds_headless() {
    let scratch = tempfile::tempdir().expect("scratch");
    let home = scratch.path();
    let mut agent = Agent::spawn(home, "headless", &[]);
    let version = agent.tool("concat_version", json!({}));
    let capabilities = version["structuredContent"]["capabilities"].to_string();
    assert!(capabilities.contains("\"source-time\""), "{capabilities}");

    agent.tool(
        "project_create",
        json!({ "location": home.to_string_lossy(), "name": "Interview" }),
    );
    let path = home.join("Interview").to_string_lossy().into_owned();
    let added = agent.tool(
        "edit_apply",
        json!({ "path": path, "command": { "op": "addMedia", "item": {
            "path": home.join("interview.mp4").to_string_lossy(), "name": "interview.mp4",
            "duration": 30.0, "kind": "video", "width": 320, "height": 180,
            "frameRate": 30.0, "frameRateFraction": "30/1", "videoCodec": "h264",
            "audioCodec": null, "hasAudio": false,
        } } }),
    );
    let media = added["structuredContent"]["createdId"].clone();
    let read = agent.tool("timeline_read", json!({ "path": path }));
    let lane = read["structuredContent"]["timeline"]["tracks"][0]["id"].clone();
    let placed = agent.tool(
        "clip_add",
        json!({ "path": path, "mediaId": media, "trackId": lane, "start": 0.0 }),
    );
    let first = placed["structuredContent"]["createdId"].clone();

    // Cut at 10 s. The second part plays source 10..30 on a ramp from
    // speed 1 to 3, so it lasts 10 s and, x of the way in, has played
    // 10 (x + x²) s of source.
    let split = agent.tool(
        "clips_split",
        json!({ "path": path, "clipIds": [first], "time": 10.0 }),
    );
    let second = split["structuredContent"]["timeline"]["clips"]
        .as_array()
        .expect("clips")
        .iter()
        .find(|clip| clip["start"] == 10.0)
        .expect("the second part")["id"]
        .clone();
    agent.tool(
        "edit_apply",
        json!({ "path": path, "command": { "op": "setClipSpeedCurve", "clipId": second,
            "curve": [{ "at": 0.0, "speed": 1.0 }, { "at": 1.0, "speed": 3.0 }] } }),
    );

    // The two parts are one run: the map says so on a hit in either.
    let mapped = agent.tool(
        "timeline_map_source",
        json!({ "path": path, "mediaId": media, "sourceTimes": [5.0, 20.0] }),
    );
    let times = &mapped["structuredContent"]["times"];
    assert_eq!(times[0]["hits"][0]["run"], first, "{mapped}");
    assert_eq!(times[1]["hits"][0]["run"], first, "{mapped}");
    assert_eq!(times[1]["hits"][0]["runEnd"], 20.0, "{mapped}");

    // Source 13.125 s is a quarter of the way into the ramp and 17.5 s
    // halfway. Source 5 s to 12 s starts before the cut and carries on
    // into the second part, which continues the same footage: 12 s is x
    // of the way into the ramp where 10 (x + x²) = 2, x = (√1.8 - 1) / 2.
    let captioned = agent.tool(
        "captions_add",
        json!({ "path": path, "mediaId": media, "captions": [
            { "sourceStart": 13.125, "sourceEnd": 17.5, "text": "on the ramp" },
            { "sourceStart": 5, "sourceEnd": 12, "text": "across the cut" },
        ] }),
    );
    assert_eq!(captioned["structuredContent"]["canUndo"], true);
    let titles = |read: &Value| -> Vec<(Value, Value, Value)> {
        read["structuredContent"]["timeline"]["clips"]
            .as_array()
            .expect("clips")
            .iter()
            .filter(|clip| clip.get("text").is_some())
            .map(|clip| {
                (
                    clip["text"].clone(),
                    clip["start"].clone(),
                    clip["duration"].clone(),
                )
            })
            .collect()
    };
    let read = agent.tool("timeline_read", json!({ "path": path }));
    let placed = titles(&read);
    assert_eq!(placed.len(), 2, "{read}");
    assert_eq!(
        placed[1],
        (json!("on the ramp"), json!(12.5), json!(2.5)),
        "{read}"
    );
    let across = 10.0 * (1.8_f64.sqrt() - 1.0) / 2.0 + 10.0 - 5.0;
    assert_eq!(
        (&placed[0].0, &placed[0].1),
        (&json!("across the cut"), &json!(5.0))
    );
    let duration = placed[0].2.as_f64().expect("a duration");
    assert!(
        (duration - across).abs() < 0.002,
        "{duration} vs {across}: {read}"
    );

    // One undo takes both away.
    let undone = agent.tool("edit_undo", json!({ "path": path }));
    assert!(titles(&undone).is_empty(), "{undone}");

    // A media id the bin lacks is refused by name, and nothing is added.
    let (_, unknown) = agent.ask(
        "tools/call",
        json!({ "name": "captions_add", "arguments": { "path": path, "mediaId": "m404",
            "captions": [{ "sourceStart": 1, "sourceEnd": 2, "text": "x" }] } }),
    );
    let refused = &unknown["result"]["structuredContent"]["error"];
    assert_eq!(unknown["result"]["isError"], true, "{unknown}");
    assert_eq!(refused["code"], "notFound", "{unknown}");
    assert!(
        refused["message"]
            .as_str()
            .is_some_and(|message| message.contains("m404")),
        "{unknown}"
    );
    let read = agent.tool("timeline_read", json!({ "path": path }));
    assert!(titles(&read).is_empty(), "{read}");
    agent.end();
}

/// The bare `concat-mcp` links no whisper: its version lists no
/// transcription, and a transcription tool is turned away before its
/// request is sent, pointing to the server inside the app.
#[test]
fn the_bare_server_cannot_transcribe_and_says_where_to() {
    let scratch = tempfile::tempdir().expect("scratch");
    let mut agent = Agent::spawn(scratch.path(), "headless", &[]);
    let version = agent.tool("concat_version", json!({}));
    let capabilities = version["structuredContent"]["capabilities"].to_string();
    assert!(
        !capabilities.contains("\"transcription\""),
        "{capabilities}"
    );

    let (_, reply) = agent.ask(
        "tools/call",
        json!({ "name": "transcription_models", "arguments": {} }),
    );
    let result = &reply["result"];
    assert_eq!(result["isError"], true, "{reply}");
    let refused = &result["structuredContent"]["error"];
    assert_eq!(refused["code"], "invalid", "{reply}");
    assert!(
        refused["message"]
            .as_str()
            .is_some_and(|message| message.contains("concat --mcp headless")),
        "{reply}"
    );
    agent.end();
}

/// Every path under `root`, so a test can say what a call left behind.
fn tree(root: &Path) -> Vec<std::path::PathBuf> {
    let mut found = Vec::new();
    let mut folders = vec![root.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).expect("listed") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                folders.push(path.clone());
            }
            found.push(path);
        }
    }
    found
}

/// Headless takes Jev's key from the agent's environment alone: without
/// one Jev is off, with one it is on, the reply never carries it, and
/// asking writes neither a keys file nor a usage folder.
#[test]
// spectra-scenario: jev-mcp-tools / The capability is listed
// spectra-scenario: jev-mcp-tools / The standalone server takes the agent's key from the environment
// spectra-scenario: asset-search / No key
fn jev_status_reads_the_agents_key_and_leaves_no_trace() {
    const KEY: &str = "ts_status_secret";
    for key in [None, Some(KEY)] {
        let scratch = tempfile::tempdir().expect("scratch");
        let extra: Vec<(&str, String)> = key
            .map(|key| ("CONCAT_JEV_API_KEY", key.to_owned()))
            .into_iter()
            .collect();
        let log = scratch.path().join("mcp-stderr.log");
        let mut agent = Agent::spawn_with_log(scratch.path(), "headless", &extra, Some(&log));
        let version = agent.tool("concat_version", json!({}));
        let capabilities = version["structuredContent"]["capabilities"].to_string();
        assert!(capabilities.contains("\"jev\""), "{capabilities}");

        let (notes, reply) =
            agent.ask("tools/call", json!({"name": "jev_status", "arguments": {}}));
        for message in notes.iter().chain(std::iter::once(&reply)) {
            assert!(
                !message.to_string().contains(KEY),
                "fake key leaked in MCP traffic"
            );
        }
        let result = reply["result"].clone();
        assert_eq!(result["isError"], false, "status tool must succeed");
        let status = &result["structuredContent"];
        assert_eq!(status["keySource"], "environment", "{result}");
        assert_eq!(status["model"], "jev-1.14.0", "{result}");
        match key {
            None => {
                assert_eq!(status["state"], "disabled", "{result}");
                assert_eq!(status["reason"], "no_key", "{result}");
                let effects = agent.tool("effects_list", json!({"query": "馬賽克"}));
                assert_eq!(
                    effects["structuredContent"],
                    json!({
                        "packages": [], "jev": {"state": "fallback", "reason": "no_key"}
                    })
                );
                for block in effects["content"].as_array().expect("MCP search content") {
                    if let Some(text) = block["text"].as_str() {
                        assert!(!text.contains(KEY));
                    }
                }
            }
            Some(_) => {
                assert_eq!(status["state"], "enabled", "{result}");
                assert!(status.get("reason").is_none(), "{result}");
            }
        }
        assert!(
            !result.to_string().contains(KEY),
            "fake key leaked in MCP result"
        );
        assert!(status.is_object(), "structured status must be present");
        assert!(
            !status.to_string().contains(KEY),
            "fake key leaked in structuredContent"
        );
        let content = result["content"].as_array().expect("MCP content");
        assert!(content.iter().any(|block| block["text"].is_string()));
        for block in content {
            if let Some(text) = block["text"].as_str() {
                assert!(!text.contains(KEY), "fake key leaked in text content");
            }
        }
        agent.end();
        let stderr = std::fs::read_to_string(&log).expect("captured MCP stderr");
        assert!(!stderr.contains(KEY), "fake key leaked in MCP log");

        let left = tree(scratch.path());
        assert!(
            !left.iter().any(|path| {
                path.file_name()
                    .is_some_and(|name| name == "secrets.json" || name == "jev-usage")
            }),
            "{left:?}"
        );
    }
}
