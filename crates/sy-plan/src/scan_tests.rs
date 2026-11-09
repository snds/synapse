use super::*;

fn packet(id: &str, family: &str, files: &[&str]) -> Packet {
    Packet {
        id: id.to_owned(),
        family: family.to_owned(),
        label: format!("{family}: test"),
        files: files.iter().map(|f| (*f).to_owned()).collect(),
    }
}

fn rule(id: &str, nodes: &[&str], count: usize) -> RuleFinding {
    RuleFinding {
        id: id.to_owned(),
        check: "skills.description-length".to_owned(),
        severity: "high".to_owned(),
        category: "description-length".to_owned(),
        nodes: nodes.iter().map(|n| (*n).to_owned()).collect(),
        count,
        summary: "The description is too long.".to_owned(),
        fix: "Shorten it.".to_owned(),
        fix_kind: "edit".to_owned(),
    }
}

fn read_all(files: &[&str]) -> Vec<LedgerEntry> {
    files
        .iter()
        .map(|f| LedgerEntry {
            path: (*f).to_owned(),
            status: "read".to_owned(),
            reason: None,
            findings: None,
        })
        .collect()
}

fn finding(category: &str, severity: &str, nodes: &[&str], fix_kind: &str) -> Value {
    json!({
        "category": category, "severity": severity, "confidence": "high", "nodes": nodes,
        "evidence": [{"path": nodes[0], "line": 3, "quote": "a quote"}],
        "summary": format!("{category} in {}", nodes.join(", ")), "proposed_fix": "Fix it.", "fix_kind": fix_kind
    })
}

/// Claude Code's JSON result around an answer.
fn result_json(answer: Option<&PassAnswer>, subtype: &str, cost: f64) -> String {
    let mut v = json!({
        "type": "result", "subtype": subtype, "is_error": subtype != "success",
        "result": "", "total_cost_usd": cost,
        "usage": {"input_tokens": 100, "cache_read_input_tokens": 50, "output_tokens": 25}
    });
    if let Some(a) = answer {
        v["structured_output"] = serde_json::to_value(a).unwrap();
    }
    v.to_string()
}

fn answer(pass: &str, files: &[&str], findings: Vec<Value>) -> PassAnswer {
    PassAnswer {
        pass: pass.to_owned(),
        ledger: read_all(files),
        findings,
        retractions: vec![],
        areas: None,
        notes: None,
    }
}

#[test]
fn the_agent_gets_read_tools_only_and_none_of_the_snapshots_settings() {
    let c = ClaudeCode::new(Path::new("/snap"));
    let a = c.args();
    let after = |flag: &str| a.iter().position(|x| x == flag).map(|i| a[i + 1].clone());
    assert_eq!(after("--tools").as_deref(), Some("Read,Grep,Glob"));
    assert_eq!(after("--allowedTools").as_deref(), Some("Read,Grep,Glob"));
    assert_eq!(after("--permission-mode").as_deref(), Some("dontAsk"));
    assert_eq!(after("--add-dir").as_deref(), Some("/snap"));
    assert_eq!(after("--max-budget-usd").as_deref(), Some("10"));
    for flag in [
        "-p",
        "--restricted",
        "--strict-mcp-config",
        "--no-session-persistence",
        "--json-schema",
    ] {
        assert!(a.iter().any(|x| x == flag), "{flag}");
    }
    let line = a.join(" ");
    for never in [
        "Bash",
        "Edit",
        "Write",
        "WebFetch",
        "dangerously",
        "bypassPermissions",
        "--mcp-config",
    ] {
        assert!(!line.contains(never), "{never} in {line}");
    }
    // The answer schema is valid JSON and names every category.
    let schema: Value = serde_json::from_str(&after("--json-schema").unwrap()).unwrap();
    assert!(
        schema["properties"]["findings"]["items"]["properties"]["category"]["enum"]
            .as_array()
            .unwrap()
            .len()
            > 20
    );
}

