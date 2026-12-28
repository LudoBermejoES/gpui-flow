import { execFileSync } from 'node:child_process';
import { dirname, join, resolve } from 'node:path';

/** The built checkout of xyflow. Agents work in worktrees, only the main checkout has it. */
export function reference() {
  if (process.env.XYFLOW_REF) return resolve(process.env.XYFLOW_REF);
  const git = execFileSync('git', ['rev-parse', '--path-format=absolute', '--git-common-dir'], {
    cwd: import.meta.dirname,
    encoding: 'utf8',
  });
  return join(dirname(git.trim()), '.ref/xyflow');
}
