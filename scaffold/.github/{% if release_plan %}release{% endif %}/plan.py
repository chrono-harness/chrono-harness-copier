"""Select the verified commit and release using GitHub and the consumer's landed lockfile."""
import base64
import json
import os
import re
import subprocess
import sys
from functools import cache
from pathlib import Path
from urllib.parse import urlencode


sys.path.insert(0, str(Path(__file__).absolute().parents[1]))
import delivery_decisions as decide


def require(ok, message):
    if not ok:
        raise ValueError(message)


def api(path):
    return json.loads(subprocess.check_output(["gh", "api", path]))


def paginated_rows(path, key):
    pages = json.loads(subprocess.check_output(["gh", "api", "--paginate", "--slurp", path]))
    return [row for page in pages for row in page[key]]


def config_at(repository, sha):
    require(re.fullmatch(r"[0-9a-f]{40}", sha), "release config requires a commit SHA")
    doc = api(f"repos/{repository}/contents/.chrono-harness/release.json?ref={sha}")
    return json.loads(base64.b64decode(doc["content"]))


def judge(command, request):
    result = subprocess.run(["chrono-host-release", command], input=json.dumps(request),
                            text=True, capture_output=True)
    if result.returncode:
        raise ValueError(result.stderr.strip() or f"{command} exited {result.returncode}")
    return result.stdout


def check_run(run, repository, branch, workflow, sha, *, landing=None):
    judge("template-run-v1", {"run": run, "repository": repository, "branch": branch,
                              "workflow": workflow, "sha": sha, **({"landing": landing} if landing else {})})


def successful_run(repository, branch, workflow, sha):
    query = urlencode({"event": "push", "branch": branch, "head_sha": sha,
                       "status": "success", "per_page": 1})
    path = f"repos/{repository}/actions/workflows/{workflow}/runs?{query}"
    runs = api(path)["workflow_runs"]
    if runs:
        return runs[0]
    # A workflow's filtered list can omit a push recorded on the commit (#204).
    # Locate it among this commit's runs before the caller verifies its evidence.
    by_commit = urlencode({"head_sha": sha, "per_page": 100})
    for run in paginated_rows(f"repos/{repository}/actions/runs?{by_commit}", "workflow_runs"):
        if decide.codeql_source(
            lambda: (run.get("repository") or {}).get("full_name") == repository
                    and (run.get("head_repository") or {}).get("full_name") == repository,
            lambda: run["path"] == f".github/workflows/{workflow}",
            lambda: run["event"] == "push",
            lambda: run["head_branch"] == branch,
            lambda: run["status"] == "completed",
            lambda: run["conclusion"] == "success",
            lambda: run["head_sha"] == sha,
        ):
            return run
    raise ValueError(f"no successful {workflow} push for {repository}@{sha}")


def attempt_jobs(repository, run_id, attempt):
    path = f"repos/{repository}/actions/runs/{run_id}/attempts/{attempt}/jobs?per_page=100"
    return paginated_rows(path, "jobs")


def landing_source(repository, run):
    # Resolve the upstream attempt from the checked workflow revision.
    from landed_dependency import codeql_attempt, select
    require(re.fullmatch(r"[0-9a-f]{40}", run["head_sha"]), "invalid landing workflow revision")
    contains(repository, run["head_sha"], "dev")
    if run["path"] == ".github/workflows/dependency-landing.yml":
        return pr_check_source(repository, run)
    title = re.fullmatch(r"CodeQL ([1-9][0-9]*)/([1-9][0-9]*)", run["display_title"])
    require(title and run["event"] in ("workflow_dispatch", "workflow_run"), "invalid landing event or CodeQL locator")
    codeql_id, attempt = map(int, title.groups())
    def read(path):
        return api(f"repos/{repository}/{path}")
    codeql = codeql_attempt(codeql_id, attempt, read)
    selected = select(repository, codeql, read)
    if selected is None:
        require(run["event"] == "workflow_run", "recovery requires an eligible dependency merge")
        return None, None
    source = {"id": run["id"], "attempt": run["run_attempt"], "event": run["event"],
              "codeql_run": codeql_id, "codeql_attempt": attempt}
    jobs = attempt_jobs(repository, source["id"], source["attempt"])
    return {**source, **selected}, {**source, "jobs": jobs}


