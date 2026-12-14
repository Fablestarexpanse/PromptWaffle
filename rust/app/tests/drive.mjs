// Drive the test app over WebView2's debugging port. Steps, one per argument:
//   eval:<js>   print the value      key:<Key>   press a key      wait:<ms>
//   drag:x1,y1,x2,y2[,alt]   a real mouse drag (one click when both points are the same)
const port = process.env.CDP_PORT || 9333;
const pages = await (await fetch(`http://127.0.0.1:${port}/json`)).json();
// The Workflow view adds ComfyUI's editor as a second page: take the app's own.
const own = pages.filter(p => p.type === 'page');
const ws = new WebSocket((own.find(p => p.url.includes('dioxus')) ?? own[0]).webSocketDebuggerUrl);
await new Promise(r => ws.onopen = r);
let id = 0; const waiting = new Map();
ws.onmessage = m => { const d = JSON.parse(m.data); waiting.get(d.id)?.(d); };
const send = (method, params = {}) => new Promise(r => { waiting.set(++id, r); ws.send(JSON.stringify({ id, method, params })); });
const codes = { Escape: 27, ArrowDown: 40, ArrowUp: 38, Enter: 13 };
for (const step of process.argv.slice(2)) {
  const [kind, ...rest] = step.split(':'); const arg = rest.join(':');
  if (kind === 'eval') {
    const r = await send('Runtime.evaluate', { expression: arg, returnByValue: true, awaitPromise: true });
    console.log(arg.slice(0, 70).padEnd(70), '=>', JSON.stringify(r.result?.result?.value ?? r.result?.exceptionDetails?.text));
  } else if (kind === 'key') {
    for (const type of ['rawKeyDown', 'keyUp'])
      await send('Input.dispatchKeyEvent', { type, key: arg, code: arg, windowsVirtualKeyCode: codes[arg], nativeVirtualKeyCode: codes[arg] });
    await new Promise(r => setTimeout(r, 400));
  } else if (kind === 'drag') {
    const [x1, y1, x2, y2, alt] = arg.split(','), modifiers = alt === 'alt' ? 1 : 0, steps = 12;
    const mouse = (type, x, y) => send('Input.dispatchMouseEvent', { type, x: +x, y: +y, button: 'left', buttons: type === 'mouseReleased' ? 0 : 1, clickCount: 1, modifiers });
    await mouse('mousePressed', x1, y1);
    for (let i = 1; i <= steps; i++) await mouse('mouseMoved', +x1 + (x2 - x1) * i / steps, +y1 + (y2 - y1) * i / steps);
    await mouse('mouseReleased', x2, y2);
    await new Promise(r => setTimeout(r, 300));
  } else if (kind === 'wait') await new Promise(r => setTimeout(r, +arg));
}
ws.close();
