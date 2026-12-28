// The frame's end of the line to the page. Only desmos.com may open it, and only once.
import { HELLO } from './protocol.ts';

export function line<Out, In>(hear: (message: In) => void): Promise<(message: Out, move?: Transferable[]) => void> {
  return new Promise(done => {
    const greet = (e: MessageEvent) => {
      if (e.source !== parent || e.origin !== 'https://www.desmos.com' || e.data !== HELLO || !e.ports[0]) return;
      removeEventListener('message', greet);
      const port = e.ports[0];
      port.onmessage = m => hear(m.data as In);
      done((message, move = []) => port.postMessage(message, move));
    };
    addEventListener('message', greet);
    parent.postMessage(HELLO, 'https://www.desmos.com');
  });
}
