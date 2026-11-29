"""Recover a deployed dependency landing workflow from a merged pull request."""
import argparse
import json
import re
import subprocess
import sys
from urllib.parse import urlencode

from landed_dependency import bind


def gh(*args):
    return subprocess.run(["gh", *args], check=True, stdout=subprocess.PIPE,
                          text=True, timeout=60).stdout.strip()


def recover(repository, number, workflow):
    def read(path):
        return json.loads(gh("api", f"repos/{repository}/{path}"))

    def runs(path):
        pages = gh("api", "--paginate", "--slurp", f"repos/{repository}/{path}&per_page=100")
        pages = json.loads(pages)
        rows = [run for page in pages for run in page["workflow_runs"]]
        if len(rows) < pages[0]["total_count"]:
            raise ValueError("GitHub returned an incomplete run list")
        return rows

    pull = read(f"pulls/{number}")
    sha = pull["merge_commit_sha"] or ""
    if not pull["merged"] or not re.fullmatch("[a-f0-9]{40}", sha):
        raise ValueError(f"PR #{number} has no completed merge")
    sources = [run for run in runs(f"actions/runs?event=dynamic&head_sha={sha}")
               if run["path"] == "dynamic/github-code-scanning/codeql"
               and run["head_sha"] == sha and run["conclusion"] == "success"]
    if len(sources) != 1:
        raise ValueError(f"expected one successful CodeQL run for {sha}, found {len(sources)}")
    source = sources[0]
    attempt = f"{source['id']}/{source['run_attempt']}"
    landing = bind(repository, "workflow_dispatch", {"inputs": {"codeql_attempt": attempt}}, read)
    if landing["pr"] != number or landing["sha"] != sha:
        raise ValueError("selected landing differs from the requested PR")
    result = {"repository": repository, "landing": landing, "codeql_attempt": attempt}
    if workflow is None:
        return dict(result, outcome="identified")

    title = f"CodeQL {attempt}"
    query = urlencode({"branch": "dev", "created": ">=" + source["created_at"]})
    existing = [run for run in runs(f"actions/workflows/{workflow}/runs?{query}")
                if run["display_title"] == title
                and run["event"] in ("workflow_dispatch", "workflow_run")]
    if existing:
        return dict(result, outcome="existing", workflow=workflow,
                    runs=[{"url": run["html_url"], "attempt": run["run_attempt"],
                           "status": run["status"], "conclusion": run["conclusion"]} for run in existing])
    print(f"Dispatching {repository}/{workflow} on dev for {title}", file=sys.stderr, flush=True)
    receipt = gh("workflow", "run", workflow, "--repo", repository, "--ref", "dev",
                 "-f", f"codeql_attempt={attempt}")
    return dict(result, outcome="dispatched", workflow=workflow, receipt=receipt)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("repository", help="GitHub owner/repository")
    parser.add_argument("pr", type=int, help="number of the merged dependency PR")
    parser.add_argument("--dispatch", metavar="WORKFLOW", help="recover using the host workflow filename")
    args = parser.parse_args()
    if not re.fullmatch(r"[A-Za-z0-9][.\w-]*/[A-Za-z0-9][.\w-]*", args.repository, re.ASCII) or args.pr < 1:
        parser.error("expected owner/repository and a positive PR number")
    if args.dispatch and not re.fullmatch(r"[A-Za-z0-9][.\w-]*\.ya?ml", args.dispatch, re.ASCII):
        parser.error("expected a workflow filename")
    try:
        result = recover(args.repository, args.pr, args.dispatch)
    except (ValueError, KeyError, OSError, subprocess.SubprocessError) as error:
        parser.exit(1, f"{error}\n")
    print(json.dumps(result))


if __name__ == "__main__":
    main()
