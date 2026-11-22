import { expect, test } from "@playwright/test";
import { callToss, handInSheet, teamSheet, walkOut } from "./toss";

/** RCB (human) v MI with seed 7: the human wins the toss and bats first. */
async function toTheSheet(page: import("@playwright/test").Page, team = "RCB", opponent = "MI") {
  await page.goto("/new");
  await page.getByLabel("Match seed", { exact: true }).fill("7");
  await page.getByLabel("Your team", { exact: true }).selectOption(team);
  await page.getByLabel("Opponent", { exact: true }).selectOption(opponent);
  await walkOut(page);
  await callToss(page);
  await page.getByRole("button", { name: /^Bat first/ }).click();
  await expect(teamSheet(page)).toBeVisible();
  return teamSheet(page);
}

test("real worker completes a deterministic AI match", async ({ page }) => {
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  const wasm = page.waitForResponse(
    (response) =>
      new URL(response.url()).pathname === "/cts_engine_bg.wasm" && response.ok(),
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
    page.getByRole("heading", { name: "Squad previews" }),
  ).toBeVisible();
  await expect(page.getByRole("meter")).toHaveCount(44);
  // A side can never play itself: the opponent list leaves out your team, and
  // choosing the current opponent as your team swaps the sides.
  const team = await page.getByLabel("Your team", { exact: true }).inputValue();
  const opponent = await page.getByLabel("Opponent", { exact: true }).inputValue();
  await expect(page.getByLabel("Opponent", { exact: true }).locator(`option[value="${team}"]`)).toHaveCount(0);
  await page.getByLabel("Your team", { exact: true }).selectOption(opponent);
  await expect(page.getByLabel("Opponent", { exact: true })).toHaveValue(team);
  await page.getByLabel("Match seed").fill("-5");
  await page.getByRole("button", { name: "Prepare the wicket" }).click();
  await expect(
    page
      .getByRole("alert")
      .filter({ hasText: "Seed must be a non-negative safe integer." }),
  ).toBeVisible();
  // A match-level problem stays on the match step.
  await expect(page.getByRole("heading", { name: "Squad previews" })).toBeVisible();
  await expect(page).toHaveURL(/\/new$/);
});

test("the format is chosen in setup and only the IPL is playable", async ({ page }) => {
  await page.goto("/new");
  const formats = page.getByRole("group", { name: "Format" });
  await expect(formats.getByRole("radio", { name: /IPL-style T20/ })).toBeChecked();
  await expect(formats.getByRole("radio", { name: /T20 International/ })).toBeDisabled();
  await expect(formats).toContainText("Coming soon");
  // Under IPL rules the XI is named after the toss: setup goes straight to the pitch.
  await expect(page.getByRole("list", { name: "Match setup progress" })).toContainText("Team sheet");
  await page.getByRole("button", { name: "Prepare the wicket" }).click();
  await expect(page.getByRole("heading", { name: /Prepare the/ })).toBeVisible();
});

test("team sheet problems are shown in the sheet after the toss", async ({ page }) => {
  const sheet = await toTheSheet(page, "MI", "RCB");
  await expect(sheet.locator(".lineup-count")).toContainText("4 OS");
  // Two keepers can play, but de Kock is a fifth overseas player.
  const subs = sheet.getByRole("button", { name: "Remove Quinton de Kock from the substitutes" });
  if (await subs.count()) await subs.click();
  await sheet.getByRole("button", { name: "Remove Rohit Sharma from playing XI" }).click();
  await sheet.getByRole("button", { name: "Add Quinton de Kock to playing XI" }).click();
  await sheet.getByRole("button", { name: /Hand in the team sheet/ }).click();
  await expect(sheet.getByRole("alert")).toContainText("5 overseas players");
  // Dropping another overseas player makes the XI valid with both keepers.
  await sheet.getByRole("button", { name: "Remove Will Jacks from playing XI" }).click();
  await sheet.getByRole("button", { name: "Add Rohit Sharma to playing XI" }).click();
  await sheet.getByRole("button", { name: /Hand in the team sheet/ }).click();
  await expect(sheet).toHaveCount(0);
  await expect(page.locator(".commentary-panel, .decision-panel").first()).toBeVisible();
});