def pr_check_source(repository, run):
    from landed_dependency import pr_check_landing
    config = config_at(repository, run["head_sha"])
    require(config["check"].get("pr_check_landings") is True and run["event"] == "workflow_run",
            "PR check landing is not enabled for this workflow")
    title = re.fullmatch(r"PR check ([1-9][0-9]*)/([1-9][0-9]*)", run["display_title"])
    require(title, "invalid PR check locator")
    run_id, attempt = map(int, title.groups())
    @cache
    def read(path):
        return api(f"repos/{repository}/{path}")

    upstream = read(f"actions/runs/{run_id}/attempts/{attempt}")
    require(upstream["id"] == run_id and upstream["run_attempt"] == attempt, "different PR check attempt")

    selected = pr_check_landing(repository, ".github/workflows/" + config["check"]["file"], upstream, read)
    if selected is None:
        return None, None
    source = {"id": run["id"], "attempt": run["run_attempt"], "event": run["event"],
              "pr_check_run": run_id, "pr_check_attempt": attempt}
    evidence = {**source, "jobs": attempt_jobs(repository, source["id"], source["attempt"]), "pr_check": upstream,
                "pull_request": read(f"pulls/{selected['pr']}"),
                "commit": read(f"commits/{selected['sha']}")}
    return {**source, **selected}, evidence


def landing_notes(sha, receipt):
    return f"Preview of {sha}\n\nDependency landing\n" + json.dumps(receipt, sort_keys=True)


def origin_for_preview(config, repository, selected, release):
    workflow = config["check"]["file"]
    body = (release or {}).get("body") or ""
    if "Dependency landing" in body:
        prefix = f"Preview of {selected}\n\nDependency landing\n"
        require(body.startswith(prefix), "invalid landing preview notes")
        stored = json.loads(body[len(prefix):])
        require(decide.codeql_attempt(
            lambda: type(stored["id"]) is int and stored["id"] > 0,
            lambda: type(stored["attempt"]) is int and stored["attempt"] > 0,
        ), "invalid preview attempt")
        run = api(f"repos/{repository}/actions/runs/{stored['id']}/attempts/{stored['attempt']}")
        require(decide.codeql_attempt(
            lambda: run["id"] == stored["id"],
            lambda: run["run_attempt"] == stored["attempt"],
        ), "different preview attempt")
        receipt, evidence = landing_source(repository, run)
        require(decide.recorded_landing(
            lambda: receipt,
            lambda: receipt["sha"] == selected,
            lambda: landing_notes(selected, receipt) == body,
        ), "preview notes disagree with dependency landing")
        return run, {"landing": evidence}
    return successful_run(repository, "dev", workflow, selected), {}


def check_acceptance(repository, run, consumer):
    jobs = attempt_jobs(repository, run["id"], run["run_attempt"])
    judge("template-acceptance-v1", {"jobs": jobs, "sha": run["head_sha"],
                                     "required_jobs": consumer["jobs"], "step": consumer["step"]})


def sha_of(repository, ref):
    obj = api(f"repos/{repository}/git/ref/{ref}")["object"]
    require(obj["type"] == "commit" and re.fullmatch(r"[0-9a-f]{40}", obj["sha"]),
            f"{ref} must point directly to a commit")
    return obj["sha"]


def pin_manifest(repository, binary, version, tool):
    tag, checksums = json.loads(judge("template-consumer-pin-v1", {
        "kind": "binary", "repository": repository, "binary": binary, "version": version, "tool": tool}))
    return tag, checksums


def check_release(release, tag, prerelease, draft, assets):
    judge("template-release-v1", {"release": release, "tag": tag, "prerelease": prerelease,
                                  "draft": draft, "assets": assets})


def public_preview(repository, tag, checksums):
    release = api(f"repos/{repository}/releases/tags/{tag}")
    assets = {} if checksums is None else {**checksums, "SHA256SUMS": None}
    check_release(release, tag, True, False, assets)
    return release


