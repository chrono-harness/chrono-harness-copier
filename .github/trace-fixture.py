from pathlib import Path
import os, shutil, subprocess, json, sys, tempfile
workspace = Path.cwd()
candidate=workspace/".github/release"
original=workspace/"fixed-original/.github/release"
with tempfile.TemporaryDirectory() as temp:
    host=Path(temp)
    logical=host/".github"
    logical.mkdir()
    directory=logical/"release"
    physical=host/"scaffold"/".github"/"release"
    physical.mkdir(parents=True)
    directory.symlink_to(physical)
    platform=sys.argv[1]
    shutil.copytree(workspace/"release-product"/platform,directory/"python"/platform)
    for name in ["delivery_decisions.py","landed_dependency.py"]:
        shutil.copyfile(original.parent/name,logical/name)
    event=host/"event.json"
    event.write_text(json.dumps({"repository":{"full_name":"chrono-harness/chrono-harness-pr"},"ref":"refs/heads/dev","inputs":{}}))
    for name in ["plan","publish"]:
        for case in ["no-repo","first-missing","config-404","missing-event","bad-json","bad-sha","bad-route","null-event","null-run","numeric-workflow","utf8","missing-gh"]:
            if name=="publish" and case not in ["no-repo","first-missing","config-404","bad-sha","missing-gh"]:continue
            env={k:v for k,v in os.environ.items() if not k.startswith("GITHUB_") and k not in ["MODE","TAG","SOURCE_SHA"]}
            if case!="no-repo":
                env["GITHUB_REPOSITORY"]="chrono-harness/chrono-harness-pr"
            if case in ("config-404","missing-gh"):
                env.update(GITHUB_EVENT_NAME="workflow_dispatch",GITHUB_EVENT_PATH=str(event),GITHUB_SHA="0"*40,MODE="stable",TAG="v0.1.30",SOURCE_SHA="0"*40)
            if case in ("missing-event","bad-json"):
                bad=host/"bad.json"
                if bad.exists():bad.unlink()
                if case=="bad-json":bad.write_text("{invalid")
                env["GITHUB_EVENT_PATH"]=str(bad)
            if case in ("bad-sha","bad-route","null-event","null-run","numeric-workflow","utf8"):
                bad=host/("invalid-"+case)
                bad.write_bytes({"null-event":b"null","null-run":b'{"workflow_run":null}',"numeric-workflow":b'{"workflow_run":1}',"utf8":bytes([255])}.get(case,event.read_bytes()))
                env.update(GITHUB_EVENT_NAME=("bogus" if case=="bad-route" else "workflow_dispatch"),GITHUB_EVENT_PATH=str(bad),GITHUB_SHA="x",MODE="stable",TAG="v0.1.30",SOURCE_SHA="x")
            if case=="missing-gh":env["PATH"]=env["TRACE_PUBLIC_RUNTIME"]
            observed=[]
            for source in [original,candidate]:
                for entry in ["plan.py","publish.py"]:shutil.copyfile(source/entry,directory/entry)
                p=subprocess.run([sys.executable,"-B",".github/release/"+name+".py"],cwd=host,env=env,capture_output=True)
                observed.append((p.returncode,p.stdout,p.stderr))
            if observed[0]!=observed[1]:
                from difflib import unified_diff
                for row in unified_diff(observed[0][2].decode().splitlines(),observed[1][2].decode().splitlines(),lineterm=""):print(row)
                raise SystemExit("original streams differ")
            print(name,case,observed[0][0],len(observed[0][2]))
