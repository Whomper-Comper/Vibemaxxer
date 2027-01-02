use super::*;
use crate::ps::details::split_args;

const SHOP: &str = r"C:\Projects\web\shop";
const BOT: &str = r"C:\Projects\ai\bot";
const HOME: &str = r"C:\Users\testuser";

const NODE: &str = r#""C:\Program Files\nodejs\node.exe""#;
const CMD: &str = r"C:\Windows\System32\cmd.exe";
const PWSH: &str = r#""C:\Program Files\PowerShell\7\pwsh.exe""#;
const BASH: &str = r#""C:\Program Files\Git\bin\bash.exe""#;
const CLAUDE: &str = r"C:\Users\testuser\.local\bin\claude.exe";
const AGY: &str = r"C:\Users\testuser\AppData\Local\agy\bin\agy.exe";

/// A computer with made-up programs. Each one starts after those added before it.
struct World {
    programs: HashMap<u32, ProcessInfo>,
    details: HashMap<u32, Details>,
    ports: HashMap<u32, BTreeSet<u16>>,
    projects: Projects,
}

impl World {
    fn new() -> Self {
        Self {
            programs: HashMap::new(),
            details: HashMap::new(),
            ports: HashMap::new(),
            projects: Projects::for_test(&[("web/shop", SHOP), ("ai/bot", BOT)]),
        }
    }

    /// Starts a program from `parent` in `folder`.
    fn run(&mut self, parent: u32, pid: u32, folder: &str, line: &str) -> &mut Self {
        let args = split_args(line);
        let exe = args[0].replace('\\', "/");
        let info = ProcessInfo {
            pid,
            parent_pid: parent,
            name: exe.rsplit('/').next().unwrap().to_string(),
            exe_path: Some(exe),
            started: Some(1000 + self.programs.len() as u64),
        };
        let details = Details {
            memory: 1,
            folder: Some(folder.to_string()),
            args,
            windowed: false,
        };
        assert!(self.programs.insert(pid, info).is_none(), "PID {pid} twice");
        self.details.insert(pid, details);
        self
    }

    fn listen(&mut self, pid: u32, port: u16) -> &mut Self {
        self.ports.entry(pid).or_default().insert(port);
        self
    }

    fn windowed(&mut self, pid: u32) -> &mut Self {
        self.details.get_mut(&pid).unwrap().windowed = true;
        self
    }

    fn groups(&self, own_pid: u32) -> Vec<Group> {
        let (programs, details, ports) = (&self.programs, &self.details, &self.ports);
        Tree::new(programs, details, ports, &self.projects, own_pid).groups()
    }

    /// What is listed: the project, its programs, and whether an agent runs them for itself.
    fn listed(&self) -> Vec<String> {
        self.listed_by(0)
    }

    fn listed_by(&self, own_pid: u32) -> Vec<String> {
        let groups = self.groups(own_pid).into_iter();
        groups
            .map(|group| {
                let tool = if group.agent_tool { " (agent)" } else { "" };
                let project = &self.projects.get(group.project).id;
                format!("{project} {:?}{tool}", group.pids)
            })
            .collect()
    }
}

#[test]
fn a_program_belongs_to_the_project_it_runs_for() {
    let mut world = World::new();
    world
        // By its own file, by a path on its command line, by its working folder.
        .run(1, 10, HOME, r"C:\Projects\web\shop\target\debug\shop.exe")
        .run(1, 11, HOME, &format!(r"{NODE} --inspect {BOT}\bot.js"))
        .run(1, 12, SHOP, &format!("{NODE} server.js"))
        .run(
            1,
            13,
            HOME,
            &format!(r"{NODE} tool.js --config={SHOP}\app.json"),
        )
        // The file says more than the folder it was started in.
        .run(
            1,
            14,
            BOT,
            r"C:\Projects\web\shop\.venv\Scripts\python.exe x.py",
        )
        .run(1, 15, BOT, &format!(r"{NODE} {SHOP}\tools\report.js"))
        .run(1, 16, HOME, &format!("{NODE} server.js"))
        .run(
            1,
            17,
            r"C:\Projects\web\shop-old",
            &format!("{NODE} server.js"),
        );
    assert_eq!(
        world.listed(),
        [
            "web/shop [10]",
            "ai/bot [11]",
            "web/shop [12]",
            "web/shop [13]",
            "web/shop [14]",
            "web/shop [15]",
        ]
    );
}