test("the team sheet sets the XI, batting order and substitutes", async ({ page }) => {
  // Native drag and drop is cancelled if Playwright scrolls mid-drag.
  await page.setViewportSize({ width: 1440, height: 2600 });
  const sheet = await toTheSheet(page);
  const lineup = sheet.locator(".lineup-picker");
  await expect(lineup).toHaveCount(1);
  await expect(lineup.locator("ol.xi-player-list > li[draggable]")).toHaveCount(11);
  await expect(lineup.locator(".xi-substitute-list > li:not(.xi-open-slot)")).toHaveCount(5);
  await expect(lineup.locator(".xi-reserve-list > li")).toHaveCount(9);
  const rows = lineup.locator("ol.xi-player-list li[draggable]");
  const opener = await rows.nth(0).locator("strong").innerText();
  const third = await rows.nth(2).locator("strong").innerText();
  await rows.nth(0).dragTo(rows.nth(2));
  await expect(rows.nth(2).locator("strong")).toHaveText(opener);
  await expect(rows.nth(1).locator("strong")).toHaveText(third);
  // A local player: the XI already has four overseas players.
  const reserve = lineup.locator(".xi-reserve-list > li").filter({ hasNotText: "· OS" }).first();
  const reserveName = await reserve.locator("strong").innerText();
  const replaced = await rows.nth(5).locator("strong").innerText();
  await reserve.dragTo(rows.nth(5));
  await expect(rows.nth(5).locator("strong")).toHaveText(reserveName);
  await expect(lineup.locator(".xi-reserve-list")).toContainText(replaced);
  // A substitute goes back to the reserves; a reserve can be named instead.
  const sub = lineup.locator(".xi-substitute-list > li:not(.xi-open-slot)").first();
  const subName = await sub.locator("strong").innerText();
  await sub.getByRole("button", { name: `Remove ${subName} from the substitutes` }).click();
  await expect(lineup.locator(".xi-reserve-list")).toContainText(subName);
  await lineup.getByRole("button", { name: `Name ${replaced} as a substitute` }).click();
  await expect(lineup.locator(".xi-substitute-list")).toContainText(replaced);
  await rows.nth(10).dragTo(lineup.locator(".xi-reserves"));
  await expect(rows).toHaveCount(10);
  await sheet.getByRole("button", { name: /Hand in the team sheet/ }).click();
  await expect(sheet.getByRole("alert")).toContainText("Select exactly 11 players (10 selected).");
  await lineup.getByRole("button", { name: /^Add .* to playing XI$/ }).first().click();
  await sheet.getByRole("button", { name: /Hand in the team sheet/ }).click();
  await expect(sheet).toHaveCount(0);
});

test("captain and wicketkeeper are set from the player menu and pass to a replacement", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 2600 });
  const sheet = await toTheSheet(page);
  const lineup = sheet.locator(".lineup-picker");
  await expect(lineup.getByRole("radio")).toHaveCount(0);
  const rows = lineup.locator("ol.xi-player-list > li[draggable]");
  // A player who holds neither role yet.
  const name = await rows.filter({ hasNot: page.locator(".xi-role-badge") }).nth(3).locator("strong").innerText();
  const row = rows.filter({ hasText: name });
  await row.click({ button: "right" });
  await page.getByRole("menuitemradio", { name: "Make captain" }).click();
  await expect(row.locator(".xi-role-badge.captain")).toHaveCount(1);
  await expect(lineup.locator("ol .xi-role-badge.captain")).toHaveCount(1);
  // Keyboard path through the ⋯ button.
  await row.getByRole("button", { name: `${name} options: captain, wicketkeeper` }).click();
  // Focus starts on the first available choice; the captain item is already taken.
  await expect(page.getByRole("menuitemradio", { name: "Make wicketkeeper" })).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(row.locator(".xi-role-badge.keeper")).toHaveCount(1);
  await expect(lineup.locator("ol .xi-role-badge.keeper")).toHaveCount(1);
  // A reserve dropped on the captain and keeper takes over both roles.
  // A local player: the XI already has four overseas players.
  const reserve = lineup.locator(".xi-reserve-list > li").filter({ hasNotText: "· OS" }).first();
  const reserveName = await reserve.locator("strong").innerText();
  await reserve.dragTo(row);
  const replacement = rows.filter({ hasText: reserveName });
  await expect(replacement.locator(".xi-role-badge")).toHaveCount(2);
  await expect(rows.filter({ hasText: name })).toHaveCount(0);
  await handInSheet(page);
});

