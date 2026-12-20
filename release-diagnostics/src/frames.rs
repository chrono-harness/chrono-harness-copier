//! Source coordinates and excerpts printed by the original plan and publish commands.
pub type OriginalFrame = (&'static str, &'static str, usize, usize, usize, usize);

// verus-boundary 5d39e7c9f4153519f5a5d8af4176d47c345e06c25dbe0f8231a84c7a0636d5a5 Look up static historical CPython frame coordinates by receipt key.
pub fn original(site: &str) -> Option<OriginalFrame> {
    Some(match site {
        "config.require" => (r##"plan"##, r##"config_at"##, 32, 32, 4, 87),
        "require.raise" => (r##"plan"##, r##"require"##, 19, 19, 8, 33),
        "event.route" => (r##"plan"##, r##"event_plan"##, 335, 335, 12, 54),
        "route.judge" => (r##"plan"##, r##"event_route"##, 256, 260, 22, 6),
        "judge.raise" => (r##"plan"##, r##"judge"##, 41, 41, 8, 90),
        "route.repository_get" => (r##"plan"##, r##"event_route"##, 258, 258, 32, 41),
        "route.branch_get" => (r##"plan"##, r##"event_route"##, 259, 259, 50, 83),
        "plan.repository" => (r##"plan"##, r##"<module>"##, 359, 359, 24, 55),
        "plan.event_path" => (r##"plan"##, r##"<module>"##, 359, 359, 73, 104),
        "plan.event_name" => (r##"plan"##, r##"<module>"##, 360, 360, 24, 55),
        "plan.workflow_sha" => (r##"plan"##, r##"<module>"##, 360, 360, 57, 81),
        "plan.read_event" => (r##"plan"##, r##"<module>"##, 359, 359, 68, 117),
        "plan.decode_event" => (r##"plan"##, r##"<module>"##, 359, 359, 57, 118),
        "plan.call" => (r##"plan"##, r##"<module>"##, 359, 360, 13, 82),
        "plan.output_variable" => (r##"plan"##, r##"<module>"##, 362, 362, 14, 41),
        "plan.open_output" => (r##"plan"##, r##"<module>"##, 362, 362, 9, 47),
        "api.check_output" => (r##"plan"##, r##"api"##, 23, 23, 22, 66),
        "config.api" => (r##"plan"##, r##"config_at"##, 33, 33, 10, 84),
        "event.source_config" => (r##"plan"##, r##"event_plan"##, 355, 355, 16, 45),
        "event.receipt_config" => (r##"plan"##, r##"event_plan"##, 352, 352, 24, 61),
        "event.workflow_config" => (r##"plan"##, r##"event_plan"##, 338, 338, 20, 55),
        "publish.repository" => (r##"publish"##, r##"<module>"##, 20, 20, 7, 38),
        "publish.call" => (r##"publish"##, r##"<module>"##, 224, 224, 4, 10),
        "main.input_generator" => (r##"publish"##, r##"<genexpr>"##, 144, 144, 22, 35),
        "main.inputs" => (r##"publish"##, r##"main"##, 144, 144, 4, 18),
        "main.config" => (r##"publish"##, r##"main"##, 145, 145, 13, 33),
        "main.dist" => (r##"publish"##, r##"main"##, 149, 149, 16, 34),
        "main.preview" => (r##"publish"##, r##"main"##, 164, 164, 17, 38),
        "request.token" => (r##"publish"##, r##"request"##, 25, 25, 56, 78),
        "request.open" => (r##"publish"##, r##"request"##, 28, 28, 13, 37),
        "optional.request" => (r##"publish"##, r##"optional"##, 38, 38, 15, 28),
        "tag.optional" => (r##"publish"##, r##"by_tag"##, 46, 46, 13, 45),
        "tag.page" => (r##"publish"##, r##"by_tag"##, 52, 52, 19, 64),
        "landing.refs" => (
            r##"publish"##,
            r##"published_landing_preview"##,
            125,
            125,
            11,
            54,
        ),
        "landing.optional" => (
            r##"publish"##,
            r##"published_landing_preview"##,
            135,
            135,
            18,
            51,
        ),
        "main.landing" => (r##"publish"##, r##"main"##, 154, 154, 19, 54),
        "main.tag" => (r##"publish"##, r##"main"##, 158, 158, 14, 25),
        "main.preview_ref" => (r##"publish"##, r##"main"##, 165, 165, 41, 74),
        "main.preview_release" => (r##"publish"##, r##"main"##, 172, 172, 22, 56),
        "main.replayed_head" => (r##"publish"##, r##"main"##, 182, 182, 41, 70),
        "main.current" => (r##"publish"##, r##"main"##, 201, 201, 14, 30),
        "main.draft" => (r##"publish"##, r##"main"##, 209, 209, 12, 28),
        "main.head" => (r##"publish"##, r##"main"##, 215, 215, 15, 44),
        "main.publish" => (r##"publish"##, r##"main"##, 219, 219, 16, 73),
        _ => return None,
    })
}

// verus-boundary 7a93c3f9ba17ed3f9ff7cae5f16efa92a611ffd24bdbfbe6e877e279898be322 Read the retained Python source excerpts for a named script.
pub fn excerpts(script: &str) -> &'static [(usize, &'static str)] {
    match script {
        "plan" => &[
            (19, r##"        raise ValueError(message)"##),
            (
                23,
                r##"    return json.loads(subprocess.check_output(["gh", "api", path]))"##,
            ),
            (
                32,
                r##"    require(re.fullmatch(r"[0-9a-f]{40}", sha), "release config requires a commit SHA")"##,
            ),
            (
                33,
                r##"    doc = api(f"repos/{repository}/contents/.chrono-harness/release.json?ref={sha}")"##,
            ),
            (
                41,
                r##"        raise ValueError(result.stderr.strip() or f"{command} exited {result.returncode}")"##,
            ),
            (
                256,
                r##"    return json.loads(judge("template-promotion-v1", {"##,
            ),
            (
                257,
                r##"        "kind": "event", "repository": repository, "event_name": event_name,"##,
            ),
            (
                258,
                r##"        "event": {"repository": event.get("repository"), "ref": event.get("ref"),"##,
            ),
            (
                259,
                r##"                  "workflow_run": {"head_branch": event.get("workflow_run", {}).get("head_branch")}}"##,
            ),
            (260, r##"    }))"##),
            (
                335,
                r##"    route = event_route(repository, event, event_name)"##,
            ),
            (
                338,
                r##"        publisher = config_at(repository, workflow_sha)"##,
            ),
            (
                352,
                r##"        source_config = config_at(repository, receipt["sha"])"##,
            ),
            (
                355,
                r##"    return plan(config_at(repository, source), repository, event, event_name, route=route)"##,
            ),
            (
                359,
                r##"    result = event_plan(os.environ["GITHUB_REPOSITORY"], json.loads(Path(os.environ["GITHUB_EVENT_PATH"]).read_text()),"##,
            ),
            (
                360,
                r##"                        os.environ["GITHUB_EVENT_NAME"], os.environ["GITHUB_SHA"])"##,
            ),
            (
                362,
                r##"    with open(os.environ["GITHUB_OUTPUT"], "a") as output:"##,
            ),
        ],
        "publish" => &[
            (20, r##"repo = os.environ["GITHUB_REPOSITORY"]"##),
            (
                25,
                r##"                  headers={"Authorization": "Bearer " + os.environ["GH_TOKEN"],"##,
            ),
            (28, r##"        with urlopen(req, timeout=45) as reply:"##),
            (38, r##"        return request(path)"##),
            (46, r##"    public = optional("releases/tags/" + tag)"##),
            (
                52,
                r##"        releases = request(f"releases?per_page=100&page={page}")"##,
            ),
            (
                125,
                r##"    refs = request("git/matching-refs/tags/" + prefix)"##,
            ),
            (
                135,
                r##"        release = optional("releases/tags/" + name)"##,
            ),
            (
                144,
                r##"    mode, tag, sha = (os.environ[k] for k in ("MODE", "TAG", "SOURCE_SHA"))"##,
            ),
            (145, r##"    config = config_at(repo, sha)"##),
            (149, r##"    dist = Path(os.environ["DIST"])"##),
            (
                154,
                r##"        existing = published_landing_preview(tag, sha)"##,
            ),
            (158, r##"    release = by_tag(tag)"##),
            (164, r##"        parent = os.environ["PREVIEW"]"##),
            (
                165,
                r##"        check_ref("tags/" + parent, sha, request("git/ref/tags/" + parent))"##,
            ),
            (
                172,
                r##"        check_release(request("releases/tags/" + parent), parent, True, False, assets)"##,
            ),
            (
                182,
                r##"            check_ref("heads/main", sha, request("git/ref/heads/main"))"##,
            ),
            (201, r##"    current = request(address)"##),
            (209, r##"    draft = request(address)"##),
            (215, r##"        main = request("git/ref/heads/main")"##),
            (
                219,
                r##"    published = request(address, method="PATCH", data=b'{"draft":false}')"##,
            ),
            (224, r##"    main()"##),
        ],
        _ => &[],
    }
}