#[test]
fn a_job_carries_the_rule_findings_about_its_files_but_not_grouped_ones() {
    let packets = [
        packet("p1", "skills", &["a.md", "b.md"]),
        packet("p2", "knowledge", &["c.md"]),
    ];
    let rules = [
        rule("c0001", &["a.md"], 1),
        rule("c0002", &["c.md"], 1),
        rule("c0003", &["a.md", "c.md"], 900),
    ];
    let js = jobs("s1", &packets, &rules);
    assert_eq!(
        js[0]
            .rules
            .iter()
            .map(|r| r.id.as_str())
            .collect::<Vec<_>>(),
        ["c0001"]
    );
    assert_eq!(
        js[1]
            .rules
            .iter()
            .map(|r| r.id.as_str())
            .collect::<Vec<_>>(),
        ["c0002"]
    );
    assert!(js[0].skill_packet() && !js[1].skill_packet());
    let e = estimate(&js);
    assert_eq!(
        (e.passes, e.files, e.tokens),
        (2, 3, 3 * TOKENS_PER_FILE + 2 * TOKENS_PER_PASS)
    );

    let p = prompt(&js[0], Path::new("/snap"));
    assert!(p.starts_with("# Deep scan protocol v2"));
    assert!(p.contains("- `a.md`\n- `b.md`\n"));
    assert!(p.contains("`c0001` high `skills.description-length`"));
    assert!(p.contains("`areas` is required") && p.contains("`/snap`"));
}

#[test]
fn the_answer_comes_from_structured_output_or_a_fenced_block() {
    let a = answer("p1", &["a.md"], vec![]);
    let r = parse_claude(&result_json(Some(&a), "success", 0.5));
    assert_eq!(r.answer.as_ref(), Some(&a));
    assert_eq!(
        (r.cost_usd, r.tokens, r.subtype.as_str()),
        (Some(0.5), Some(175), "success")
    );

    let text = format!(
        "Here it is.\n```json\n{}\n```\n",
        serde_json::to_string(&a).unwrap()
    );
    let fenced = json!({"type": "result", "subtype": "success", "result": text}).to_string();
    assert_eq!(parse_claude(&format!("noise\n{fenced}")).answer, Some(a));

    let stopped = parse_claude(&result_json(None, "error_max_budget_usd", 5.0));
    assert!(stopped.answer.is_none());
    assert_eq!(
        stopped.problem.as_deref(),
        Some("the agent stopped: error_max_budget_usd")
    );
    assert!(
        parse_claude("not json")
            .problem
            .unwrap()
            .contains("no result")
    );
    let wrong = json!({"type": "result", "subtype": "success", "structured_output": {"pass": 1}})
        .to_string();
    assert!(parse_claude(&wrong).problem.unwrap().contains("pass shape"));

    // As the CLI reports an API error: "success", but is_error, and why.
    let failed = json!({"type": "result", "subtype": "success", "is_error": true, "terminal_reason": "api_error",
        "result": "There's an issue with the selected model.", "total_cost_usd": 0, "permission_denials": []}).to_string();
    let r = parse_claude(&failed);
    assert!(!r.stopped && r.answer.is_none());
    assert_eq!(
        r.problem.as_deref(),
        Some("the agent failed (api_error): There's an issue with the selected model.")
    );
    let denied = json!({"type": "result", "subtype": "success", "structured_output": a_value(),
        "permission_denials": [{"tool_name": "Read", "tool_input": {"file_path": "/etc/hosts"}}]})
    .to_string();
    assert_eq!(parse_claude(&denied).denied, ["Read"]);
}

fn a_value() -> Value {
    serde_json::to_value(answer("p1", &["a.md"], vec![])).unwrap()
}