test("a human brings on the Impact Player mid-over and chooses who finishes the over", async ({ page }) => {
  await page.goto("/new");
  await page.getByLabel("Match seed", { exact: true }).fill("7");
  await walkOut(page);
  await callToss(page);
  await page.getByRole("button", { name: /^Bowl first/ }).click();
  await handInSheet(page);
  await page.getByRole("button", { name: "Skip", exact: true }).click();
  const auto = page.getByRole("button", { name: /^Auto$/ });
  const impact = page.locator("details.impact-player");
  // Bowl on until a wicket falls mid-over.
  for (let i = 0; i < 400; i++) {
    await expect(auto).toBeVisible({ timeout: 30_000 });
    if ((await impact.count()) && (await impact.locator("summary").getAttribute("title"))?.includes("after the wicket")) break;
    await auto.click();
  }
  await impact.locator("summary").click();
  // Pick the bowler: the one whose leaving interrupts the over.
  const leaves = impact.getByLabel("Leaves the match");
  let bowler = "";
  for (const label of await leaves.locator("option").allInnerTexts()) {
    await leaves.selectOption({ label });
    if ((await impact.locator(".impact-consequence").innerText()).includes("leaves mid-over")) {
      bowler = label.split(" —")[0]!.replace(/ \((c|wk)\)/g, "");
      break;
    }
  }
  expect(bowler).not.toBe("");
  const comingOn = (await impact.getByLabel("Comes on").locator("option:checked").innerText()).split(" —")[0]!;
  await impact.getByRole("button", { name: /^Bring on/ }).click();
  await expect(page.getByRole("heading", { name: "Who finishes the over?" })).toBeVisible();
  const choices = page.getByRole("region", { name: "Choose who finishes the over" });
  await expect(choices.getByRole("button", { name: new RegExp(comingOn) })).toHaveCount(0);
  await expect(choices.getByRole("button", { name: new RegExp(bowler) })).toHaveCount(0);
  await expect(page.locator(".commentary li.substitution")).toContainText(`${comingOn} comes on for ${bowler}`);
  await choices.getByRole("button").first().click();
  // One Impact Player per side.
  await expect(auto).toBeVisible();
  await expect(impact).toHaveCount(0);
});

test("a human can start and accept every decision through to the result", async ({
  page,
}) => {
  test.setTimeout(120_000);
  await page.goto("/new");
  await page.getByLabel("Match seed", { exact: true }).fill("7");
  await page.context().setOffline(true);
  await walkOut(page);
  await expect(page).toHaveURL(/\/match\//);
  await callToss(page);
  await expect(
    page.getByText("won the toss.", { exact: false }).first(),
  ).toBeVisible();
  await expect(
    page.getByRole("heading", { name: "You won the toss." }),
  ).toBeVisible();
  await page.getByRole("button", { name: "Skip", exact: true }).click();
  await page.getByRole("button", { name: /^Auto$/ }).click();
  await handInSheet(page);
  const pitchReport = page.getByRole("region", { name: "Live pitch and weather conditions" });
  const nextAction = page.getByRole("button", { name: /^Auto$/ });
  // The report lives in the pitch view; planning a ball switches back to the ground.
  const pitchView = page.getByRole("button", { name: "Pitch view" });
  for (let decisions = 0; decisions < 4; decisions++) {
    await pitchView.click();
    if (await pitchReport.getByText(/cm avg\. off-pitch movement/).count()) break;
    await expect(nextAction).toBeVisible();
    await nextAction.click();
  }
  await pitchView.click();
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
      name: "Mumbai Indians won 4 wickets (10 balls left)",
      exact: true,
    }),
  ).toBeVisible();
  // Offline, the finished match waits in the outbox; back online, the archive takes it.
  const outbox = () => page.evaluate(() => JSON.parse(localStorage.getItem("cricket-sim.match-outbox.v1") ?? "[]").length as number);
  await expect.poll(outbox).toBe(1);
  const archived = page.waitForResponse((response) => response.url().endsWith("/api/matches"));
  await page.context().setOffline(false);
  expect((await archived).status()).toBe(201);
  await expect.poll(outbox).toBe(0);
});