def consumer_pin(config, repository, sha, rolling):
    consumer = config["consumer"]
    doc = api(f"repos/{consumer['repository']}/contents/{consumer['pin']}?ref={sha}")
    raw = base64.b64decode(doc["content"]).decode()
    if config["kind"] == "copier":
        import yaml
        answers = yaml.safe_load(raw)
        tag, checksums = json.loads(judge("template-consumer-pin-v1", {
            "kind": "copier", "repository": repository, "version": config["version"],
            "rolling": rolling, "answers": answers}))
        return tag, checksums
    import tomllib
    binary = config["binary"]
    tool = tomllib.loads(raw)["tools"]["http:" + binary]
    return pin_manifest(repository, binary, config["version"], tool)


CORE = r"(0|[1-9][0-9]*)[.](0|[1-9][0-9]*)[.](0|[1-9][0-9]*)"


def compare(repository, base, head):
    return api(f"repos/{repository}/compare/{base}...{head}")


def contains(repository, base, head):
    judge("template-promotion-v1", {"kind": "contains", "comparison": compare(repository, base, head)})


def latest_source_release(repository):
    rows = []
    page = 1
    while True:
        releases = api(f"repos/{repository}/releases?per_page=100&page={page}")
        rows.extend({key: release[key] for key in ("tag_name", "draft", "prerelease", "published_at")}
                    for release in releases)
        if len(releases) < 100:
            break
        page += 1
    tag = json.loads(judge("template-latest-stable-v1", rows))
    if tag is None:
        return None
    sha = sha_of(repository, "tags/" + tag)
    contains(repository, sha, "main")
    return tag, sha


def next_target(config, repository):
    rolling = json.loads(judge("template-promotion-v1", {"kind": "version-policy", "config": config}))
    if not rolling:
        return config, None, rolling
    latest = latest_source_release(repository)
    result = judge("template-next-version-v1", {"floor": config["version"],
                                                "latest": latest[0][1:] if latest else None})
    return dict(config, version=json.loads(result)), latest, rolling


def already_released(repository, latest, sha):
    if latest:
        tag, released = latest
        covered = judge("template-promotion-v1", {"kind": "candidate", "comparison": compare(repository, released, sha)})
        if json.loads(covered):
            return {"mode": "complete", "sha": released, "tag": tag}
    return None


def event_route(repository, event, event_name):
    return json.loads(judge("template-promotion-v1", {
        "kind": "event", "repository": repository, "event_name": event_name,
        "event": {"repository": event.get("repository"), "ref": event.get("ref"),
                  "workflow_run": {"head_branch": event.get("workflow_run", {}).get("head_branch")}}
    }))