#[test]
fn a_pass_is_complete_only_with_a_whole_ledger_and_no_stop() {
    let job = &jobs("s1", &[packet("p1", "skills", &["a.md", "b.md"])], &[])[0];
    let run = |stdout: String, timed_out: bool| AgentRun {
        stdout,
        timed_out,
        millis: 9,
        ..AgentRun::default()
    };

    let full = answer("p1", &["a.md", "b.md"], vec![]);
    let r = judge(job, &run(result_json(Some(&full), "success", 1.0), false));
    assert_eq!((r.state.as_str(), r.reason.as_deref()), ("complete", None));
    assert!(r.coverage.complete);

    let half = answer("p1", &["a.md"], vec![]);
    let r = judge(job, &run(result_json(Some(&half), "success", 1.0), false));
    assert_eq!(r.state, "incomplete");
    assert_eq!(r.coverage.missing, ["b.md"]);
    assert_eq!(r.reason.as_deref(), Some("the ledger covers 1 of 2 files"));

    // U8: a pass stopped at its budget is incomplete, and says why.
    let r = judge(
        job,
        &run(result_json(None, "error_max_budget_usd", 5.0), false),
    );
    assert_eq!(
        (r.state.as_str(), r.reason.as_deref()),
        (
            "incomplete",
            Some("the agent stopped: error_max_budget_usd")
        )
    );
    let r = judge(job, &run(String::new(), true));
    assert_eq!(
        (r.state.as_str(), r.reason.as_deref()),
        ("incomplete", Some("stopped at its time limit"))
    );
    let r = judge(job, &run("garbage".to_owned(), false));
    assert_eq!(r.state, "failed");

    let other = answer("p9", &["a.md", "b.md"], vec![]);
    let r = judge(job, &run(result_json(Some(&other), "success", 1.0), false));
    assert_eq!(r.answer.unwrap().pass, "p1");
    assert_eq!(r.reason.as_deref(), Some("answered as p9; recorded as p1"));
}

/// Answers each pass with a full ledger, at a dollar a pass.
struct Scripted;

impl Agent for Scripted {
    fn run(&self, prompt: &str, workdir: &Path) -> AgentRun {
        assert!(
            workdir.is_dir() && std::fs::read_dir(workdir).unwrap().next().is_none(),
            "an empty folder of its own"
        );
        let pass = prompt
            .split("- **Pass:** `")
            .nth(1)
            .unwrap()
            .split('`')
            .next()
            .unwrap()
            .to_owned();
        let files: Vec<&str> = prompt
            .lines()
            .filter_map(|l| l.strip_prefix("- `"))
            .map(|l| l.trim_end_matches('`'))
            .collect();
        let a = answer(&pass, &files, vec![]);
        AgentRun {
            stdout: result_json(Some(&a), "success", 1.0),
            exit_code: Some(0),
            ..AgentRun::default()
        }
    }
}

#[test]
fn passes_run_in_parallel_and_stop_starting_at_the_scans_budget() {
    let packets: Vec<Packet> = (1..=5)
        .map(|i| packet(&format!("p{i}"), "doctrine", &[&format!("f{i}.md")]))
        .collect();
    let js = jobs("s1", &packets, &[]);
    let work = tempfile::tempdir().unwrap();
    let heard = Mutex::new(Vec::new());
    let all = run_passes(
        &js,
        Path::new("/snap"),
        &Scripted,
        work.path(),
        3,
        None,
        &|r| heard.lock().unwrap().push(r.pass.clone()),
    );
    assert_eq!(
        all.iter().map(|r| r.pass.as_str()).collect::<Vec<_>>(),
        ["p1", "p2", "p3", "p4", "p5"]
    );
    assert!(all.iter().all(|r| r.state == "complete"), "{all:?}");
    assert_eq!(heard.lock().unwrap().len(), 5);

    let work = tempfile::tempdir().unwrap();
    let capped = run_passes(
        &js,
        Path::new("/snap"),
        &Scripted,
        work.path(),
        1,
        Some(2.0),
        &|_| {},
    );
    let states: Vec<&str> = capped.iter().map(|r| r.state.as_str()).collect();
    assert_eq!(
        states,
        ["complete", "complete", "not-run", "not-run", "not-run"]
    );
    assert_eq!(
        capped[2].reason.as_deref(),
        Some("the scan reached its budget")
    );
}

