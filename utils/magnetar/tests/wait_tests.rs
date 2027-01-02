//! Runs `magnetar wait` as an agent would: one command, one line, and an exit code.
#![cfg(windows)]

mod common;

use common::{Stage, text};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::process::Stdio;
use std::thread;
use std::time::Duration;

/// Not a test: programs that a test starts begin here.
#[test]
fn play() {
    common::play();
}

/// Waits and returns the exit code and the only line.
fn wait(stage: &Stage, args: &[&str]) -> (i32, String) {
    let (code, out, error) = stage.magnetar(&[&["wait"], args].concat());
    assert_eq!(error, "", "{args:?}");
    assert_eq!(out.lines().count(), 1, "{args:?}: {out}");
    (code, out)
}

/// Checks for `ready: <what> after <n> s`. How many seconds depends on the computer.
fn assert_ready((code, line): (i32, String), what: &str) {
    let rest = line.strip_prefix(&format!("ready: {what} after "));
    let seconds = rest.and_then(|rest| rest.strip_suffix(" s"));
    let is_number = seconds.is_some_and(|s| s.parse::<u64>().is_ok());
    assert!(code == 0 && is_number, "{code}: {line}");
}

fn later(action: impl FnOnce() + Send + 'static) {
    thread::spawn(move || {
        thread::sleep(Duration::from_millis(900));
        action();
    });
}

#[test]
fn a_port_is_waited_for_until_it_is_used_or_free() {
    let stage = Stage::new();
    let free = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = free.local_addr().unwrap().port();
    let number = port.to_string();
    drop(free);

    let (code, line) = wait(&stage, &["port", &number, "--timeout", "1"]);
    let want = format!("timed out after 1 s: port {port} is not in use");
    assert_eq!((code, line), (3, want));

    let (stop, stopped) = std::sync::mpsc::channel::<()>();
    later(move || {
        let _server = TcpListener::bind(("127.0.0.1", port)).unwrap();
        stopped.recv().unwrap();
    });
    assert_ready(wait(&stage, &["port", &number]), &format!("port {port}"));

    let (code, line) = wait(&stage, &["port", &number, "--gone", "--timeout", "1"]);
    let me = format!("(PID {})", std::process::id());
    assert_eq!(code, 3, "{line}");
    assert!(line.contains(&me), "{line}");

    later(move || stop.send(()).unwrap());
    let gone = wait(&stage, &["port", &number, "--gone"]);
    assert_ready(gone, &format!("port {port} is free"));
}