test("setup fits a tablet without horizontal overflow", async ({ page }) => {
  await page.setViewportSize({ width: 768, height: 1024 });
  await page.goto("/new");
  await page.getByRole("button", { name: "Prepare the wicket" }).click();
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
  await page.getByLabel("Match seed", { exact: true }).fill("2026");
  await page.getByRole("button", { name: "Prepare the wicket" }).click();
  await expect(page.getByRole("heading", { name: "Prepare the wicket." })).toBeVisible();
  await page.getByRole("button", { name: /Roll the strip/ }).click();
  await page.getByLabel("Choose soil and grass mix").selectOption({ label: "Black-clay mix" });
  const pitchMap = page.locator("svg.pitch-workshop-map");
  await pitchMap.focus();
  await pitchMap.press("Enter");
  await expect(pitchMap.locator("ellipse.map-patch")).toHaveCount(1);
  const mapBox = await pitchMap.boundingBox();
  if (!mapBox) throw new Error("Pitch map has no visible bounds");
  // The strip runs top to bottom: drag down its middle.
  await page.mouse.move(mapBox.x + mapBox.width * 0.5, mapBox.y + mapBox.height * 0.3);
  await page.mouse.down();
  await page.mouse.move(mapBox.x + mapBox.width * 0.5, mapBox.y + mapBox.height * 0.7, { steps: 12 });
  await page.mouse.up();
  await expect(pitchMap.locator("ellipse.map-patch").count()).resolves.toBeGreaterThan(12);
  await page.getByRole("button", { name: "Dewy evening" }).click();
  const dewSlider = page.getByRole("slider", { name: "Evening dew" });
  await page.getByText("Fine-tune weather conditions").click();
  await dewSlider.focus();
  await dewSlider.press("End");
  await page.getByRole("button", { name: "Walk out for the toss" }).click();
  await expect(page).toHaveURL(/\/match\//);
  await callToss(page);
  await page.getByRole("button", { name: /^Bat first/ }).click();
  await handInSheet(page);
  await page.getByRole("button", { name: "Pitch view" }).click();
  const pitchReport = page.getByRole("region", { name: "Live pitch and weather conditions" });
  await expect(pitchReport.getByRole("heading", { name: "Black-clay mix" })).toBeVisible();
  await expect(pitchReport).toContainText("No bounce readings yet");
  await expect(pitchReport).toContainText("100% dew setting");
});

for (const choice of ["Bat first", "Bowl first"]) {
  test(`human toss winner can choose ${choice.toLowerCase()}`, async ({
    page,
  }) => {
    await page.goto("/new");
    await page.getByLabel("Match seed", { exact: true }).fill("7");
    await walkOut(page);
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
  await page.route("**/cts_engine_bg.wasm*", (route) =>
    route.fulfill({ status: 503, body: "Unavailable" }),
  );
  await page.goto("/new");
  await expect(
    page.getByRole("heading", { name: "Couldn’t load the match engine." }),
  ).toBeVisible();
  await page.unroute("**/cts_engine_bg.wasm*");
  await page.getByRole("button", { name: "Try again" }).click();
  await expect(
    page.getByRole("heading", { name: "Squad previews" }),
  ).toBeVisible();
});
