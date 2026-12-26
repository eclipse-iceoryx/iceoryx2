# Copyright (c) 2026 Contributors to the Eclipse Foundation
#
# See the NOTICE file(s) distributed with this work for additional
# information regarding copyright ownership.
#
# This program and the accompanying materials are made available under the
# terms of the Apache Software License 2.0 which is available at
# https://www.apache.org/licenses/LICENSE-2.0, or the MIT license
# which is available at https://opensource.org/licenses/MIT.
#
# SPDX-License-Identifier: Apache-2.0 OR MIT

"""Isolated process-crash reproducer for iceoryx2 IPC startup.
Build the ipc_startup_stress_child binary, then pass its executable.
Only children launched by this runner are killed. Resources are preserved.
"""
import argparse, json, os, pathlib, subprocess, time
parser = argparse.ArgumentParser()
parser.add_argument('executable', type=pathlib.Path)
parser.add_argument('--rounds', type=int, default=30)
parser.add_argument('--width', type=int, default=8)
parser.add_argument('--output', type=pathlib.Path, required=True)
parser.add_argument('--kill-count', type=int)
parser.add_argument('--keep-going', action='store_true')
a = parser.parse_args()
if not 2 <= a.width <= 12:
    parser.error("--width must be between 2 and 12")
if a.rounds < 1:
    parser.error("--rounds must be positive")
out = a.output.resolve()
out.mkdir(parents=True, exist_ok=True)
if any(out.iterdir()):
    parser.error('Use a fresh output directory to preserve previous evidence')
kill_count = a.width // 2 if a.kill_count is None else a.kill_count
if not 0 <= kill_count <= a.width:
    parser.error("--kill-count must be between 0 and --width")
prefix = f'iox2_stress_{os.getpid()}_{time.time_ns()}_'
rows = []
children = []

def events(path):
    try:
        result = []
        for line in path.read_text().splitlines():
            try:
                result.append(json.loads(line))
            except json.JSONDecodeError:
                pass
        return result
    except FileNotFoundError:
        return []

def spawn(label, service, gate=None, hold=300):
    diag = out / (label + '.jsonl')
    env = os.environ.copy()
    env.update(IOX2_IPC_STRESS_PREFIX=prefix, IOX2_IPC_TEST_SERVICE=service, IOX2_IPC_DIAGNOSTICS=str(diag), IOX2_IPC_STRESS_HOLD_MS=str(hold), IOX2_LOG_LEVEL='trace')
    if gate:
        env['IOX2_IPC_STRESS_GATE'] = str(gate)
    else:
        env.pop('IOX2_IPC_STRESS_GATE', None)
    stdout = open(out / (label + '.stdout.log'), 'wb')
    stderr = open(out / (label + '.stderr.log'), 'wb')
    p = subprocess.Popen([str(a.executable.resolve())], env=env, stdout=stdout, stderr=stderr)
    row = dict(label=label, service=service, pid=p.pid, forced=False, timeout=False)
    child = (p, diag, row, stdout, stderr)
    children.append(child)
    return child

def finish(child, timeout=15):
    p, diag, row, stdout, stderr = child
    try:
        p.wait(timeout=timeout)
    except subprocess.TimeoutExpired:
        p.kill()
        p.wait()
        row['timeout'] = True
    stdout.close()
    stderr.close()
    row['exit'] = p.returncode
    row['events'] = events(diag)
    rows.append(row)
    bad = not row['forced'] and p.returncode != 0
    if bad:
        print('FAIL', row['label'], [(e['event'], (str(e.get('error', '')).splitlines() or [''])[0][:150]) for e in row['events'][-2:]], flush=True)
    return bad
try:
    if finish(spawn('baseline', 'stress_baseline')):
        raise SystemExit(1)
    for round in range(a.rounds):
        service = f'stress_round_{round}'
        gate = out / f'gate-{round}'
        batch = [spawn(f'r{round:03}-c{i}', service, gate) for i in range(a.width)]
        deadline = time.monotonic() + 20
        while not all((any((e['event'] == 'waiting_gate' for e in events(c[1]))) or c[0].poll() is not None for c in batch)):
            if time.monotonic() > deadline:
                raise TimeoutError('node-creation barrier')
            time.sleep(0.002)
        gate.touch()
        killers = batch[:kill_count]
        due = {}
        deadline = time.monotonic() + 15
        while any((c[0].poll() is None for c in batch)):
            now = time.monotonic()
            for i, c in enumerate(killers):
                p, diag, row, *_ = c
                if p.poll() is None and (not row['forced']):
                    if p.pid not in due and any((e['event'] == 'opening' for e in events(diag))):
                        due[p.pid] = now + [0, 0.001, 0.003, 0.008, 0.02, 0.05][i % 6]
                    if p.pid in due and now >= due[p.pid]:
                        p.kill()
                        row['forced'] = True
            if now > deadline:
                break
            time.sleep(0.001)
        failures = sum((finish(c, timeout=1) for c in batch))
        probes = [spawn(f'r{round:03}-probe{i}', service, hold=100) for i in range(2)]
        failures += sum((finish(c) for c in probes))
        print(f"round={round + 1} forced={sum((c[2]['forced'] for c in batch))} failures={failures}", flush=True)
        if failures and (not a.keep_going):
            break
finally:
    for p, _, _, stdout, stderr in children:
        if p.poll() is None:
            p.kill()
            p.wait()
        stdout.close()
        stderr.close()
    summary = dict(prefix=prefix, post_kill_probe_failures=sum(r['exit'] != 0 for r in rows if '-probe' in r['label']), requested_rounds=a.rounds, attempts=len(rows), forced=sum((r['forced'] for r in rows)), unexpected_failures=sum((r['exit'] != 0 and (not r['forced']) for r in rows)), runs=rows)
    (out / 'summary.json').write_text(json.dumps(summary, indent=2))
    print(json.dumps({k: v for k, v in summary.items() if k != 'runs'}), flush=True)

if summary["unexpected_failures"] or (kill_count and not summary["forced"]):
    raise SystemExit(1)