#[test]
fn assembly_checks_ledgers_merges_duplicates_and_records_retractions() {
    let packets = [
        packet("p1", "skills", &["a.md", "b.md"]),
        packet("p2", "knowledge", &["c.md", "d.md"]),
    ];
    let rules = [rule("c0001", &["a.md"], 1), rule("c0002", &["c.md"], 1)];
    let js = jobs("s1", &packets, &rules);
    let mut a1 = answer(
        "p1",
        &["a.md", "b.md"],
        vec![
            finding("overlap", "medium", &["a.md", "c.md"], "merge"),
            finding("made-up", "low", &["b.md"], "rename"),
            finding("quality", "low", &["a.md"], "whatever"),
        ],
    );
    a1.retractions = vec![
        Retraction {
            id: "c0001".to_owned(),
            reason: "The rule misread a folded description.".to_owned(),
        },
        Retraction {
            id: "c9999".to_owned(),
            reason: "No such finding.".to_owned(),
        },
    ];
    a1.areas = Some(
        json!({"domain": "design", "areas": [{"id": "ui", "title": "UI", "hub": "a"}], "unassigned": ["b"], "merges": []}),
    );
    let a2 = answer(
        "p2",
        &["c.md"],
        vec![finding("overlap", "high", &["c.md", "a.md"], "decide")],
    );
    let results = vec![
        judge(
            &js[0],
            &AgentRun {
                stdout: result_json(Some(&a1), "success", 1.5),
                ..AgentRun::default()
            },
        ),
        judge(
            &js[1],
            &AgentRun {
                stdout: result_json(Some(&a2), "success", 0.5),
                ..AgentRun::default()
            },
        ),
    ];
    assert_eq!(
        results[1].state, "incomplete",
        "d.md is missing from p2's ledger"
    );

    let a = assemble("s1", &js, &results, &rules).unwrap();
    let s = &a.summary;
    assert_eq!(s.passes_complete, ["p1"]);
    assert_eq!(s.passes_incomplete, ["p2"]);
    assert_eq!((s.assigned, s.covered), (4, 3));
    assert_eq!(
        (s.agent_findings_raw, s.agent_findings_merged),
        (4, 3),
        "the two overlaps on a and c merge"
    );
    assert_eq!(
        (s.retracted, s.findings),
        (1, 4),
        "c0001 retracted; c0002 and three agent findings"
    );
    assert_eq!(s.cost_usd, 2.0);
    assert_eq!(s.tokens, 350);
    assert_eq!(s.problem_count, 1, "{:?}", s.problems);
    assert!(s.problems[0].contains("c9999"));
    assert!(!s.ok());

    assert_eq!(a.retracted[0]["retraction"]["pass"], "p1");
    let overlap = a
        .findings
        .iter()
        .find(|f| f["category"] == "overlap")
        .unwrap();
    assert_eq!(overlap["severity"], "high", "the more severe wins");
    assert_eq!(
        overlap["evidence"].as_array().unwrap().len(),
        2,
        "with both passes' evidence"
    );
    assert_eq!(overlap["fix_kind"], "decide");
    let other = a
        .findings
        .iter()
        .find(|f| f["category"] == "other")
        .unwrap();
    assert!(other["summary"].as_str().unwrap().starts_with("[made-up] "));
    assert_eq!(other["fix_kind"], "edit", "rename maps to edit");
    let quality = a
        .findings
        .iter()
        .find(|f| f["category"] == "quality")
        .unwrap();
    assert_eq!(
        quality["fix_kind"], "decide",
        "an unknown fix kind is a decision"
    );
    assert!(
        a.findings
            .iter()
            .all(|f| f["id"].as_str().unwrap().starts_with("f-s1-"))
    );

    // The ledger still covers d.md, saying why.
    let d = a.ledger.iter().find(|e| e["path"] == "d.md").unwrap();
    assert_eq!(d["status"], "skipped");
    assert!(d["reason"].as_str().unwrap().starts_with("not reached: "));
    assert_eq!(a.ledger.len(), 4);

    let overlap_id = overlap["id"].as_str().unwrap().to_owned();
    assert_eq!(a.synthesis.spans_packets, std::slice::from_ref(&overlap_id));
    assert!(a.synthesis.decisions.contains(&overlap_id));
    assert_eq!(a.synthesis.domains["design"].passes, ["p1"]);
    assert_eq!(a.synthesis.domains["design"].unassigned, ["b"]);
}

