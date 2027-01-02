//! Runs `magnetar ps` on programs that the tests start themselves.
#![cfg(windows)]

mod common;

use common::{Stage, runs, text};
use serde_json::Value;

/// Not a test: programs that a test starts begin here.
#[test]
fn play() {
    common::play();
}

fn json(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or_else(|e| panic!("{e}: {text}"))
}

#[test]
fn a_project_is_listed_and_stopped_and_nothing_else() {
    let mut stage = Stage::new();
    // The server belongs to the project by its file, its helper only because the server started it.
    let helper = stage.part("tools/helper.exe", "tools");
    let server = stage.part("projects/web/my shop/bin/server.exe", "tools");
    let bystander = stage.part("projects/web/other/bystander.exe", "projects/web/other");
    stage.begin(&server.listens().starts(helper));
    stage.begin(&bystander);
    let (helper, _) = stage.program("helper");
    let (server, port) = stage.program("server");
    let (bystander, _) = stage.program("bystander");

    let (code, all, _) = stage.magnetar(&["ps"]);
    assert_eq!(code, 0);
    assert!(all.starts_with("2 programs, "), "{all}");
    for part in [
        "\nweb/my shop\n",
        "\nweb/other\n",
        &format!(":{port}  server play"),
    ] {
        assert!(all.contains(part), "{part} is missing: {all}");
    }
    assert!(!all.contains("helper"), "{all}");

    let (code, listed, _) = stage.magnetar(&["ps", "web/my shop", "--json"]);
    let listed = json(&listed);
    assert_eq!((code, &listed["count"]), (0, &1.into()), "{listed}");
    let program = &listed["programs"][0];
    assert_eq!(program["project"], "web/my shop");
    assert_eq!(program["pid"], server.pid);
    assert_eq!(program["ports"], serde_json::json!([port]));
    assert_eq!(program["children"], 1);
    assert_eq!(program["agent_tool"], false);
    assert!(program["memory_bytes"].as_u64().unwrap() > 100_000);
    assert!(program["age_seconds"].as_u64().unwrap() < 600);

    let (code, plan, _) = stage.magnetar(&["ps", "my shop", "--stop", "--dry-run"]);
    assert_eq!(code, 0);
    assert!(
        plan.starts_with("Would stop 1 program of web/my shop"),
        "{plan}"
    );
    assert!(plan.contains(&format!("PID {}", server.pid)), "{plan}");
    assert!(runs(&server) && runs(&helper), "a dry run ended something");

    // By folder this time.
    let folder = stage.path("projects/web/my shop");
    let (code, done, errors) = stage.magnetar(&["ps", text(&folder), "--stop"]);
    assert_eq!(code, 0, "{done} {errors}");
    assert!(
        done.starts_with("Stopped 1 program of web/my shop, "),
        "{done}"
    );
    assert!(!runs(&server) && !runs(&helper));
    assert!(runs(&bystander));

    let (code, nothing, _) = stage.magnetar(&["ps", "my shop"]);
    assert_eq!(code, 0);
    assert_eq!(nothing, "No programs are running from web/my shop");
    let (code, nothing, _) = stage.magnetar(&["ps", "my shop", "--stop"]);
    assert_eq!(code, 0);
    assert_eq!(nothing, "Nothing to stop in web/my shop");
}

#[test]
fn an_agent_and_its_own_tools_keep_running() {
    let mut stage = Stage::new();
    let tool = stage.part("projects/web/shop/tool.exe", "projects/web/shop");
    let server = stage.part("projects/web/shop/server.exe", "projects/web/shop");
    let agent = stage.part("tools/claude.exe", "projects/web/shop");
    stage.begin(&agent.starts(tool).starts_through_cmd(server.listens()));
    let (agent, _) = stage.program("claude");
    let (tool, _) = stage.program("tool");
    let (server, _) = stage.program("server");

    let (_, listed, _) = stage.magnetar(&["ps", "shop"]);
    assert!(listed.starts_with("web/shop: 2 programs, "), "{listed}");
    assert!(!listed.contains("claude"), "{listed}");
    let marked = format!("PID {}", tool.pid);
    let marked = listed.lines().find(|line| line.contains(&marked)).unwrap();
    assert!(marked.ends_with("(an agent's own tool)"), "{listed}");

    let (code, done, _) = stage.magnetar(&["ps", "shop", "--stop", "--json"]);
    let done = json(&done);
    assert_eq!(code, 0, "{done}");
    assert_eq!(done["stopped"][0]["pid"], server.pid);
    assert_eq!(done["stopped"].as_array().unwrap().len(), 1);
    assert_eq!(done["left_alone"][0]["pid"], tool.pid);
    assert!(!runs(&server));
    assert!(runs(&agent) && runs(&tool));
}

#[test]
fn a_program_that_is_started_again_is_reported() {
    let mut stage = Stage::new();
    let job = stage.part("projects/web/shop/job.exe", "projects/web/shop");
    let watcher = stage.part("tools/watcher.exe", "tools");
    stage.begin(&watcher.keeps_starting(job));
    let (watcher, _) = stage.program("watcher");
    stage.program("job");

    let (code, done, _) = stage.magnetar(&["ps", "shop", "--stop"]);
    assert_eq!(code, 1, "{done}");
    let why = format!("watcher (PID {}) keeps starting it again", watcher.pid);
    assert!(done.contains(&why), "{done}");
    assert!(runs(&watcher));
}

#[test]
fn wrong_usage_says_what_to_do() {
    let stage = Stage::new();
    for folder in ["projects/web/shop", "projects/web/shop-admin", "home"] {
        std::fs::create_dir_all(stage.path(folder)).unwrap();
    }
    let (home, web) = (stage.path("home"), stage.path("projects/web"));
    for (args, hint) in [
        (&["ps", "shp"][..], "dyson list"),
        (&["ps", "admin"], "web/shop-admin"),
        (&["ps", "--stop"], "<PROJECT>"),
        (&["ps", "shop", "--dry-run"], "--stop"),
        (&["ps", text(&web), "--stop"], "web/shop"),
        (
            &["ps", text(&home), "--stop"],
            "not the folder of one project",
        ),
    ] {
        let (code, out, error) = stage.magnetar(args);
        assert_eq!((code, out.as_str()), (2, ""), "{args:?} {error}");
        assert!(error.contains(hint), "{args:?}: {error}");
    }
}
