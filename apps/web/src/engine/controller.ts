import { recommended, recommendedSubstitution } from "@cricket-sim/engine";
import type {
  Command,
  DeliveryEvent,
  Event,
  MatchView,
  Perspective,
  Step,
  FieldSetting,
  FieldPreview,
  FieldSpot,
  DeliveryIntent,
  DeliveryPreview,
} from "@cricket-sim/engine";
import type { AsyncMatchApi } from "@cricket-sim/engine/worker-client";
import { errorText } from "@/game/format";
import { ballMoments, type Highlight } from "@/game/highlights";
import { PlaybackClock } from "@/game/playback";
import type { PlaybackSpeed } from "@/game/playback";

export type MatchState = {
  status: "idle" | "stepping" | "presenting" | "awaiting" | "complete";
  view: MatchView | null;
  events: readonly Event[];
  delivery: DeliveryEvent | null;
  error: string | null;
  speed: PlaybackSpeed;
  paused: boolean;
  reducedMotion: boolean;
  summary: string | null;
  hash: string | null;
  /** A wicket or milestone being shown; automatic stepping waits until it clears. */
  highlight: Highlight | null;
};

/** How long a highlight holds the next ball at 1× (shorter at higher speeds). */
export const HIGHLIGHT_HOLD_MS = 2400;

export type MatchConnection = Pick<
  AsyncMatchApi,
  "step" | "run" | "submit" | "view" | "stateHash"
> & Partial<Pick<AsyncMatchApi, "isComplete" | "save" | "previewField" | "autoField" | "fieldSpot" | "previewDelivery">> & { dispose(): Promise<unknown> };
type Presentation = {
  events: readonly Event[];
  index: number;
  view: MatchView;
  complete: boolean;
  hash: string | null;
};

/** Serializes worker commands and presents only already-resolved engine events. */
export class MatchController {
  private state: MatchState = {
    status: "idle",
    view: null,
    events: [],
    delivery: null,
    error: null,
    speed: 1,
    paused: false,
    reducedMotion: false,
    summary: null,
    hash: null,
    highlight: null,
  };
  private listeners = new Set<() => void>();
  private clock = new PlaybackClock();
  private pending: Presentation | null = null;
  private disposed = false;
  private busy = false;
  private scheduled = false;
  private presented: DeliveryEvent | null = null;
  private highlightTimer: ReturnType<typeof setTimeout> | null = null;

  constructor(
    private readonly match: MatchConnection,
    private readonly perspective: Perspective,
  ) {}

  getSnapshot = (): MatchState => this.state;
  previewField(field: FieldSetting): Promise<FieldPreview | null> {
    return this.match.previewField?.(field) ?? Promise.resolve(null);
  }
  /** The bowling side's plan flown with no error. Pure: it never changes the match. */
  previewDelivery(team: number, intent: DeliveryIntent): Promise<DeliveryPreview | null> {
    return this.match.previewDelivery?.(team, intent) ?? Promise.resolve(null);
  }
  /** The field an AI bowling side will set for the next ball. Pure. */
  autoField(): Promise<FieldSetting | null> {
    return this.match.autoField?.() ?? Promise.resolve(null);
  }
  fieldSpot(x: number, y: number): Promise<FieldSpot | null> {
    return this.match.fieldSpot?.(x, y) ?? Promise.resolve(null);
  }
  async restore(): Promise<void> {
    const [view, complete] = await Promise.all([
      this.match.view(this.perspective),
      this.match.isComplete?.() ?? Promise.resolve(false),
    ]);
    this.update({
      view,
      status: complete ? "complete" : view.waiting.length ? "awaiting" : "idle",
      hash: complete ? await this.match.stateHash() : null,
      error: null,
    });
    this.schedule();
  }
  save() {
    if (!this.match.save) throw new Error("Match saving is unavailable.");
    return this.match.save();
  }
  subscribe = (listener: () => void): (() => void) => {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  };

