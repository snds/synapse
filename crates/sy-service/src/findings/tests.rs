use super::*;
use sy_check::projects::ProjectFinding;
use sy_check::{Issue, Severity};

fn issue(check: &str, severity: Severity, node: &str) -> Issue {
    Issue {
        check: check.to_owned(),
        severity,
        category: "structure".to_owned(),
        nodes: vec![node.to_owned()],
        count: 1,
        line: None,
        summary: format!("{check} in {node}"),
        fix: "Fix it.".to_owned(),
        fix_kind: "edit".to_owned(),
    }
}

fn report(issues: Vec<Issue>) -> CheckReport {
    CheckReport {
        issues,
        migrated: true,
        files: 10,
    }
}

/// Monday 16 November 2026 at `h:m`, an hour east of UTC.
fn mon(h: u32, m: u32) -> DateTime<FixedOffset> {
    FixedOffset::east_opt(3600)
        .unwrap()
        .with_ymd_and_hms(2026, 11, 16, h, m, 0)
        .unwrap()
}

fn plan() -> Plan {
    Plan::default()
}

#[test]
fn the_digest_week_runs_from_monday_at_seven_to_the_next() {
    let p = plan();
    // Before 07:00 on a Monday, the week began the Monday before.
    assert_eq!(last_boundary(mon(6, 59), &p), mon(7, 0) - Duration::days(7));
    assert_eq!(last_boundary(mon(7, 0), &p), mon(7, 0));
    assert_eq!(next_boundary(mon(7, 0), &p), mon(7, 0) + Duration::days(7));
    // Thursday: the week began on Monday.
    let thu = mon(12, 0) + Duration::days(3);
    assert_eq!(last_boundary(thu, &p), mon(7, 0));
    // Another day and time from Settings.
    let fri = Plan {
        day: Weekday::Fri,
        at: NaiveTime::from_hms_opt(17, 30, 0).unwrap(),
        all_live: false,
    };
    let b = last_boundary(mon(12, 0), &fri);
    assert_eq!(b.weekday(), Weekday::Fri);
    assert_eq!(b, mon(17, 30) - Duration::days(3));
    // The daily lint.
    assert_eq!(next_daily(mon(6, 0), p.at), mon(7, 0));
    assert_eq!(next_daily(mon(7, 0), p.at), mon(7, 0) + Duration::days(1));
}

#[test]
fn the_plan_reads_settings_and_keeps_defaults_for_what_does_not_read() {
    let who = Reader {
        device: "desk".to_owned(),
        surface: "tray",
        persona: None,
    };
    let set = |k: &str, v: Value| json!({"key": k, "scope": {"kind": "everywhere"}, "value": v});
    assert_eq!(Plan::from_prefs(&[], &who), Plan::default());
    let list = vec![
        set(LINT_AT, json!("06:15")),
        set(DIGEST_DAY, json!("friday")),
        set(ALL_LIVE, json!(true)),
    ];
    let p = Plan::from_prefs(&list, &who);
    assert_eq!(p.at, NaiveTime::from_hms_opt(6, 15, 0).unwrap());
    assert_eq!(p.day, Weekday::Fri);
    assert!(p.all_live);
    let bad = vec![set(LINT_AT, json!("7am")), set(DIGEST_DAY, json!(3))];
    assert_eq!(Plan::from_prefs(&bad, &who), Plan::default());
}

#[test]
fn each_finding_is_marked_live_or_digest_and_given_its_area() {
    let r = report(vec![
        issue("links.resolve", Severity::High, "03-skills/a/SKILL.md"),
        issue(
            "skills.description-length",
            Severity::Low,
            "03-skills/b/SKILL.md",
        ),
        issue("facts.stale", Severity::Medium, "08-knowledge/x.md"),
        issue(
            "batons.size",
            Severity::Low,
            "07-projects/26-a/SESSION-STATE.md",
        ),
        issue(
            "projects.next-action",
            Severity::Low,
            "07-projects/26-a/SESSION-STATE.md",
        ),
    ]);
    // The organising checks filed the two project issues under 26-a, with their rule.
    let projects = vec![ProjectCheck {
        folder: "07-projects/26-a".into(),
        title: "A".into(),
        baton: Some("07-projects/26-a/SESSION-STATE.md".into()),
        project: true,
        findings: vec![
            ProjectFinding {
                issue: r.issues[3].clone(),
                rule: "layout:07-projects/*/SESSION-STATE.md".into(),
                route: FindingRoute::Ask,
                delivery: FindingDelivery::Digest,
            },
            ProjectFinding {
                issue: r.issues[4].clone(),
                rule: "layout:07-projects/*/SESSION-STATE.md".into(),
                route: FindingRoute::Ask,
                delivery: FindingDelivery::Live,
            },
        ],
    }];
    let f = findings_of(&r, &projects);
    let by = |c: &str| f.iter().find(|x| x.check == c).unwrap();
    // A dead link misleads agents: live (D267). Its area is the workspace.
    assert!(by("links.resolve").live);
    assert_eq!(by("links.resolve").area, "workspace");
    assert_eq!(by("links.resolve").severity, "high");
    // A long description only waits for the digest.
    assert!(!by("skills.description-length").live);
    // A fact out of date misleads: live, and knowledge.
    assert!(by("facts.stale").live);
    assert_eq!(by("facts.stale").area, "knowledge");
    // Project findings carry their project's rule and route.
    assert!(!by("batons.size").live);
    assert_eq!(by("batons.size").area, "projects");
    assert!(by("projects.next-action").live);
    assert!(by("projects.next-action").ask);
    assert_eq!(
        by("projects.next-action").rule.as_deref(),
        Some("layout:07-projects/*/SESSION-STATE.md")
    );
}

