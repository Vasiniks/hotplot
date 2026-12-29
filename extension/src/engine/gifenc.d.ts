declare module 'gifenc' {
  type Colours = number[][];
  type Format = 'rgb565' | 'rgb444' | 'rgba4444';
  export function quantize(rgba: Uint8Array | Uint8ClampedArray, most: number, how?: { format?: Format }): Colours;
  export function applyPalette(rgba: Uint8Array | Uint8ClampedArray, colours: Colours, format?: Format): Uint8Array;
  export function GIFEncoder(how?: { auto?: boolean; initialCapacity?: number }): {
    writeHeader(): void;
    writeFrame(index: Uint8Array, width: number, height: number, how: { palette?: Colours; first?: boolean; delay?: number; repeat?: number; dispose?: number; transparent?: boolean; transparentIndex?: number }): void;
    finish(): void; reset(): void; bytes(): Uint8Array<ArrayBuffer>;
  };
}