  private update(patch: Partial<MatchState>): void {
    if (this.disposed) return;
    this.state = { ...this.state, ...patch };
    this.listeners.forEach((listener) => listener());
  }

  private status(view: MatchView, complete: boolean): MatchState["status"] {
    return complete ? "complete" : view.waiting.length ? "awaiting" : "idle";
  }

  private schedule(): void {
    if (
      this.scheduled ||
      this.disposed ||
      this.state.paused ||
      this.state.error ||
      this.state.highlight ||
      this.state.status !== "idle"
    )
      return;
    this.scheduled = true;
    queueMicrotask(() => {
      this.scheduled = false;
      if (!this.state.paused && this.state.status === "idle")
        void this.advance();
    });
  }

  async advance(command?: Command, run = false): Promise<void> {
    if (run) return this.simulate("next");
    if (
      this.busy ||
      this.disposed ||
      this.state.status === "complete" ||
      this.pending
    )
      return;
    this.busy = true;
    const previousStatus = this.state.status;
    this.clearHighlight();
    this.update({ status: "stepping", error: null, summary: null });
    try {
      const before =
        this.state.view ?? (await this.match.view(this.perspective));
      if (command) await this.match.submit(command);
      const step = await this.match.step();
      const view = await this.match.view(this.perspective);
      const hash = step.complete ? await this.match.stateHash() : null;
      if (this.disposed) return;
      this.pending = {
        events: step.events,
        index: 0,
        view,
        complete: step.complete,
        hash,
      };
      this.update({ view: before });
      this.drain();
    } catch (error) {
      this.update({ status: previousStatus, error: errorText(error) });
    } finally {
      this.busy = false;
      this.schedule();
    }
  }

  /** Drain non-delivery events, stopping at each ball until its playback finishes. */
  private drain(): void {
    const pending = this.pending;
    if (!pending || this.disposed) return;
    const events = [...this.state.events];
    while (pending.index < pending.events.length) {
      const event = pending.events[pending.index++]!;
      if (event.type === "delivery") {
        this.clock.reset(event.delivery.timeline.duration);
        if (this.state.speed !== "skip" && !this.state.reducedMotion) {
          this.update({
            events,
            delivery: event.delivery,
            status: "presenting",
          });
          return;
        }
        this.clock.finish();
        this.update({ delivery: event.delivery });
        this.presented = event.delivery;
      }
      events.push(event);
    }
    this.pending = null;
    const presented = this.presented;
    this.presented = null;
    this.update({
      events,
      view: pending.view,
      status: this.status(pending.view, pending.complete),
      hash: pending.hash,
    });
    if (presented) this.showHighlight(presented, pending.view);
    this.schedule();
  }

  /** Presentation only: the banner and the pause before the next ball never reach the engine. */
  private showHighlight(delivery: DeliveryEvent, view: MatchView): void {
    this.clearHighlight();
    const moments = ballMoments(delivery, view);
    if (!moments.length) return;
    // Skip and reduced motion resolve balls at once, so they get the shortest hold.
    const speed =
      this.state.speed === "skip" || this.state.reducedMotion ? 4 : Math.max(1, this.state.speed);
    this.update({ highlight: { delivery, moments } });
    this.highlightTimer = setTimeout(() => {
      this.highlightTimer = null;
      this.dismissHighlight();
    }, HIGHLIGHT_HOLD_MS / speed);
  }

  private clearHighlight(): void {
    if (this.highlightTimer !== null) clearTimeout(this.highlightTimer);
    this.highlightTimer = null;
    this.presented = null;
    if (this.state.highlight) this.update({ highlight: null });
  }

  dismissHighlight = (): void => {
    if (!this.state.highlight && this.highlightTimer === null) return;
    this.clearHighlight();
    this.schedule();
  };