fn found(checks: &[(&str, &str)]) -> Vec<Finding> {
    let r = report(
        checks
            .iter()
            .map(|(c, n)| issue(c, Severity::Low, n))
            .collect(),
    );
    findings_of(&r, &[])
}

#[test]
fn a_live_finding_alerts_once_after_it_settles_and_a_digest_one_never_does() {
    let p = plan();
    let mut s = State::default();
    let now = mon(9, 0);
    let f = found(&[
        ("links.resolve", "a.md"),
        ("skills.description-length", "b.md"),
    ]);
    // Just found: not yet, in case it's a file half written.
    assert!(s.observe(&f, now, &p).is_empty());
    // Two minutes on, the live one alerts; the digest one waits for the week.
    let alerts = s.observe(&f, now + SETTLE, &p);
    assert_eq!(alerts.len(), 1);
    assert_eq!(alerts[0].check, "links.resolve");
    // Never twice.
    assert!(s.observe(&f, now + SETTLE * 3, &p).is_empty());
    let week = s.week.as_ref().unwrap();
    assert_eq!(week.new_count, 2);
    assert_eq!(week.live, 1);
}

#[test]
fn a_finding_fixed_before_it_settles_never_alerts() {
    let p = plan();
    let mut s = State::default();
    let f = found(&[("links.resolve", "a.md")]);
    assert!(s.observe(&f, mon(9, 0), &p).is_empty());
    assert!(s.observe(&[], mon(9, 1), &p).is_empty());
    assert!(s.observe(&[], mon(9, 5), &p).is_empty());
    let week = s.week.as_ref().unwrap();
    assert_eq!((week.new_count, week.cleared_count, week.live), (1, 1, 0));
}

#[test]
fn everything_live_alerts_digest_findings_too() {
    let mut p = plan();
    let mut s = State::default();
    let f = found(&[("skills.description-length", "b.md")]);
    s.observe(&f, mon(9, 0), &p);
    assert!(s.observe(&f, mon(9, 5), &p).is_empty());
    // A seasoned user switches everything live: the waiting one alerts on the next pass.
    p.all_live = true;
    assert_eq!(s.observe(&f, mon(9, 6), &p).len(), 1);
}

#[test]
fn the_week_closes_as_a_digest_with_its_counts_and_the_trend() {
    let p = plan();
    let mut s = State::default();
    let start = mon(9, 0);
    s.observe(
        &found(&[
            ("links.resolve", "a.md"),
            ("skills.x", "b.md"),
            ("skills.x", "c.md"),
        ]),
        start,
        &p,
    );
    s.observe(
        &found(&[
            ("links.resolve", "a.md"),
            ("skills.x", "b.md"),
            ("skills.x", "c.md"),
        ]),
        start + SETTLE,
        &p,
    );
    assert!(!s.digest_due(start + Duration::days(6), &p));
    // A thing fixed during the week.
    s.observe(
        &found(&[("skills.x", "b.md"), ("skills.x", "c.md")]),
        start + Duration::days(2),
        &p,
    );
    let next = mon(7, 0) + Duration::days(7);
    assert!(s.digest_due(next, &p));
    let d = s.close_week(next, &p, 3);
    assert_eq!(d.from, stamp(mon(7, 0)));
    assert_eq!(d.to, stamp(next));
    assert_eq!(d.open, 2);
    assert_eq!(d.open_before, None);
    assert_eq!(
        (d.new_count, d.cleared_count, d.live, d.waiting),
        (3, 1, 1, 3)
    );
    assert_eq!(d.cleared[0].check, "links.resolve");
    // The next week starts empty, and its digest compares with this one.
    assert!(!s.digest_due(next, &p));
    let w = s.week_now(next + Duration::days(1), &p, 0);
    assert_eq!((w.new_count, w.open, w.open_before), (0, 2, Some(2)));
    let d2 = s.close_week(next + Duration::days(7), &p, 0);
    assert_eq!(d2.open_before, Some(2));
    assert_eq!(s.digests.len(), 2);
    assert_eq!(s.digests[0], d2);
}

#[test]
fn a_service_off_for_weeks_issues_one_digest_for_the_whole_gap() {
    let p = plan();
    let mut s = State::default();
    s.observe(&found(&[("skills.x", "b.md")]), mon(9, 0), &p);
    let later = mon(9, 0) + Duration::days(23);
    assert!(s.digest_due(later, &p));
    let d = s.close_week(later, &p, 0);
    assert_eq!(d.to, stamp(mon(7, 0) + Duration::days(21)));
    assert!(!s.digest_due(later, &p));
}