#[test]
fn a_relative_path_counts_only_if_the_file_exists() {
    let tmp = tempfile::tempdir().unwrap();
    let folder = |name: &str| {
        let folder = tmp.path().join(name);
        std::fs::create_dir_all(&folder).unwrap();
        folder.to_string_lossy().into_owned()
    };
    let (shop, bot) = (folder("my shop"), folder("bot"));
    std::fs::write(tmp.path().join("bot").join("run.js"), "").unwrap();

    let mut world = World::new();
    world.projects = Projects::for_test(&[("web/shop", &shop), ("ai/bot", &bot)]);
    world
        .run(1, 10, &shop, &format!(r"{NODE} ..\bot\run.js"))
        .run(1, 11, &shop, &format!(r"{NODE} ..\bot\missing.js"));
    assert_eq!(world.listed(), ["ai/bot [10]", "web/shop [11]"]);
}

#[test]
fn what_a_program_started_goes_with_it() {
    let mut world = World::new();
    world
        .run(1, 10, SHOP, PWSH)
        .run(10, 11, SHOP, &format!(r#"{CMD} /d /s /c "npm run dev""#))
        .run(11, 12, SHOP, &format!("{NODE} npm-cli.js run dev"))
        .run(12, 13, SHOP, &format!(r#"{CMD} /d /s /c "vite""#))
        .run(13, 14, SHOP, &format!("{NODE} vite.js"))
        .run(
            14,
            15,
            HOME,
            r"C:\Projects\web\shop\node_modules\esbuild\esbuild.exe",
        )
        .run(14, 16, HOME, r"C:\Tools\helper.exe")
        .listen(14, 5173);
    // The terminal and the `cmd /c` above the program are not part of it.
    assert_eq!(world.listed(), ["web/shop [12, 13, 14, 15, 16]"]);
}

#[test]
fn a_program_of_another_project_stands_for_itself() {
    let mut world = World::new();
    world
        .run(1, 10, SHOP, &format!("{NODE} start-all.js"))
        .run(10, 11, BOT, &format!("{NODE} bot.js"))
        .run(11, 12, BOT, &format!("{NODE} worker.js"))
        .run(10, 13, SHOP, &format!("{NODE} web.js"));
    assert_eq!(world.listed(), ["web/shop [10, 13]", "ai/bot [11, 12]"]);
}

#[test]
fn what_an_agent_runs_through_a_shell_counts() {
    let mut world = World::new();
    world
        .run(1, 10, SHOP, CLAUDE)
        .run(10, 11, SHOP, &format!(r#"{BASH} -c "npm run dev""#))
        .run(11, 12, SHOP, &format!("{NODE} server.js"))
        // A terminal in an agent's window.
        .run(1, 20, HOME, r#""C:\Apps\T3 Code (Beta).exe""#)
        .run(20, 21, BOT, PWSH)
        .run(21, 22, BOT, &format!("{NODE} bot.js"))
        // An agent that runs every command through `cmd /c`.
        .run(1, 30, SHOP, AGY)
        .run(30, 31, SHOP, &format!(r#"{CMD} /c "ant dev.ts""#))
        .run(31, 32, SHOP, r"C:\Users\testuser\.ant\bin\ant.exe dev.ts")
        .listen(32, 3000);
    assert_eq!(
        world.listed(),
        ["web/shop [12]", "ai/bot [22]", "web/shop [32]"]
    );
}

#[test]
fn an_agents_own_tools_are_marked() {
    let mut world = World::new();
    world
        .run(1, 10, SHOP, CLAUDE)
        .run(10, 11, SHOP, &format!("{NODE} tools/server.js"))
        .run(11, 12, SHOP, &format!("{NODE} tools/worker.js"))
        // npx always needs `cmd /c`; what it runs is about MCP, so even a port changes nothing.
        .run(10, 20, SHOP, &format!(r#"{CMD} /d /s /c "npx some-mcp""#))
        .run(20, 21, SHOP, &format!("{NODE} npx-cli.js some-mcp"))
        .run(21, 22, SHOP, &format!("{NODE} index.js"))
        .listen(22, 4000)
        // In doubt it is the agent's.
        .run(1, 30, SHOP, AGY)
        .run(30, 31, SHOP, &format!(r#"{CMD} /c "node watch.js""#))
        .run(31, 32, SHOP, &format!("{NODE} watch.js"));
    assert_eq!(
        world.listed(),
        [
            "web/shop [11, 12] (agent)",
            "web/shop [21, 22] (agent)",
            "web/shop [32] (agent)",
        ]
    );
}

#[test]
fn a_server_and_an_agents_tool_are_never_one_group() {
    let mut world = World::new();
    world
        .run(1, 10, SHOP, &format!("{NODE} start-agent.js"))
        .run(10, 11, SHOP, CLAUDE)
        .run(11, 12, SHOP, &format!("{NODE} tool.js"))
        .run(11, 13, SHOP, &format!("{BASH} -c x"))
        .run(13, 14, SHOP, &format!("{NODE} server.js"));
    // Stopping the first must not reach the agent or anything behind it.
    assert_eq!(
        world.listed(),
        ["web/shop [10]", "web/shop [12] (agent)", "web/shop [14]"]
    );
}

#[test]
fn editors_browsers_terminals_and_git_are_never_listed() {
    let mut world = World::new();
    let firefox = r#""C:\Program Files\Mozilla Firefox\firefox.exe""#;
    world
        .run(1, 10, SHOP, r"C:\Apps\Code.exe .")
        .run(
            10,
            11,
            SHOP,
            &format!("{NODE} node_modules/typescript/lib/tsserver.js"),
        )
        .run(
            10,
            12,
            SHOP,
            r"C:\Users\testuser\.cargo\bin\rust-analyzer.exe",
        )
        .run(
            12,
            13,
            SHOP,
            r"C:\Users\testuser\.cargo\bin\cargo.exe check",
        )
        .run(13, 14, SHOP, r"C:\Rust\bin\rustc.exe --crate-name shop")
        .run(1, 20, SHOP, &format!("{PWSH} -NoLogo"))
        .run(1, 21, SHOP, &format!("{BASH} --login -i"))
        .run(1, 22, SHOP, &format!("{firefox} http://localhost:3000"))
        .run(1, 23, SHOP, r#""C:\Program Files\Git\cmd\git.exe" push"#)
        .run(
            23,
            24,
            SHOP,
            r#""C:\Program Files\Git\usr\bin\ssh.exe" git@example.com"#,
        )
        .run(1, 25, SHOP, r"C:\Apps\magnetar.exe wait port 3000");
    assert_eq!(world.listed(), [] as [&str; 0]);

    // They do not go with a program that started them either, nor does what they started.
    let mut world = World::new();
    world
        .run(1, 10, SHOP, &format!("{NODE} dev.js"))
        .run(10, 11, SHOP, &format!("{firefox} http://localhost:3000"))
        .run(11, 12, SHOP, &format!("{firefox} -contentproc"))
        .run(10, 13, SHOP, r"C:\Apps\Code.exe .")
        .run(10, 14, SHOP, r"C:\Windows\System32\conhost.exe 0x4");
    assert_eq!(world.listed(), ["web/shop [10]"]);
}

#[test]
fn an_application_with_a_file_of_a_project_open_is_not_listed() {
    let mut world = World::new();
    let firefox = r#""C:\Program Files\Mozilla Firefox\firefox.exe""#;
    world
        .run(
            1,
            10,
            HOME,
            &format!(r"C:\Office\excel.exe {SHOP}\prices.xlsx"),
        )
        // These have windows, too, but run the project.
        .run(1, 11, BOT, r"C:\Python\pythonw.exe bot.py")
        .run(1, 12, HOME, r"C:\Projects\web\shop\target\debug\shop.exe")
        // A browser that a test drives, with its many parts.
        .run(1, 13, SHOP, &format!("{firefox} --headless --screenshot"))
        .run(13, 14, SHOP, &format!("{firefox} -contentproc"));
    for pid in 10..=14 {
        world.windowed(pid);
    }
    assert_eq!(
        world.listed(),
        ["ai/bot [11]", "web/shop [12]", "web/shop [13, 14]"]
    );
}

#[test]
fn a_tunnel_counts_but_not_the_ssh_of_git() {
    let mut world = World::new();
    world
        .run(
            1,
            10,
            SHOP,
            r"C:\Windows\System32\OpenSSH\ssh.exe -N -L 5432:x:5432 db",
        )
        .run(
            1,
            11,
            SHOP,
            r#""C:\Program Files\Git\mingw64\bin\git.exe" fetch"#,
        )
        .run(
            11,
            12,
            SHOP,
            r"C:\Windows\System32\OpenSSH\ssh.exe git@example.com",
        );
    assert_eq!(world.listed(), ["web/shop [10]"]);
}

#[test]
fn magnetar_and_what_started_it_are_never_listed() {
    let mut world = World::new();
    world
        .run(1, 10, SHOP, &format!("{NODE} run-agent.js"))
        .run(10, 11, SHOP, CLAUDE)
        .run(11, 12, SHOP, &format!("{BASH} -c x"))
        .run(12, 13, SHOP, &format!("{NODE} cleanup.js"))
        .run(13, 14, SHOP, r"C:\Apps\magnetar.exe ps web/shop --stop")
        .run(12, 15, SHOP, &format!("{NODE} server.js"))
        .run(13, 16, SHOP, &format!("{NODE} helper.js"));
    // Everything above 14 is a caller. What the callers started besides it is not.
    assert_eq!(world.listed_by(14), ["web/shop [15]", "web/shop [16]"]);

    // A parent whose start time is unknown could be the caller, so it is left alone.
    world.programs.get_mut(&13).unwrap().started = None;
    assert!(world.groups(14).iter().all(|g| !g.pids.contains(&13)));
}

#[test]
fn a_reused_pid_does_not_connect_two_programs() {
    let mut world = World::new();
    world
        // The program that started this one had PID 40 and has ended. A younger one has it now.
        .run(40, 41, SHOP, &format!("{NODE} server.js"))
        .run(1, 40, SHOP, &format!("{NODE} other.js"))
        .run(40, 42, SHOP, &format!("{NODE} worker.js"));
    assert_eq!(world.listed(), ["web/shop [40, 42]", "web/shop [41]"]);

    // The same with an agent: a younger one did not start the server.
    let mut world = World::new();
    world
        .run(50, 51, SHOP, &format!("{NODE} server.js"))
        .run(1, 50, SHOP, CLAUDE);
    assert_eq!(world.listed(), ["web/shop [51]"]);
}

#[test]
fn a_circle_of_parents_ends() {
    let mut world = World::new();
    world
        .run(11, 10, SHOP, &format!("{NODE} a.js"))
        .run(10, 11, SHOP, &format!("{NODE} b.js"));
    for program in world.programs.values_mut() {
        program.started = Some(7);
    }
    let pids: Vec<Vec<u32>> = world.groups(0).into_iter().map(|g| g.pids).collect();
    assert!(pids.concat().len() >= 2, "{pids:?}");
}