def plan(config, repository, event, event_name, *, route=None, receipt=None, evidence=None):
    if route is None:
        route = event_route(repository, event, event_name)
    require(config["kind"] in ("copier", "binary"), "unsupported release product")
    check_workflow = config["check"]["file"]
    require(re.fullmatch(CORE, config["version"]), "invalid release version")
    source_config = config
    config, latest, rolling = next_target(config, repository)
    version = config["version"]
    if route in ("dev", "main"):
        run = event["workflow_run"]
        sha, branch = receipt["sha"] if receipt else run["head_sha"], run["head_branch"]
        if evidence:
            require(route == "dev" and config["kind"] == "copier", "unconfigured landing release")
            check_run(run, repository, branch, check_workflow, sha, landing=evidence)
        else:
            check_run(run, repository, branch, check_workflow, sha)
        completed = already_released(repository, latest, sha)
        if completed:
            return completed
        if route == "dev":
            if evidence:
                require(config["check"].get("dependency_landings") is True, "source did not configure landing releases")
            require(re.fullmatch(r"[a-f0-9]{40}", sha), "invalid source commit")
            contains(repository, sha, "dev")
            stable_tag = "v" + version
            path = f"repos/{repository}/git/matching-refs/tags/{stable_tag}"
            if json.loads(judge("template-promotion-v1", {"kind": "tag", "tag": stable_tag, "refs": api(path)})):
                stable = api(f"repos/{repository}/releases/tags/{stable_tag}")
                complete = judge("template-promotion-v1", {"kind": "explicit", "release": stable, "tag": stable_tag})
                if json.loads(complete):
                    released = sha_of(repository, "tags/" + stable_tag)
                    contains(repository, released, "main")
                    return {"mode": "complete", "sha": released, "tag": stable_tag}
            # Both push and PR run numbers come from the registered check workflow.
            checked = (evidence or {}).get("pr_check", run)
            return {"mode": "preview", "sha": sha, "tag": f"v{version}-alpha.{checked['run_number']}",
                    **({"landing": json.dumps(receipt, sort_keys=True)} if receipt else {})}
    else:
        sha = None

    consumer = config["consumer"]
    downstream, branch = consumer["repository"], consumer["branch"]
    adopted = sha_of(downstream, "heads/" + branch)
    run = successful_run(downstream, branch, consumer["workflow"], adopted)
    check_run(run, downstream, branch, consumer["workflow"], adopted)
    check_acceptance(downstream, run, consumer)
    tag, checksums = consumer_pin(config, repository, adopted, rolling)
    selected = sha_of(repository, "tags/" + tag)
    completed = already_released(repository, latest, selected)
    if completed:
        return completed
    if route == "dispatch":
        require(config_at(repository, selected) == source_config, "adopted preview has a different release config")
    landing_enabled = decide.landing_enabled(
        lambda: config["kind"] == "copier",
        lambda: config["check"].get("dependency_landings") is True,
    )
    release = public_preview(repository, tag, checksums) if landing_enabled else None
    origin, binding = origin_for_preview(config, repository, selected, release)
    judge("template-promotion-v1", {
        "kind": "adopted", "checked_main": sha, "selected": selected, "tag": tag, "version": version,
        "repository": repository, "workflow": check_workflow, "origin": origin, **binding,
        "development": compare(repository, selected, "dev"), "main": compare(repository, "main", selected),
    })
    if not landing_enabled:
        public_preview(repository, tag, checksums)
    return {"mode": "stable", "sha": selected, "tag": "v" + version, "preview": tag,
            "consumer": downstream, "adopted": adopted, "proof": run["html_url"]}


def event_plan(repository, event, event_name, workflow_sha):
    route = event_route(repository, event, event_name)
    if route == "dev" and event["workflow_run"]["event"] in ("workflow_dispatch", "workflow_run"):
        run = event["workflow_run"]
        publisher = config_at(repository, workflow_sha)
        require(decide.landing_workflow(
            lambda: publisher["kind"] == "copier",
            lambda: publisher["check"].get("dependency_landings") is True,
            lambda: (run["path"] == ".github/workflows/" + publisher["check"]["file"]
                     or (publisher["check"].get("pr_check_landings") is True
                         and run["path"] == ".github/workflows/dependency-landing.yml")),
            lambda: run["repository"]["full_name"] == run["head_repository"]["full_name"] == repository,
            lambda: run["status"] == "completed",
            lambda: run["conclusion"] == "success",
        ), "unexpected landing workflow")
        receipt, evidence = landing_source(repository, run)
        if receipt is None:
            return {"mode": "complete"}
        source_config = config_at(repository, receipt["sha"])
        return plan(source_config, repository, event, event_name, route=route, receipt=receipt, evidence=evidence)
    source = workflow_sha if route == "dispatch" else event["workflow_run"]["head_sha"]
    return plan(config_at(repository, source), repository, event, event_name, route=route)


if __name__ == "__main__":
    result = event_plan(os.environ["GITHUB_REPOSITORY"], json.loads(Path(os.environ["GITHUB_EVENT_PATH"]).read_text()),
                        os.environ["GITHUB_EVENT_NAME"], os.environ["GITHUB_SHA"])
    print(json.dumps(result))
    with open(os.environ["GITHUB_OUTPUT"], "a") as output:
        for key, value in result.items():
            print(f"{key}={value}", file=output)