#[test]
fn findings_lists_live_first_and_the_rest_by_area_with_quiet_areas_named() {
    let p = plan();
    let mut s = State::default();
    let f = found(&[
        ("skills.x", "b.md"),
        ("batons.size", "07-projects/a/SESSION-STATE.md"),
        ("links.resolve", "a.md"),
    ]);
    s.observe(&f, mon(9, 0), &p);
    s.last_lint = Some(stamp(mon(7, 0)));
    let v = s.view(mon(9, 0), &p);
    assert_eq!(v.live.len(), 1);
    assert_eq!(
        v.digest.iter().map(|f| f.area.as_str()).collect::<Vec<_>>(),
        ["workspace", "projects"]
    );
    assert_eq!(v.open, 3);
    assert_eq!(v.next_lint, stamp(mon(7, 0) + Duration::days(1)));
    assert_eq!(v.next_digest, stamp(mon(7, 0) + Duration::days(7)));
    assert!(v.quiet.contains(&"harnesses".to_owned()));
    assert!(!v.quiet.contains(&"projects".to_owned()));
}

#[test]
fn the_runner_lints_on_schedule_keeps_its_state_and_issues_the_digest() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join(FILE);
    let p = plan();
    let latest = report(vec![issue("links.resolve", Severity::High, "a.md")]);
    let mut r = Runner::at(path.clone());
    // The first pass only marks the time: the service checked when it started.
    let pass = r.tick(
        mon(9, 0),
        &p,
        Some(latest.clone()),
        || panic!("no lint on the first pass"),
        |_| Vec::new(),
        || 0,
    );
    assert!(pass.linted.is_none() && pass.alerts.is_empty());
    // Settled: the live finding alerts.
    let pass = r.tick(
        mon(9, 5),
        &p,
        Some(latest.clone()),
        || panic!("not due"),
        |_| Vec::new(),
        || 0,
    );
    assert_eq!(pass.alerts.len(), 1);
    // Kept on disk: a restart doesn't alert again.
    let mut r = Runner::at(path.clone());
    assert!(
        r.tick(
            mon(9, 10),
            &p,
            Some(latest.clone()),
            || None,
            |_| Vec::new(),
            || 0
        )
        .alerts
        .is_empty()
    );
    // Next morning at seven the lint runs, and its report is the one read.
    let tue = mon(7, 0) + Duration::days(1);
    let pass = r.tick(
        tue,
        &p,
        Some(latest.clone()),
        || Some(report(Vec::new())),
        |_| Vec::new(),
        || 0,
    );
    assert!(pass.linted.is_some());
    assert_eq!(r.state.open.len(), 0, "the link was fixed overnight");
    // Next Monday the digest goes out, counting the fixes that wait.
    let next = mon(7, 0) + Duration::days(7);
    let pass = r.tick(next, &p, None, || None, |_| Vec::new(), || 2);
    let digest = pass.digest.unwrap();
    assert_eq!(
        (
            digest.new_count,
            digest.cleared_count,
            digest.live,
            digest.waiting
        ),
        (1, 1, 1, 2)
    );
    assert_eq!(State::load(&path).digests.len(), 1);
}

#[test]
fn the_events_carry_counts_and_the_notices_hide_workspace_text_by_default() {
    let mut f = found(&[("links.resolve", "03-skills/secret/SKILL.md")]);
    f[0].summary = "A link in 03-skills/secret/SKILL.md goes nowhere".into();
    assert!(alert_event(&[]).is_none());
    let e = alert_event(&f).unwrap();
    assert_eq!(e["count"], 1);
    let n = crate::notices::for_event("finding", &e, false).unwrap();
    assert!(!n.body.contains("secret"), "{}", n.body);
    assert_eq!(n.link, "sy-app://health?tab=findings");
    let d = crate::notices::for_event("finding", &e, true).unwrap();
    assert!(d.body.contains("secret"), "details when allowed");
    assert_eq!(
        crate::notices::switch_for("finding"),
        Some(("notify.findings", true))
    );

    let digest = Digest {
        from: stamp(mon(7, 0) - Duration::days(7)),
        to: stamp(mon(7, 0)),
        issued: Some(stamp(mon(7, 0))),
        open: 6,
        open_before: Some(11),
        new: Vec::new(),
        new_count: 2,
        cleared: Vec::new(),
        cleared_count: 7,
        live: 2,
        waiting: 3,
    };
    let n = crate::notices::for_event("digest", &digest_event(&digest), false).unwrap();
    assert_eq!(n.title, "Your weekly digest is ready");
    assert_eq!(n.body, "6 findings open, down from 11. 2 new, 7 cleared.");
    assert_eq!(n.link, "sy-app://health?tab=digest");
    assert_eq!(
        crate::notices::switch_for("digest"),
        Some(("notify.digest", true))
    );
}
