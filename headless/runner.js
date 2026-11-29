#!/usr/bin/env node
/**
 * autodev headless runner (Node.js)
 * Optional alternative to the bash run.sh — same logic, more robust error handling.
 *
 * Usage:
 *   node runner.js --repo /path/to/repo [--max-iterations 20] [--until-milestone]
 *
 * Requirements: node >= 18, claude CLI in PATH
 */

const { execFileSync, spawnSync } = require('child_process');
const fs = require('fs');
const path = require('path');

// --- Argument parsing ---
const args = process.argv.slice(2);
let repoPath = process.env.AUTODEV_REPO || process.cwd();
let maxIterations = 50;
let untilMilestone = false;

for (let i = 0; i < args.length; i++) {
  if ((args[i] === '--repo') && args[i + 1]) { repoPath = path.resolve(args[++i]); }
  else if ((args[i] === '--max-iterations' || args[i] === '-n') && args[i + 1]) { maxIterations = parseInt(args[++i], 10); }
  else if (args[i] === '--until-milestone') { untilMilestone = true; }
}

// --- Validation ---
if (!fs.existsSync(path.join(repoPath, '.autodev'))) {
  console.error(`ERROR: No .autodev/ directory in ${repoPath}. Run 'autodev init' first.`);
  process.exit(1);
}

try { execFileSync('claude', ['--version'], { stdio: 'ignore' }); }
catch { console.error('ERROR: claude CLI not found in PATH.'); process.exit(1); }

// --- Logging ---
const logsDir = path.join(repoPath, '.autodev', 'logs');
fs.mkdirSync(logsDir, { recursive: true });

function log(msg) { console.log(`[autodev] ${msg}`); }
function warn(msg) { console.warn(`[autodev:warn] ${msg}`); }

// --- Iteration runner ---
function runIteration(iter) {
  const ts = new Date().toISOString().replace(/[:.]/g, '-').slice(0, 19);
  const logFile = path.join(logsDir, `iter-${ts}-${iter}.log`);

  log(`=== Iteration ${iter} / ${maxIterations} ===`);

  const result = spawnSync('claude', ['--print', '/next-task'], {
    cwd: repoPath,
    encoding: 'utf8',
    maxBuffer: 10 * 1024 * 1024, // 10 MB
    timeout: 300_000,             // 5 min per iteration
  });

  const output = (result.stdout || '') + (result.stderr || '');
  fs.writeFileSync(logFile, output);

  // Print key status lines
  output.split('\n')
    .filter(l => /^(TASK|AUTODEV_|STATUS):/.test(l))
    .forEach(l => console.log('  ' + l));

  return { output, exitCode: result.status ?? 1 };
}

function appendProgress(message) {
  const progressFile = path.join(repoPath, '.autodev', 'PROGRESS.md');
  const ts = new Date().toISOString();
  fs.appendFileSync(progressFile, `\n---\n## ${ts} ${message}\n`);
}

// --- Main loop ---
let consecutiveBlocked = 0;
const startTime = Date.now();

for (let iter = 1; iter <= maxIterations; iter++) {
  const { output, exitCode } = runIteration(iter);

  // Rate limit
  if (exitCode !== 0 && /rate.limit|quota|429|usage/i.test(output)) {
    warn('Rate limit hit. Stopping and saving state.');
    appendProgress(`PAUSED: Rate limit at iteration ${iter}. Resume with: autodev run`);
    break;
  }

  // All done
  if (/AUTODEV_STATUS: DONE|ALL_TASKS_COMPLETE/.test(output)) {
    log('✓ All tasks complete!');
    break;
  }

  // All blocked
  if (/AUTODEV_STATUS: BLOCKED|ALL_BLOCKED/.test(output)) {
    consecutiveBlocked++;
    warn(`Task blocked (consecutive: ${consecutiveBlocked})`);
    if (consecutiveBlocked >= 2) {
      warn('2 consecutive blocked tasks — stopping. Check TASKS.md.');
      break;
    }
    continue;
  }

  // Milestone complete
  if (/AUTODEV_STATUS: MILESTONE_COMPLETE|STATUS: MILESTONE_COMPLETE/.test(output)) {
    const match = output.match(/MILESTONE_COMPLETE: (.+)/);
    log(`✓ Milestone complete: ${match?.[1] ?? ''}`);
    consecutiveBlocked = 0;
    if (untilMilestone) {
      log('--until-milestone set. Stopping.');
      break;
    }
    continue;
  }

  // Human needed
  if (/AUTODEV_STATUS: NEEDS_HUMAN/.test(output)) {
    warn('Human input required. Check .autodev/QUESTIONS.md');
    break;
  }

  // Normal completion
  if (/AUTODEV_STATUS: ITERATION_COMPLETE/.test(output)) {
    const task = output.match(/AUTODEV_TASK: (.+)/)?.[1] ?? 'unknown';
    log(`✓ Done: ${task}`);
    consecutiveBlocked = 0;
    continue;
  }

  // Unexpected exit
  if (exitCode !== 0) {
    warn(`Claude exited with code ${exitCode}`);
    consecutiveBlocked++;
    if (consecutiveBlocked >= 3) { warn('3 consecutive errors — stopping.'); break; }
  } else {
    consecutiveBlocked = 0;
  }
}

const elapsed = Math.round((Date.now() - startTime) / 1000);
log(`Run complete. Elapsed: ${elapsed}s. Logs: ${logsDir}`);
