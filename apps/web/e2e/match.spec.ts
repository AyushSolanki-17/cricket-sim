import { expect, test } from "@playwright/test";
import { callToss } from "./toss";

test("real worker completes a deterministic AI match", async ({ page }) => {
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  const wasm = page.waitForResponse(
    (response) =>
      response.url().endsWith("/cts_engine_bg.wasm") && response.ok(),
  );
  await page.goto("/debug");
  await wasm;
  await page.getByRole("button", { name: "Run AI match" }).click();
  await expect(page.getByTestId("debug-result")).toContainText(
    "MATCH COMPLETE",
  );
  const hash = await page.getByTestId("state-hash").innerText();
  await expect(page.locator(".debug-commentary li")).toHaveCount(10);
  await page.getByRole("button", { name: "Run AI match" }).click();
  await expect(page.getByTestId("state-hash")).toHaveText(hash);
  expect(errors).toEqual([]);
});

test("squads show rating bars and invalid configs are shown inline", async ({
  page,
}) => {
  await page.goto("/new");
  await expect(
    page.getByRole("heading", { name: "The playing elevens" }),
  ).toBeVisible();
  await expect(page.getByRole("meter")).toHaveCount(44);
  const team = await page.getByLabel("Your team", { exact: true }).inputValue();
  await page.getByLabel("Opponent", { exact: true }).selectOption(team);
  await page.getByRole("button", { name: "Walk out for the toss" }).click();
  await expect(
    page
      .getByRole("alert")
      .filter({ hasText: "the two teams must be different" }),
  ).toBeVisible();
  await expect(page).toHaveURL(/\/new$/);
});

test("a human can start and accept every decision through to the result", async ({
  page,
}) => {
  test.setTimeout(120_000);
  await page.goto("/new");
  await page.getByLabel("Match seed", { exact: true }).fill("7");
  await page.context().setOffline(true);
  await page.getByRole("button", { name: "Walk out for the toss" }).click();
  await expect(page).toHaveURL(/\/match\//);
  await callToss(page);
  await expect(
    page.getByText("won the toss.", { exact: false }).first(),
  ).toBeVisible();
  await expect(
    page.getByRole("heading", { name: "You won the toss." }),
  ).toBeVisible();
  await page.getByRole("button", { name: "Skip", exact: true }).click();
  const pitchReport = page.getByRole("region", { name: "Live pitch and weather conditions" });
  const nextAction = page.getByRole("button", { name: /^Auto$/ });
  for (let decisions = 0; decisions < 4; decisions++) {
    if (await pitchReport.getByText(/cm avg\. off-pitch movement/).count()) break;
    await expect(nextAction).toBeVisible();
    await nextAction.click();
  }
  await expect(pitchReport).toContainText(/cm avg\. off-pitch movement/);
  const complete = page.getByRole("link", { name: "Play another match" });
  for (let decisions = 0; decisions < 700; decisions++) {
    await expect(nextAction.or(complete)).toBeVisible();
    if (await complete.isVisible()) break;
    await nextAction.click();
  }
  await expect(complete).toBeVisible();
  await expect(page.locator(".scoreboard")).not.toContainText("Ready to play");
  await expect(
    page.getByRole("heading", {
      name: "Deccan Thunder won 5 wickets (28 balls left)",
      exact: true,
    }),
  ).toBeVisible();
});

test("setup fits a tablet without horizontal overflow", async ({ page }) => {
  await page.setViewportSize({ width: 768, height: 1024 });
  await page.goto("/new");
  await expect(
    page.getByRole("button", { name: "Walk out for the toss" }),
  ).toBeVisible();
  expect(
    await page.evaluate(
      () => document.documentElement.scrollWidth <= window.innerWidth,
    ),
  ).toBe(true);
});

test("pitch preparation changes the engine profile and conditions are visible in the match", async ({ page }) => {
  await page.goto("/new");
  await expect(page.getByRole("heading", { name: "Prepare the surface" })).toBeVisible();
  await page.getByRole("button", { name: /Roll/ }).click();
  await page.getByText("Fine-tune pitch profile").click();
  await expect(page.getByText("0.78", { exact: true })).toBeVisible();
  await page.getByLabel("Starting material recipe").selectOption({ label: "Black-clay mix" });
  const pitchMap = page.locator("svg.pitch-workshop-map");
  await expect(pitchMap).toContainText("METRES FROM END A");
  await expect(pitchMap).toContainText("METRES FROM END B");
  await pitchMap.focus();
  await pitchMap.press("Enter");
  await expect(pitchMap.locator("ellipse.map-patch")).toHaveCount(1);
  await expect(page.getByText("Selected centre: 5.6 m from End A stumps.")).toBeVisible();
  const mapBox = await pitchMap.boundingBox();
  if (!mapBox) throw new Error("Pitch map has no visible bounds");
  await page.mouse.move(mapBox.x + mapBox.width * 0.25, mapBox.y + mapBox.height * 0.5);
  await page.mouse.down();
  await page.mouse.move(mapBox.x + mapBox.width * 0.75, mapBox.y + mapBox.height * 0.5, { steps: 12 });
  await page.mouse.up();
  await expect(pitchMap.locator("ellipse.map-patch").count()).resolves.toBeGreaterThan(12);
  await page.getByRole("button", { name: /Turn & grip/ }).click();
  await page.getByLabel("Starting material recipe").selectOption({ label: "Black-clay mix" });
  await page.getByRole("button", { name: "Dewy evening" }).click();
  const dewSlider = page.getByRole("slider", { name: "Evening dew" });
  await page.getByText("Fine-tune weather conditions").click();
  await dewSlider.focus();
  await dewSlider.press("End");
  await page.getByLabel("Match seed", { exact: true }).fill("2026");
  await page.getByRole("button", { name: "Walk out for the toss" }).click();
  await expect(page).toHaveURL(/\/match\//);
  await expect(page.getByRole("heading", { name: "Call the toss." })).toBeVisible();
  await expect(page.getByRole("heading", { name: "Black-clay mix" })).toBeVisible();
  const pitchReport = page.getByRole("region", { name: "Live pitch and weather conditions" });
  await expect(pitchReport).toContainText("No bounce readings yet");
  await expect(page.getByText("100% dew setting")).toBeVisible();
});

for (const choice of ["Bat first", "Bowl first"]) {
  test(`human toss winner can choose ${choice.toLowerCase()}`, async ({
    page,
  }) => {
    await page.goto("/new");
    await page.getByLabel("Match seed", { exact: true }).fill("7");
    await page.getByRole("button", { name: "Walk out for the toss" }).click();
    await callToss(page);
    await page.getByRole("button", { name: new RegExp(`^${choice}`) }).click();
    await expect(page.locator(".toss-note")).toContainText(
      `elected to ${choice === "Bat first" ? "bat" : "bowl"}.`,
    );
    await expect(
      page.getByRole("heading", { name: "You won the toss." }),
    ).toHaveCount(0);
  });
}

test("failed WASM loading shows a recoverable error", async ({ page }) => {
  await page.route("**/cts_engine_bg.wasm", (route) =>
    route.fulfill({ status: 503, body: "Unavailable" }),
  );
  await page.goto("/new");
  await expect(
    page.getByRole("heading", { name: "Couldn’t load the match engine." }),
  ).toBeVisible();
  await page.unroute("**/cts_engine_bg.wasm");
  await page.getByRole("button", { name: "Try again" }).click();
  await expect(
    page.getByRole("heading", { name: "The playing elevens" }),
  ).toBeVisible();
});
