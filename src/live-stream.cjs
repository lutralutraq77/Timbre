// YouTube serves live audio as ~5 s self-initialising MP4 segments (ftyp, moov,
// emsg, moof, mdat) addressed by &sq=N; the bare URL returns only the newest one.
// Re-frame each segment's AAC samples as ADTS, the internet-radio format, so the
// audio element plays the broadcast as an endless, unseekable stream.
const CONTAINERS = new Set(['moov', 'trak', 'mdia', 'minf', 'stbl', 'moof', 'traf']);
function boxes(data, start = 0, end = data.length) {
  const list = [];
  for (let offset = start; offset + 8 <= end;) {
    let size = data.readUInt32BE(offset);
    if (size === 1 && offset + 16 <= end) size = Number(data.readBigUInt64BE(offset + 8));
    else if (size === 0) size = end - offset;
    if (size < 8 || offset + size > end) throw new Error('A live audio segment was damaged.');
    list.push({ type: data.toString('latin1', offset + 4, offset + 8), start: offset, end: offset + size });
    offset += size;
  }
  return list;
}
// Follow a box path such as moov/trak/mdia; sample descriptions skip their fixed headers.
function find(data, path, start = 0, end = data.length) {
  let found = null;
  for (const box of boxes(data, start, end)) {
    if (box.type !== path[0]) continue;
    if (path.length === 1) return box;
    const inner = box.type === 'stsd' ? box.start + 16 : box.type === 'mp4a' ? box.start + 36 : box.start + 8;
    if (CONTAINERS.has(box.type) || box.type === 'stsd' || box.type === 'mp4a') found = find(data, path.slice(1), inner, box.end);
    if (found) return found;
  }
  return null;
}
// AudioSpecificConfig from esds: object type, sample-rate index and channels for each ADTS header.
function audioConfig(data) {
  const esds = find(data, ['moov', 'trak', 'mdia', 'minf', 'stbl', 'stsd', 'mp4a', 'esds']);
  if (!esds) throw new Error('This live stream is not AAC audio.');
  let at = esds.start + 12;
  while (at < esds.end) {
    const tag = data[at++]; let length = 0;
    for (let i = 0; i < 4; i++) { const byte = data[at++]; length = (length << 7) | (byte & 0x7f); if (!(byte & 0x80)) break; }
    if (tag === 0x03) { const flags = data[at + 2], depends = flags & 0x80 ? 2 : 0; at += 3 + depends + (flags & 0x40 ? 1 + data[at + 3 + depends] : 0) + (flags & 0x20 ? 2 : 0); }
    else if (tag === 0x04) at += 13;
    else if (tag === 0x05) {
      const type = data[at] >> 3, rate = ((data[at] & 7) << 1) | (data[at + 1] >> 7), channels = (data[at + 1] >> 3) & 15;
      if (type === 31 || rate > 12 || !channels) break;
      // ADTS carries profiles 1-4; HE-AAC is signalled through its AAC-LC core.
      return { profile: (type >= 1 && type <= 4 ? type : 2) - 1, rate, channels };
    } else at += length;
  }
  throw new Error('This live stream uses an unsupported audio format.');
}
function adts(config, sample) {
  const length = sample.length + 7, header = Buffer.alloc(7);
  header[0] = 0xff; header[1] = 0xf1;
  header[2] = (config.profile << 6) | (config.rate << 2) | (config.channels >> 2);
  header[3] = ((config.channels & 3) << 6) | (length >> 11);
  header[4] = (length >> 3) & 0xff; header[5] = ((length & 7) << 5) | 0x1f; header[6] = 0xfc;
  return [header, sample];
}
function segmentToAdts(data, config = audioConfig(data)) {
  const parts = [], top = boxes(data);
  for (const moof of top.filter(box => box.type === 'moof')) {
    const mdat = top.find(box => box.type === 'mdat' && box.start >= moof.end);
    for (const traf of boxes(data, moof.start + 8, moof.end).filter(box => box.type === 'traf')) {
      const inner = boxes(data, traf.start + 8, traf.end), tfhd = inner.find(box => box.type === 'tfhd');
      if (!tfhd) continue;
      const tf = data.readUInt32BE(tfhd.start + 8) & 0xffffff;
      let at = tfhd.start + 16 + (tf & 1 ? 8 : 0) + (tf & 2 ? 4 : 0) + (tf & 8 ? 4 : 0);
      const defaultSize = tf & 0x10 ? data.readUInt32BE(at) : 0;
      for (const trun of inner.filter(box => box.type === 'trun')) {
        const flags = data.readUInt32BE(trun.start + 8) & 0xffffff, count = data.readUInt32BE(trun.start + 12);
        at = trun.start + 16;
        let offset = flags & 1 ? moof.start + data.readInt32BE(at) : mdat ? mdat.start + 8 : -1;
        at += (flags & 1 ? 4 : 0) + (flags & 4 ? 4 : 0);
        for (let i = 0; i < count && offset >= 0; i++) {
          if (flags & 0x100) at += 4;
          const size = flags & 0x200 ? data.readUInt32BE(at) : defaultSize;
          at += (flags & 0x200 ? 4 : 0) + (flags & 0x400 ? 4 : 0) + (flags & 0x800 ? 4 : 0);
          if (!size || offset + size > data.length || size > 8184) throw new Error('A live audio segment was damaged.');
          parts.push(...adts(config, data.subarray(offset, offset + size))); offset += size;
        }
      }
    }
  }
  return Buffer.concat(parts);
}
// Cached files are plain audio; a live segment stub (emsg after moov) must never be replayed.
function isLiveSegment(head) {
  for (let offset = 0; offset + 8 <= head.length;) {
    const size = head.readUInt32BE(offset), type = head.toString('latin1', offset + 4, offset + 8);
    if (type === 'emsg') return true;
    if (size < 8 || type === 'moof' || type === 'mdat') return false;
    offset += size;
  }
  return false;
}
async function* liveSegments(fetch, resolve, { signal, behind = 3, delay = ms => new Promise(done => setTimeout(done, ms)), endAfter = 8 } = {}) {
  let entry = await resolve(false), seq = null, failures = 0, refreshes = 0, empty = 0;
  const retry = async message => { if (++failures > 5) throw new Error(message); await delay(1000 * failures); };
  while (true) {
    signal?.throwIfAborted();
    let response;
    try { response = await fetch(seq === null ? entry.url : `${entry.url}&sq=${seq}`, { headers: entry.headers, signal }); }
    catch (error) { if (signal?.aborted) throw error; await retry('The live stream could not be reached. Press Retry.'); continue; }
    const head = Number(response.headers.get('x-head-seqnum'));
    if ([401, 403, 410].includes(response.status)) {
      await response.body?.cancel();
      // Signed live URLs expire after a few hours; continue at the same segment with a fresh one.
      if (++refreshes > 3) throw new Error('YouTube stopped providing this live stream. Press Retry.');
      entry = await resolve(true); continue;
    }
    if (seq === null) {
      await response.body?.cancel();
      if (response.status !== 200 || !Number.isSafeInteger(head) || head < 0) { await retry('This live stream is not broadcasting right now.'); continue; }
      // A few segments behind the live edge keeps a buffer against network jitter.
      seq = Math.max(0, head - behind); continue;
    }
    if (response.status === 200) {
      const audio = segmentToAdts(Buffer.from(await response.arrayBuffer()));
      if (!audio.length) { await retry('The live stream sent an empty segment. Press Retry.'); continue; }
      yield audio;
      seq++; failures = 0; refreshes = 0; empty = 0; continue;
    }
    await response.body?.cancel();
    // 204: the server waited for a segment that does not exist yet. A long run means the broadcast ended.
    if (response.status === 204 || (Number.isSafeInteger(head) && seq > head)) { if (++empty >= endAfter) return; if (response.status !== 204) await delay(1000); continue; }
    // Older than the broadcast keeps: rejoin near the live edge.
    if (response.status === 404 && Number.isSafeInteger(head) && seq < head - behind) { seq = Math.max(0, head - behind); await retry('The live stream skipped too far. Press Retry.'); continue; }
    await retry('The live stream stopped responding. Press Retry.');
  }
}
function liveResponse(fetch, resolve, request) {
  // No length and no byte ranges: Chromium treats the response as an endless, unseekable stream.
  const headers = { 'Content-Type': 'audio/aac', 'Cache-Control': 'no-store' };
  if (request.method === 'HEAD') return new Response(null, { status: 200, headers });
  const abort = new AbortController(), signal = request.signal ? AbortSignal.any([request.signal, abort.signal]) : abort.signal;
  const segments = liveSegments(fetch, resolve, { signal });
  return new Response(new ReadableStream({
    async pull(controller) {
      try { const { value, done } = await segments.next(); if (done) controller.close(); else controller.enqueue(value); }
      catch (error) { abort.abort(); controller.error(error); }
    },
    async cancel() { abort.abort(); await segments.return().catch(() => {}); }
  }), { status: 200, headers });
}
module.exports = { liveSegments, liveResponse, segmentToAdts, audioConfig, isLiveSegment, boxes };
