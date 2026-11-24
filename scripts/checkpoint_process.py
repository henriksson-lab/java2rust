"""Owned-process lifecycle. Repository-internal provenance: jvm-callback-checkpoint-helper-provenance.json.
No dependency on the historical scratch location; preserve launch admission, signal deferral and group reap.
"""
import sys
sys.dont_write_bytecode=True
import os,signal,subprocess,time

def terminate_groups_and_reap(snapshot, grace_seconds=3.0):
    # The caller must stop launch admission and snapshot children under the same
    # lock used for Popen+registry insertion. No new child may escape this census.
    def send(child, sig):
        try:
            os.killpg(child.pid, sig)
        except ProcessLookupError:
            pass  # Exit/reap race: the group is already gone.
    children=list(snapshot)
    for child in children:
        send(child,signal.SIGTERM)
    deadline=time.monotonic()+grace_seconds
    for child in children:
        try:
            child.wait(timeout=max(0.0,deadline-time.monotonic()))
        except subprocess.TimeoutExpired:
            pass
    # Signal every captured group even when its leader exited first: descendants
    # may still have survived TERM. Group disappearance is an expected exit race.
    for child in children:
        send(child,signal.SIGKILL)
    for child in children:
        child.wait()  # KILL has been sent; reap every tracked immediate child.
    return [{'pid':child.pid,'returncode':child.returncode,'terminal_reaped':True} for child in children]

import signal,subprocess,time

def run_child(command,cwd,env,stdout,stderr,timeout):
 child=None;pending=None;launching=False;cleaning=False;error=None;code=None;cleanup=[]
 def halt(sig,frame):
  nonlocal pending
  if launching or cleaning:pending=sig;return
  raise KeyboardInterrupt('signal '+str(sig))
 previous={}
 start=time.monotonic()
 try:
  for sig in (signal.SIGTERM,signal.SIGINT):previous[sig]=signal.signal(sig,halt)
  with stdout.open('xb') as out,stderr.open('xb') as err:
   launching=True
   try:child=subprocess.Popen(command,cwd=cwd,env=env,stdout=out,stderr=err,start_new_session=True)
   finally:launching=False
   if pending is not None:raise KeyboardInterrupt('deferred launch signal '+str(pending))
   code=child.wait(timeout=timeout)
 except BaseException as exc:error=repr(exc)
 finally:
  cleaning=True
  try:
   if child is not None:cleanup=terminate_groups_and_reap([child]);code=child.returncode
  except BaseException as exc:error=(error or '')+'; cleanup: '+repr(exc)
  finally:
   # Keep deferral active until every previous handler is restored.
   for sig,old in previous.items():signal.signal(sig,old)
   cleaning=False
 if pending is not None:error=(error or '')+'; deferred signal '+str(pending)
 return {'exit_code':code,'started':child is not None,'direct_child_reaped':child is not None and child.returncode is not None,'cleanup':cleanup,'seconds':time.monotonic()-start,'error':error,'pending_signal':pending}
