// A frame of the extension on the page, and the private line to it.
import { HELLO } from '../shared/protocol.ts';

export class Frame<Out, In> {
  readonly element = document.createElement('iframe');
  private port: MessagePort | null = null;
  private waiting: Out[] = [];
  private readonly greet: (e: MessageEvent) => void;

  constructor(base: string, file: string, title: string, hear: (message: In) => void) {
    const origin = new URL(base).origin;
    this.element.title = title;
    this.element.src = base + file;
    this.element.allow = 'clipboard-read; clipboard-write; fullscreen';
    // the frame speaks first, when it listens
    this.greet = e => {
      if (e.source !== this.element.contentWindow || e.origin !== origin || e.data !== HELLO) return;
      this.port?.close();
      const { port1, port2 } = new MessageChannel();
      port1.onmessage = e => hear(e.data as In);
      this.port = port1;
      this.element.contentWindow!.postMessage(HELLO, origin, [port2]);
      for (const m of this.waiting.splice(0)) port1.postMessage(m);
    };
    addEventListener('message', this.greet);
  }

  say(message: Out) { if (this.port) this.port.postMessage(message); else this.waiting.push(message); }

  remove() { removeEventListener('message', this.greet); this.port?.close(); this.element.remove(); }
}