#[test]
fn the_gate_blocks_a_denied_term_and_needs_a_list() {
    let deny = Deny::parse("# terms that stay here\nAcme Corp\nzephyr  # a codename\n\n");
    assert_eq!(
        deny.hits("Work for ACME corp and Zephyr."),
        ["acme corp", "zephyr"]
    );
    assert!(
        deny.hits("zephyrs and acme corporate").is_empty(),
        "whole words only"
    );

    let packets = [packet("p1", "doctrine", &["a.md"])];
    let js = jobs("s1", &packets, &[]);
    let mut f = finding("wall-leak", "critical", &["a.md"], "move");
    f["summary"] = json!("Notes about the Zephyr launch in a personal file.");
    let ans = answer("p1", &["a.md"], vec![f]);
    let results = [judge(
        &js[0],
        &AgentRun {
            stdout: result_json(Some(&ans), "success", 0.1),
            ..AgentRun::default()
        },
    )];
    let a = assemble("s1", &js, &results, &[]).unwrap();
    assert!(a.summary.ok(), "{:?}", a.summary.problems);

    let dir = tempfile::tempdir().unwrap();
    assert_eq!(
        write_assembly(dir.path(), &a, Some(&deny)).unwrap(),
        Gate::Blocked(vec!["zephyr".to_owned()])
    );
    assert!(!dir.path().join("summary.md").exists());
    assert!(
        dir.path().join("findings-all.jsonl").exists(),
        "raw findings stay in the folder"
    );
    assert_eq!(write_assembly(dir.path(), &a, None).unwrap(), Gate::NoList);
    assert_eq!(
        write_assembly(dir.path(), &a, Some(&Deny::parse("# empty"))).unwrap(),
        Gate::NoList
    );
    let clean = Deny::parse("acme corp");
    match write_assembly(dir.path(), &a, Some(&clean)).unwrap() {
        Gate::Written(p) => {
            let text = std::fs::read_to_string(p).unwrap();
            assert!(
                text.contains("1 of 1 files") && text.contains("Zephyr launch"),
                "{text}"
            );
            assert!(!text.contains("a quote"), "no evidence quotes");
        }
        g => panic!("{g:?}"),
    }
}

#[test]
fn a_scan_folder_is_new_outside_git_and_outside_the_snapshot() {
    let root = tempfile::tempdir().unwrap();
    let snap = root.path().join("snap");
    std::fs::create_dir_all(&snap).unwrap();
    assert!(
        prepare(&snap.join("scan"), &snap)
            .unwrap_err()
            .contains("inside the snapshot")
    );
    let used = root.path().join("used");
    std::fs::create_dir_all(&used).unwrap();
    std::fs::write(used.join("x"), "x").unwrap();
    assert!(prepare(&used, &snap).unwrap_err().contains("isn't empty"));
    let repo = root.path().join("repo");
    std::fs::create_dir_all(repo.join(".git")).unwrap();
    assert!(
        prepare(&repo.join("scan"), &snap)
            .unwrap_err()
            .contains("git work tree")
    );
    assert!(
        !repo.join("scan").exists(),
        "a refused folder isn't left behind"
    );

    let out = root.path().join("scan");
    prepare(&out, &snap).unwrap();
    let packets = [packet("p1", "doctrine", &["a.md"])];
    let rules = [rule("c0001", &["a.md"], 1)];
    let js = jobs("s1", &packets, &rules);
    save_jobs(&out, &js, &rules).unwrap();
    let r = judge(
        &js[0],
        &AgentRun {
            stdout: result_json(Some(&answer("p1", &["a.md"], vec![])), "success", 0.1),
            ..AgentRun::default()
        },
    );
    save_result(&out, &r).unwrap();
    let (j2, r2, rules2) = load(&out).unwrap();
    assert_eq!((j2, r2, rules2.to_vec()), (js, vec![r], rules.to_vec()));
}

