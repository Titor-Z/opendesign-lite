// Ground truth for the Design Jury parser: runs the real upstream v1 parser over
// every canonical transcript and prints the emitted event sequence, so the Rust
// port can be diffed event by event.
//
//   node --experimental-transform-types jury-harness.ts > jury-cases.jsonl
//
// Each fixture is replayed three times — one chunk, 7-byte chunks and 1-byte
// chunks — because the parser is a streaming state machine and chunk boundaries
// are part of its contract.
import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { parseV1 } from './node/critique/parsers/v1.ts';

process.stderr.write(`node ${process.version}\n`);

const FIXTURES = process.env.OD_CRITIQUE_FIXTURES
  ?? 'D:/open-design/apps/daemon/src/critique/__fixtures__/v1';
const MAX_BLOCK_BYTES = 65_536;

function chunk(source: string, size: number): string[] {
  if (size <= 0) return [source];
  const out: string[] = [];
  for (let index = 0; index < source.length; index += size) out.push(source.slice(index, index + size));
  return out;
}

async function replay(source: string, size: number) {
  const events: unknown[] = [];
  const artifacts: unknown[] = [];
  try {
    for await (const event of parseV1(chunk(source, size), {
      runId: 'run-1',
      adapter: 'fixture',
      parserMaxBlockBytes: MAX_BLOCK_BYTES,
      projectId: 'project-1',
      artifactId: 'artifact-1',
      onArtifact: (payload) => artifacts.push(payload),
    })) {
      events.push(event);
    }
    return { events, artifacts, error: null };
  } catch (error) {
    return {
      events,
      artifacts,
      error: { name: error?.name ?? 'Error', message: String(error?.message ?? error) },
    };
  }
}

for (const name of readdirSync(FIXTURES).sort()) {
  if (!name.endsWith('.txt')) continue;
  const source = readFileSync(join(FIXTURES, name), 'utf8');
  for (const size of [0, 7, 1]) {
    const result = await replay(source, size);
    process.stdout.write(`${JSON.stringify({ fixture: name, chunk: size, ...result })}\n`);
  }
}

process.stderr.write('fixtures replayed\n');
