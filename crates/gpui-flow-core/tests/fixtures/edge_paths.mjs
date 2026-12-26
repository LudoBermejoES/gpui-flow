// Generates edge_paths.txt with the original implementation:
// npm i @xyflow/system@1.0.2 && node edge_paths.mjs > edge_paths.txt
import { getBezierPath, getSmoothStepPath, getStraightPath } from '@xyflow/system';

const positions = ['left', 'top', 'right', 'bottom'];
const targets = [[200, 100], [-200, 100], [150, -80], [-150, -80], [10, 90], [120, 0], [0, 33.5]];

const print = (input, [path, ...label]) => console.log(`${input.join(' ')}|${path}|${label.join(' ')}`);

for (const [targetX, targetY] of targets) {
  const points = { sourceX: 0, sourceY: 0, targetX, targetY };
  print(['straight', '-', '-', targetX, targetY], getStraightPath(points));

  for (const sourcePosition of positions) {
    for (const targetPosition of positions) {
      const params = { ...points, sourcePosition, targetPosition };
      const input = [sourcePosition, targetPosition, targetX, targetY];
      print(['bezier', ...input], getBezierPath(params));
      for (const stepPosition of [0.5, 0.2]) {
        print(['smoothstep', ...input, stepPosition], getSmoothStepPath({ ...params, stepPosition }));
      }
    }
  }
}