  /** Called by the renderer's RAF. React is notified only at event boundaries. */
  frame(timestamp: number): number {
    if (this.state.status !== "presenting") return this.clock.time;
    const speed = this.state.speed === "skip" ? 1 : this.state.speed;
    const time = this.clock.sample(timestamp, speed, this.state.paused);
    if (time >= (this.state.delivery?.timeline.duration ?? 0))
      this.skipCurrent();
    return this.clock.time;
  }

  suspend(): void {
    this.clock.suspend();
  }

  skipCurrent = (): void => {
    if (!this.pending || this.state.status !== "presenting") return;
    this.clock.finish();
    const delivery = this.state.delivery;
    if (delivery) {
      this.presented = delivery;
      this.update({
        events: [...this.state.events, { type: "delivery", delivery }],
      });
    }
    this.drain();
  };

  setSpeed(speed: PlaybackSpeed): void {
    this.clock.suspend();
    this.update({ speed });
    if (speed === "skip") this.skipCurrent();
  }

  setPaused(paused: boolean): void {
    this.clock.suspend();
    this.update({ paused });
    this.schedule();
  }

  setReducedMotion(reducedMotion: boolean): void {
    this.update({ reducedMotion });
    if (reducedMotion) this.skipCurrent();
  }

  /** Batch simulation keeps all engine records but never queues their animations. */
  async simulate(until: "next" | "innings" | "end"): Promise<void> {
    if (this.busy || this.disposed || this.state.status === "complete") return;
    this.busy = true;
    // Finish the already-resolved ball before asking the worker for more.
    this.skipCurrent();
    this.clearHighlight();
    this.update({ status: "stepping", error: null, summary: null });
    let count = 0;
    let inningsComplete = false;
    try {
      let complete = false;
      const initialView = this.state.view ?? (await this.match.view(this.perspective));
      const targetInnings = initialView.live?.innings ?? initialView.innings.length;
      do {
        const before =
          this.state.view ?? (await this.match.view(this.perspective));
        if (until === "end" || until === "innings") {
          // As the AI captain would: its substitution first, then the decision.
          let waiting = before.waiting;
          while (waiting.length) {
            const decision = waiting[0]!;
            const substitution = recommendedSubstitution(decision);
            await this.match.submit(substitution ?? recommended(decision));
            waiting = substitution ? (await this.match.view(this.perspective)).waiting : waiting.slice(1);
          }
        }
        const step: Step = await this.match.run(until === "innings" ? 1 : 1000);
        const view = await this.match.view(this.perspective);
        if (this.disposed) return;
        const deliveries = step.events.filter(
          (event) => event.type === "delivery",
        );
        count += deliveries.length;
        const delivery = deliveries.at(-1)?.delivery ?? this.state.delivery;
        if (delivery) {
          this.clock.reset(delivery.timeline.duration);
          this.clock.finish();
        }
        complete = step.complete;
        inningsComplete = step.events.some(
          (event) => event.type === "innings_completed" && event.innings === targetInnings,
        );
        this.update({
          events: [...this.state.events, ...step.events],
          view,
          delivery,
        });
        if (until === "next" || (until === "innings" && inningsComplete)) break;
        if (!complete && !view.waiting.length && !step.events.length)
          throw new Error("The engine made no progress. Please try again.");
      } while (!complete);
      const view = this.state.view!;
      const summary = `Simulated ${count} deliveries. ${complete ? "Match complete." : inningsComplete ? "Innings complete." : view.waiting.length ? "Your next decision is ready." : "Ready to continue."}`;
      this.update({
        status: this.status(view, complete),
        summary,
        hash: complete ? await this.match.stateHash() : null,
      });
    } catch (error) {
      this.update({
        status: this.state.view?.waiting.length ? "awaiting" : "idle",
        error: errorText(error),
      });
    } finally {
      this.busy = false;
    }
  }

  async dispose(): Promise<void> {
    if (this.disposed) return;
    this.clearHighlight();
    this.disposed = true;
    this.pending = null;
    this.listeners.clear();
    await this.match.dispose();
  }
}
