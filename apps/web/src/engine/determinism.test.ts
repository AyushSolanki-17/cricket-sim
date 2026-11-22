import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, it } from "vitest";
import {
  catalogConfig,
  initEngineSync,
  MatchClient,
  recommended,
  recommendedSubstitution,
} from "@cricket-sim/engine";
import { MatchController } from "./controller";
import type { PlaybackSpeed } from "@/game/playback";

initEngineSync(
  readFileSync(
    fileURLToPath(
      new URL(
        "../../../../packages/engine/wasm/cts_engine_bg.wasm",
        import.meta.url,
      ),
    ),
  ),
);

it.each(["human", "ai"] as const)(
  "every ball is presented and real WASM hashes agree across speeds, skip and batch for %s vs AI",
  async (control) => {
    const hashes: string[] = [];
    const counts: number[] = [];
    for (const speed of [0.5, 1, 2, 4, "skip", "batch"] as const) {
      const match = MatchClient.create(
        catalogConfig({
          seed: 7,
          teams: ["RCB", "MI"],
          controllers: [control, "ai"],
        }),
      );
      const controller = new MatchController(
        {
          step: async () => match.step(),
          run: async (n) => match.run(n),
          view: async (perspective) => match.view(perspective),
          submit: async (command) => match.submit(command),
          stateHash: async () => match.stateHash(),
          dispose: async () => match.dispose(),
        },
        control === "human" ? { type: "team", team: 0 } : { type: "spectator" },
      );
      controller.setPaused(true);
      controller.setSpeed(speed === "batch" ? 1 : (speed as PlaybackSpeed));
      let presentations = 0;
      if (speed === "batch") await controller.simulate("end");
      else {
        for (
          let steps = 0;
          steps < 1000 && controller.getSnapshot().status !== "complete";
          steps++
        ) {
          // As the AI captain would: its Impact Player first, then the decision.
          const decision = controller.getSnapshot().view?.waiting[0];
          await controller.advance(
            decision
              ? (recommendedSubstitution(decision) ?? recommended(decision))
              : undefined,
          );
          if (controller.getSnapshot().status === "presenting") {
            presentations++;
            controller.setPaused(false);
            controller.frame(0);
            controller.frame(
              (controller.getSnapshot().delivery!.timeline.duration * 1000) /
                (speed === "skip" ? 1 : speed) +
                1,
            );
            controller.setPaused(true);
          }
        }
      }
      expect(controller.getSnapshot().status).toBe("complete");
      hashes.push(controller.getSnapshot().hash!);
      const count = controller
        .getSnapshot()
        .events.filter((event) => event.type === "delivery").length;
      counts.push(count);
      if (typeof speed === "number") expect(presentations).toBe(count);
      await controller.dispose();
    }
    expect(new Set(hashes)).toEqual(new Set(["c94b28188c706a95"]));
    expect(new Set(counts).size).toBe(1);
  },
);
