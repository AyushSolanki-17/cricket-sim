export type PlaybackSpeed = 0.5 | 1 | 2 | 4 | "skip";

/** A presentation-only clock. All timestamps are animation-frame milliseconds. */
export class PlaybackClock {
  time = 0;
  private last: number | null = null;
  private duration = 0;

  reset(duration: number): void {
    this.time = 0;
    this.duration = Math.max(0, duration);
    this.last = null;
  }

  suspend(): void {
    this.last = null;
  }

  finish(): void {
    this.time = this.duration;
    this.last = null;
  }

  sample(
    timestamp: number,
    speed: Exclude<PlaybackSpeed, "skip">,
    paused: boolean,
  ): number {
    if (!paused && this.last !== null) {
      this.time = Math.min(
        this.duration,
        this.time + (Math.max(0, timestamp - this.last) / 1000) * speed,
      );
    }
    this.last = timestamp;
    return this.time;
  }
}
