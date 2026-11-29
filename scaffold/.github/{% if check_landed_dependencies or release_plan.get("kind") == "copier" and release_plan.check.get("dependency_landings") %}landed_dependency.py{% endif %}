"""Select the immutable Copier dev merge from its public GitHub landing records."""
import json
import os
import re
import subprocess
import sys
from pathlib import Path
from urllib.error import HTTPError
from urllib.request import Request, urlopen

if __name__ == "__main__":
    # Python follows the source link for sys.path[0], but the companion has its
    # installed filename next to the workflow entry.
    sys.path.insert(0, str(Path(__file__).absolute().parent))

import delivery_decisions as decide


def public_read(repository, path):
    if os.environ.get("GH_TOKEN"):
        return json.loads(subprocess.check_output(["gh", "api", f"repos/{repository}/{path}"], timeout=30))
    with urlopen(f"https://api.github.com/repos/{repository}/{path}", timeout=30) as reply:
        return json.load(reply)


def codeql_attempt(run_id, attempt, read):
    run = read(f"actions/runs/{run_id}/attempts/{attempt}")
    if not decide.codeql_attempt(lambda: run["id"] == run_id, lambda: run["run_attempt"] == attempt):
        raise ValueError("unexpected CodeQL run or attempt")
    return run


def select(repository, run, read):
    if not decide.codeql_source(
        lambda: run["repository"]["full_name"] == run["head_repository"]["full_name"] == repository,
        lambda: run["path"] == "dynamic/github-code-scanning/codeql",
        lambda: run["event"] == "dynamic",
        lambda: run["head_branch"] == "dev",
        lambda: run["status"] == "completed",
        lambda: run["conclusion"] == "success",
        lambda: re.fullmatch(r"[0-9a-f]{40}", run["head_sha"]),
    ):
        raise ValueError("expected a successful CodeQL run on this repository's dev branch")
    sha = run["head_sha"]
    candidates = [
        pr for pr in associated_pulls(sha, read)
        if decide.merge_candidate(
            lambda: pr["merge_commit_sha"] == sha,
            lambda: pr["merged_at"],
            lambda: pr["base"]["ref"] == "dev",
            lambda: pr["base"]["repo"]["full_name"] == repository,
            lambda: pr["user"]["login"] == "dependabot[bot]",
        )
    ]
    count = decide.pull_count(lambda: not candidates, lambda: len(candidates) == 1)
    if count == "missing":
        return None
    if count == "ambiguous":
        raise ValueError("ambiguous landed dependency pull request")
    number = candidates[0]["number"]
    return verified_merge(repository, number, sha, read(f"pulls/{number}"), read)


def associated_pulls(sha, read):
    page = 1
    while True:
        rows = read(f"commits/{sha}/pulls?per_page=100&page={page}")
        yield from rows
        if len(rows) < 100:
            return
        page += 1


def verified_merge(repository, number, sha, pr, read):
    if not decide.landed_pull(
        lambda: pr["number"] == number,
        lambda: pr.get("merged"),
        lambda: pr.get("merged_at"),
        lambda: pr["merge_commit_sha"] == sha,
        lambda: pr["base"]["repo"]["full_name"] == repository,
        lambda: pr["base"]["ref"] == "dev",
        lambda: pr["user"]["login"] == "dependabot[bot]",
    ):
        raise ValueError("pull request does not identify this merge")
    if not decide.actions_merge(
        lambda: (pr.get("merged_by") or {}).get("login") == "github-actions[bot]",
        lambda: ((pr.get("auto_merge") or {}).get("enabled_by") or {}).get("login") == "github-actions[bot]",
    ):
        return None
    commit = read(f"git/commits/{sha}")
    parents = [parent["sha"] for parent in commit["parents"]]
    if not decide.merge_parents(
        lambda: commit["sha"] == sha,
        lambda: len(parents) == 2,
        lambda: all(re.fullmatch(r"[0-9a-f]{40}", parent) for parent in parents),
        lambda: pr["head"]["repo"]["full_name"] == repository,
        lambda: parents[1] == pr["head"]["sha"],
    ):
        raise ValueError("Git merge parents do not bind the dependency pull request head")
    return {"pr": number, "base": parents[0], "head": parents[1], "sha": sha}


def github_merge(repository, number, head):
    # The write job loads this file at github.workflow_sha. GitHub enforces
    # branch protection and rejects a PR whose head changed since validation.
    req = Request(f"https://api.github.com/repos/{repository}/pulls/{number}/merge",
                  method="PUT", data=json.dumps({"sha": head, "merge_method": "merge"}).encode(),
                  headers={"Authorization": "Bearer " + os.environ["GH_TOKEN"],
                           "Content-Type": "application/json"})
    with urlopen(req, timeout=30) as reply:
        return json.load(reply)


