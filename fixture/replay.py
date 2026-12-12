from pathlib import Path
import sys,os,shutil,subprocess as sp,json,difflib
root=Path(sys.argv[1]).resolve();runtime=sys.argv[2]
oldd=root/'old/.github/release';newd=root/'new/.github/release';run=root/'run'
rel=run/'.github/release';rel.mkdir(parents=True,exist_ok=True)
shutil.copytree(newd/'python',rel/'python',dirs_exist_ok=True);shutil.copyfile(newd/'diagnostic-sources.json',rel/'diagnostic-sources.json')
event=run/'event';output=run/'output';dist=run/'dist';results=[]
cases={}
baseline={k:v for k,v in os.environ.items() if k not in ('GITHUB_REPOSITORY','GITHUB_EVENT_PATH','GITHUB_EVENT_NAME','GITHUB_SHA','GITHUB_OUTPUT','MODE','TAG','SOURCE_SHA','DIST','GH_TOKEN','GITHUB_TOKEN')}
baseline['PATH']=runtime+os.pathsep+baseline['PATH']
repo={'GITHUB_REPOSITORY':'chrono-harness/chrono-harness-pr'}
samples={
'plan':[
 ('repo',{},None),('path',repo,None),('absent',{**repo,'GITHUB_EVENT_PATH':str(event)},None),
 ('bad-json',{**repo,'GITHUB_EVENT_PATH':str(event)},b'{'),('bad-utf8',{**repo,'GITHUB_EVENT_PATH':str(event)},b'\xff'),('name',{**repo,'GITHUB_EVENT_PATH':str(event)},b'{}'),
 ('sha',{**repo,'GITHUB_EVENT_PATH':str(event),'GITHUB_EVENT_NAME':'workflow_dispatch'},b'{}'),
 *[(name,{**repo,'GITHUB_EVENT_PATH':str(event),'GITHUB_SHA':'x','GITHUB_EVENT_NAME':evt},v)
 for name,evt,v in [('bad-route','invalid',b'{}'),('null','workflow_dispatch',b'null'),('null-run','workflow_dispatch',b'{"workflow_run":null}'),('bad-sha','workflow_dispatch',b'{"ref":"refs/heads/dev","repository":{"full_name":"chrono-harness/chrono-harness-pr"}}')]]],
'publish':[
 ('repo',{},None),('mode',repo,None),('tag',{**repo,'MODE':'stable'},None),('sha',{**repo,'MODE':'stable','TAG':'v0.1.30'},None),
 ('bad-sha',{**repo,'MODE':'stable','TAG':'v0.1.30','SOURCE_SHA':'x'},None),
]}
for command,scenarios in samples.items():
 for case,env,data in scenarios:
  measurements=[]
  for side,source in [('old',oldd),('new',newd)]:
   for s in ['plan.py','publish.py']:shutil.copyfile(source/s,rel/s)
   output.write_bytes(b'prior output\n');event.unlink(missing_ok=True)
   if data is not None:event.write_bytes(data)
   step=sp.run([sys.executable,'-B','.github/release/'+command+'.py'],cwd=run,env={**baseline,**env,'GITHUB_OUTPUT':str(output),'DIST':str(dist)},capture_output=True)
   measurements.append((step.returncode,step.stdout,step.stderr,output.read_bytes(),dist.exists()))
  if measurements[0]!=measurements[1]:
   results.append((command,case))
   delta='\n'.join(difflib.unified_diff(measurements[0][2].decode(errors='replace').splitlines(),measurements[1][2].decode(errors='replace').splitlines()))
   (root/(command+'-'+case+'-'+sys.version.split()[0]+'.diff')).write_text(delta)
  print(sys.version.split()[0],command,case,'FAILED' if measurements[0]!=measurements[1] else 'identical',flush=True)
raise SystemExit(bool(results))