#[cfg(unix)]
#[test]
fn a_process_gets_its_input_and_stops_at_its_time() {
    let dir = tempfile::tempdir().unwrap();
    let sh = Path::new("/bin/sh");
    let r = run_process(
        sh,
        &["-c".to_owned(), "pwd; cat".to_owned()],
        "the prompt",
        dir.path(),
        Duration::from_secs(10),
    );
    assert_eq!(r.exit_code, Some(0));
    assert!(r.stdout.ends_with("the prompt"), "{}", r.stdout);
    let real = dir.path().canonicalize().unwrap();
    assert_eq!(
        Path::new(r.stdout.lines().next().unwrap())
            .canonicalize()
            .unwrap(),
        real,
        "it runs in its folder"
    );

    let r = run_process(
        sh,
        &["-c".to_owned(), "sleep 20".to_owned()],
        "",
        dir.path(),
        Duration::from_millis(300),
    );
    assert!(r.timed_out && r.millis < 10_000, "{r:?}");
    let missing = run_process(
        Path::new("/no/such/program"),
        &[],
        "",
        dir.path(),
        Duration::from_secs(1),
    );
    assert!(missing.stderr.contains("couldn't start"));
}

#[cfg(unix)]
#[test]
fn a_child_left_holding_the_output_doesnt_outlast_the_run() {
    let dir = tempfile::tempdir().unwrap();
    let sh = Path::new("/bin/sh");
    // The program ends at once, but leaves a child that keeps its output open for a minute.
    let r = run_process(
        sh,
        &[
            "-c".to_owned(),
            "echo started; sleep 60 & echo done".to_owned(),
        ],
        "",
        dir.path(),
        Duration::from_secs(30),
    );
    assert_eq!(r.exit_code, Some(0), "{r:?}");
    assert!(!r.timed_out);
    assert!(
        r.stdout.contains("started") && r.stdout.contains("done"),
        "{r:?}"
    );
    assert!(r.millis < 10_000, "waited for the child: {r:?}");

    // The program itself hangs past its time, and its child holds the output: both stop.
    let r = run_process(
        sh,
        &[
            "-c".to_owned(),
            "echo begun; sleep 60 & sleep 60".to_owned(),
        ],
        "",
        dir.path(),
        Duration::from_millis(500),
    );
    assert!(r.timed_out, "{r:?}");
    assert!(r.stdout.contains("begun"), "{r:?}");
    assert!(r.millis < 10_000, "waited for the child: {r:?}");
}

#[cfg(unix)]
#[test]
fn a_program_that_never_reads_its_input_still_stops_at_its_time() {
    let dir = tempfile::tempdir().unwrap();
    let big = "x".repeat(4 << 20);
    let r = run_process(
        Path::new("/bin/sh"),
        &["-c".to_owned(), "sleep 60".to_owned()],
        &big,
        dir.path(),
        Duration::from_millis(500),
    );
    assert!(r.timed_out && r.millis < 10_000, "{r:?}");
}

#[cfg(unix)]
#[test]
fn claude_code_is_called_with_the_prompt_on_standard_input() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let fake = dir.path().join("claude");
    let seen = dir.path().join("seen");
    // Records its arguments and input, then answers as Claude Code would.
    let answer_json =
        result_json(Some(&answer("p1", &["a.md"], vec![])), "success", 0.25).replace('\'', "");
    std::fs::write(
        &fake,
        format!(
            "#!/bin/sh\nprintf '%s\\n' \"$@\" > '{}'\ncat > '{}.in'\necho '{answer_json}'\n",
            seen.display(),
            seen.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut c = ClaudeCode::new(Path::new("/snap"));
    c.program = fake;
    let js = jobs("s1", &[packet("p1", "doctrine", &["a.md"])], &[]);
    let work = dir.path().join("work");
    let results = run_passes(&js, Path::new("/snap"), &c, &work, 1, None, &|_| {});
    assert_eq!(results[0].state, "complete", "{:?}", results[0]);
    assert_eq!(results[0].cost_usd, Some(0.25));
    let args = std::fs::read_to_string(&seen).unwrap();
    assert!(args.lines().any(|l| l == "--restricted"));
    let input = std::fs::read_to_string(dir.path().join("seen.in")).unwrap();
    assert!(input.starts_with("# Deep scan protocol v2") && input.contains("- `a.md`"));
}