#[test]
fn a_log_is_followed_to_success_or_failure() {
    let stage = Stage::new();
    let log = stage.path("my build.log");
    let wait_for_log = |log: &std::path::Path| {
        let args = [
            "log",
            text(log),
            "ready in",
            "--fail",
            "-> error",
            "--timeout",
            "20",
        ];
        wait(&stage, &args)
    };

    let file = log.clone();
    later(move || fs::write(file, "starting\nVITE Ready in 340 ms\n").unwrap());
    assert_ready(wait_for_log(&log), r#""ready in" in my build.log"#);

    fs::write(&log, "a.ts -> Error TS2304\nready in 5 ms\n").unwrap();
    let (code, line) = wait_for_log(&log);
    assert_eq!(code, 1);
    assert!(line.starts_with("failed after "), "{line}");
    assert!(line.ends_with(" s: a.ts -> Error TS2304"), "{line}");

    fs::write(&log, "starting\n").unwrap();
    let (code, line) = wait(&stage, &["log", text(&log), "ready", "--timeout", "1"]);
    let want = r#"timed out after 1 s: "ready" is not in my build.log, which ends: starting"#;
    assert_eq!((code, line.as_str()), (3, want));
}

#[test]
fn a_file_is_waited_for_and_json_says_the_same() {
    let stage = Stage::new();
    let file = stage.path("out file.txt");
    let made = file.clone();
    later(move || fs::write(made, "x").unwrap());
    let (code, line) = wait(&stage, &["file", text(&file), "--json"]);
    assert_eq!(code, 0);
    let report: serde_json::Value = serde_json::from_str(&line).unwrap();
    assert_eq!(report["status"], "ready");
    assert!(report["seconds"].is_u64(), "{line}");
    let message = report["message"].as_str().unwrap().to_string();
    assert_ready((0, message), &format!("{} exists", file.display()));

    let gone = ["--json", "--timeout", "0", "file", text(&file), "--gone"];
    let (code, line) = wait(&stage, &gone);
    assert_eq!(code, 3);
    assert!(line.contains(r#""status":"timed_out""#), "{line}");
}

#[test]
fn the_end_of_a_program_is_noticed_by_pid_and_by_name() {
    let mut stage = Stage::new();
    let part = stage.part("tools/finisher.exe", "tools");
    stage.begin(&part);
    let pid = stage.program("finisher").0.pid;

    let (code, line) = wait(&stage, &["exit", "Finisher", "--timeout", "1"]);
    let want = format!("timed out after 1 s: Finisher is still running (PID {pid})");
    assert_eq!((code, line), (3, want));

    let waits: Vec<_> = [pid.to_string(), "finisher.exe".to_string()]
        .iter()
        .map(|program| {
            let mut command = stage.command(&["wait", "exit", program, "--timeout", "20"]);
            command.stdout(Stdio::piped()).spawn().unwrap()
        })
        .collect();
    thread::sleep(Duration::from_millis(900));
    stage.finish();
    let by_pid = format!("finisher (PID {pid}) ended with exit code 0");
    for (wait, want) in waits.into_iter().zip([by_pid.as_str(), "finisher ended"]) {
        let output = wait.wait_with_output().unwrap();
        let line = String::from_utf8(output.stdout).unwrap();
        assert_ready((output.status.code().unwrap(), line.trim().into()), want);
    }

    let (code, line) = wait(&stage, &["exit", "finisher"]);
    assert_eq!((code, line.as_str()), (0, "ready: finisher is not running"));
}

/// Answers one request after the other. `answer` gets the request and returns the response.
fn serve(answer: impl Fn(usize, &str) -> String + Send + 'static) -> u16 {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = server.local_addr().unwrap().port();
    thread::spawn(move || {
        for (count, stream) in server.incoming().enumerate() {
            let mut stream = stream.unwrap();
            let lines = BufReader::new(stream.try_clone().unwrap()).lines();
            let request: Vec<String> = lines
                .map_while(Result::ok)
                .take_while(|line| !line.is_empty())
                .collect();
            let _ = stream.write_all(answer(count, &request.join("\n")).as_bytes());
        }
    });
    port
}

fn page(status: &str, body: &str) -> String {
    let length = body.len();
    format!("HTTP/1.1 {status}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{body}")
}

#[test]
fn a_page_is_asked_until_it_answers_well() {
    let stage = Stage::new();
    let port = serve(|count, request| match count {
        0 => page("503 Starting", "Bem-vindo"),
        1 => page("200 OK", "please wait"),
        2 => page("302 Found\r\nLocation: /home", ""),
        _ if request.starts_with("GET /home ") => page("200 OK", "<h1>Bem-vindo</h1> secret"),
        _ => page("404 Not Found", ""),
    });
    let address = format!("localhost:{port}/start");
    let args = ["url", &address, "--text", "bem-VINDO", "--timeout", "30"];
    let want = format!("http://{address} answered 200 with \"bem-VINDO\"");
    assert_ready(wait(&stage, &args), &want);
}

#[test]
fn a_page_that_never_answers_well_times_out_with_the_reason() {
    let stage = Stage::new();
    let port = serve(|_, _| page("500 Oops", "secret"));
    let address = format!("http://127.0.0.1:{port}");
    let (code, line) = wait(&stage, &["url", &address, "--timeout", "1"]);
    let want = format!("timed out after 1 s: {address} answers 500");
    assert_eq!((code, line), (3, want));

    let silent = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", silent.local_addr().unwrap());
    let (code, line) = wait(&stage, &["url", &address, "--timeout", "1"]);
    let want = format!("timed out after 1 s: {address} does not answer");
    assert_eq!((code, line), (3, want));
}

#[test]
fn a_password_reaches_the_server_but_not_the_screen() {
    let stage = Stage::new();
    // "bob:s3cret" in the form a browser sends it.
    let port = serve(
        |_, request| match request.contains("Basic Ym9iOnMzY3JldA==") {
            true => page("200 OK", "hello"),
            false => page("401 Unauthorized", ""),
        },
    );
    let address = format!("http://bob:s3cret@127.0.0.1:{port}/a?token=abc123");
    let answer = wait(&stage, &["url", &address, "--timeout", "10"]);
    assert_ready(
        answer,
        &format!("http://127.0.0.1:{port}/a?... answered 200"),
    );
}

#[test]
fn wrong_usage_ends_at_once() {
    let stage = Stage::new();
    let folder = stage.path("projects");
    for args in [
        &["wait"][..],
        &["wait", "port", "0"],
        &["wait", "port", "http"],
        &["wait", "url", "ftp://bob:s3cret@app.example.com"],
        &["wait", "url", "http://localhost:3000", "--gone"],
        &["wait", "log", "build.log", ""],
        &["wait", "log", "build.log", "ready", "--fail", " "],
        &["wait", "log", text(&folder), "ready"],
        &["wait", "port", "3000", "--timeout", "soon"],
    ] {
        let (code, out, error) = stage.magnetar(args);
        assert_eq!((code, out.as_str()), (2, ""), "{args:?}");
        assert!(
            !error.is_empty() && !error.contains("s3cret"),
            "{args:?}: {error}"
        );
    }
}
