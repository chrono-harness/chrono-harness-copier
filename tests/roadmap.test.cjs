const { test } = require('node:test')
const { join } = require('node:path')
const childProcess = require('node:child_process')
const cases = require('./fixtures/roadmap-calls.json')
const roadmap = require('../.github/roadmap.cjs')
const spawn = childProcess.spawn
const peerArgs = ['--no-warnings', __filename, '--run-rust']
if (process.argv[2] === '--run-rust') {
  const { WASI } = require('node:wasi')
  const wasi = new WASI({ version: 'preview1', args: ['roadmap-test', ...process.argv.slice(3)], returnOnExit: true })
  const wasm = new WebAssembly.Module(require('node:fs').readFileSync(join(__dirname, 'roadmap', 'contract.wasm')))
  const instance = new WebAssembly.Instance(wasm, { wasi_snapshot_preview1: wasi.wasiImport })
  process.exitCode = wasi.start(instance)
  return
}

for (const [id, scenario] of cases.entries()) {
  test(scenario.name, async t => {
    for (const [index, trial] of scenario.trials.entries()) {
      const args = [String(id), String(index)]
      let childPid
      let reportedCommand
      let finished
      const peer = t.mock.method(childProcess, 'spawn', (program, argv, options) => {
        reportedCommand = [program, ...argv]
        const child = spawn(process.execPath, [...peerArgs, 'roadmap-test-peer', ...args], options)
        childPid = child.pid
        finished = new Promise(resolve => child.once('close', resolve))
        return child
      })
      const calls = []
      const failure = new Error('client refused the request')
      const rest = {}
      let listed
      const created = []
      for (const { request } of trial.calls) {
        const {namespace, method} = request
        const group = rest[namespace] ??= {}
        group[method] = function(params, paginate = false) {
          const reply = trial.calls[calls.length]?.reply
          calls.push({namespace, method, params, paginate})
          if (reply?.error) throw Object.assign(failure, reply.error)
          if (namespace === 'issues' && method === 'listMilestones') listed = reply?.data
          if (namespace === 'issues' && method === 'createMilestone') created.push(reply?.data)
          return paginate ? reply?.data : {data: reply?.data}
        }
      }
      const github = {rest, paginate: (method, params) => method(params, true)}
      const {repo, event_tag, run_id, plan} = trial.request
      const context = {repo, payload: {release: {tag_name: event_tag}, workflow_run: {id: run_id}}}
      let errorFields
      let result
      try {
        if (trial.request.operation === 'sync-roadmap') await roadmap(github, context, plan)
        else await roadmap.releaseIssue(github, context)
        result = 'resolved'
      } catch (error) {
        result = error === failure ? 'client-error' : 'driver-error'
        const {message, status, signal, output, stdout, stderr, pid} = error
        errorFields = {message, status, signal, output, stdout, stderr, child_pid_matches: pid === childPid}
      } finally {
        peer.mock.restore()
      }
      const positions = created.map(value => listed.indexOf(value))
      childProcess.execFileSync(process.execPath, [...peerArgs, 'roadmap-test-observe', ...args], {
        input: JSON.stringify({calls, result, command: reportedCommand, positions, length: listed?.length, error: errorFields, peer_exit: await finished}),
      })
    }
  })
}