def pr_check_landing(repository, workflow, run, read, merge=None):
    head = run["head_sha"]
    branch = run["head_branch"]
    if not (run["repository"]["full_name"] == run["head_repository"]["full_name"] == repository
            and run["event"] == "pull_request" and run["path"] == workflow
            and run["status"] == "completed" and run["conclusion"] == "success"
            and run["actor"]["login"] == "dependabot[bot]"
            and isinstance(branch, str) and branch.startswith("dependabot/")
            and re.fullmatch(r"[0-9a-f]{40}", head)):
        raise ValueError("expected the successful dependency PR check for this repository")

    def matches(pr):
        return (pr["user"]["login"] == "dependabot[bot]" and pr["base"]["ref"] == "dev"
                and pr["base"]["repo"]["full_name"] == pr["head"]["repo"]["full_name"] == repository
                and pr["head"]["ref"] == branch and pr["head"]["sha"] == head)

    candidates = [p["number"] for p in associated_pulls(head, read) if matches(p)]
    if len(candidates) != 1:
        raise ValueError("expected one Dependabot PR at the checked head")
    number = candidates[0]
    pr = read(f"pulls/{number}")
    if pr["number"] != number or not matches(pr):
        raise ValueError("dependency PR identity changed after its check")
    protected_merge = None
    if not pr["merged"]:
        if pr["state"] == "closed":
            return None
        if merge is None:
            raise ValueError("the checked PR has not merged")
        auto = pr.get("auto_merge") or {}
        if (pr["state"] != "open" or pr.get("draft") or pr["head"]["repo"].get("fork")
                or (auto.get("enabled_by") or {}).get("login") != "github-actions[bot]"
                or auto.get("merge_method", "").lower() != "merge"):
            raise ValueError("checked PR has no authorized native auto-merge; inspect and rerun this check")
        try:
            response = merge(repository, number, head)
            if response.get("merged") is not True or not re.fullmatch(r"[0-9a-f]{40}", response["sha"]):
                raise ValueError("protected merge returned no merge commit")
            protected_merge = response["sha"]
        except HTTPError as error:
            # Native auto-merge may have won the race. Reread once after the
            # competing write. A pending or rejected merge leaves a failed job.
            if error.code not in (405, 409):
                raise
        pr = read(f"pulls/{number}")
        if not pr["merged"] or not matches(pr):
            raise ValueError("protected merge did not land the checked head; inspect and rerun this check")
    sha = pr["merge_commit_sha"]
    if protected_merge is not None and protected_merge != sha:
        raise ValueError("protected merge and PR record disagree")
    result = verified_merge(repository, number, sha, pr, read)
    if result is not None:
        result.update(pr_check_run=run["id"], pr_check_attempt=run["run_attempt"])
    return result


def bind(repository, event_name, event, read):
    if event_name == "workflow_run":
        run = event["workflow_run"]
    elif event_name == "workflow_dispatch":
        source = event["inputs"]["codeql_attempt"]
        if not re.fullmatch(r"[1-9][0-9]*/[1-9][0-9]*", source):
            raise ValueError("expected a CodeQL run ID and attempt")
        run_id, attempt = map(int, source.split("/"))
        run = codeql_attempt(run_id, attempt, read)
    else:
        raise ValueError("unsupported landing event")
    result = select(repository, run, read)
    if result is None and event_name == "workflow_dispatch":
        raise ValueError("recovery requires a landed dependency merge by GitHub Actions")
    if result is not None:
        result.update(codeql_run=run["id"], codeql_attempt=run["run_attempt"])
    return result


if __name__ == "__main__":
    repository = os.environ["GITHUB_REPOSITORY"]
    def read(path):
        return public_read(repository, path)
    event = json.loads(Path(os.environ["GITHUB_EVENT_PATH"]).read_bytes())
    if len(sys.argv) == 3 and sys.argv[1] == "--pr-check" and os.environ["GITHUB_EVENT_NAME"] == "workflow_run":
        result = pr_check_landing(repository, sys.argv[2], event["workflow_run"], read, github_merge)
    elif len(sys.argv) == 1:
        result = bind(repository, os.environ["GITHUB_EVENT_NAME"], event, read)
    else:
        raise SystemExit("expected a workflow_run for --pr-check WORKFLOW_PATH")
    if result is None:
        print("No Actions-merged dependency pull request for this event")
    else:
        print(json.dumps(result, sort_keys=True))
        with open(os.environ["GITHUB_OUTPUT"], "a") as output:
            print("sha=" + result["sha"], file=output)
            print("base=" + result["base"], file=output)
