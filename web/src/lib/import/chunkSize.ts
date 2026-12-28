const MIB = 1024 * 1024;
const SMALLEST = MIB;
const LARGEST = 16 * MIB;
const QUICK_MS = 5_000;
const SLOW_MS = 20_000;

export class ChunkSize {
  bytes = 4 * MIB;
  #limit = LARGEST;

  sent(bytes: number, ms: number): void {
    if (ms > SLOW_MS) this.bytes = Math.max(SMALLEST, this.bytes / 2);
    else if (ms < QUICK_MS && bytes >= this.bytes) {
      this.bytes = Math.min(this.#limit, this.bytes * 2);
    }
  }

  slow(): void {
    this.bytes = Math.max(SMALLEST, this.bytes / 2);
  }

  refused(): boolean {
    if (this.bytes <= SMALLEST) return false;
    this.bytes = Math.max(SMALLEST, this.bytes / 2);
    this.#limit = this.bytes;
    return true;
  }
}
