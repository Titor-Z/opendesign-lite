// 量一下目录类接口的传输成本（identity / gzip / br / 304）。
//
// 需要服务已在运行：node parity/perf-api.mjs http://127.0.0.1:7546
const base = process.argv[2] || 'http://127.0.0.1:7546';

/// 发一次请求，返回状态、字节数与耗时。
async function probe(path, headers = {}) {
  const started = Date.now();
  const response = await fetch(base + path, { headers });
  const body = await response.arrayBuffer();
  return {
    path,
    status: response.status,
    bytes: body.byteLength,
    ms: Date.now() - started,
    etag: response.headers.get('etag'),
    encoding: response.headers.get('content-encoding'),
    cache: response.headers.get('cache-control'),
  };
}

const targets = ['/api/plugins', '/api/marketplaces'];
for (const path of targets) {
  const identity = await probe(path);
  const gzip = await probe(path, { 'accept-encoding': 'gzip' });
  const br = await probe(path, { 'accept-encoding': 'br' });
  const revalidated = identity.etag
    ? await probe(path, { 'if-none-match': identity.etag })
    : null;
  console.log(path);
  // 注：Node fetch 会自动解压，所以这里比的是**解码后**的字节数；
  // 线上传输量用 `curl -w '%{size_download}'` 测（见 rust/PERF.md）。
  console.log(`  identity : ${identity.bytes} B（解码后）/ ${identity.ms} ms`);
  console.log(`  gzip     : ${gzip.bytes} B（解码后）/ ${gzip.ms} ms (${gzip.encoding})`);
  console.log(`  br       : ${br.bytes} B（解码后）/ ${br.ms} ms (${br.encoding})`);
  console.log(`  cache    : ${identity.cache}`);
  if (revalidated) {
    console.log(`  304      : ${revalidated.status} / ${revalidated.bytes} B`);
  }
}
