// Copyright (C) 2026 HARDWARIO a.s.
// SPDX-License-Identifier: GPL-3.0-or-later
// Cloudflare serves the whole website from files. Only the films and the music come through here: Safari plays them only if
// it can ask for a part of a file, and Cloudflare always sends all of it.
export default {
  async fetch(request, env) {
    const all = await env.ASSETS.fetch(new Request(request.url, { method: request.method }));
    if (all.status !== 200) return all;
    const headers = new Headers(all.headers);
    headers.set('Accept-Ranges', 'bytes');
    // The name of a film changes with its contents. This must not be in _headers, which also counts for "not found".
    headers.set('Cache-Control', 'public, max-age=31536000, immutable');
    const asked = /^bytes=(\d*)-(\d*)$/.exec(request.headers.get('Range') || '');
    if (request.method !== 'GET' || !asked || asked[0] === 'bytes=-') return new Response(all.body, { headers });

    const data = await all.arrayBuffer();
    const size = data.byteLength;
    // "bytes=-500" means the last 500.
    const start = asked[1] ? Number(asked[1]) : Math.max(size - Number(asked[2]), 0);
    const end = asked[1] && asked[2] ? Math.min(Number(asked[2]), size - 1) : size - 1;
    if (start > end) return new Response(null, { status: 416, headers: { 'Content-Range': `bytes */${size}` } });
    headers.set('Content-Range', `bytes ${start}-${end}/${size}`);
    headers.set('Content-Length', String(end - start + 1));
    return new Response(data.slice(start, end + 1), { status: 206, headers });
  },
};
