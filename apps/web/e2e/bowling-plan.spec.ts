import { expect, test, type Page } from "@playwright/test";
import { callToss } from "./toss";

/** Win the toss and bowl first. */
async function bowlFirst(page: Page) {
  await callToss(page);
  await page.getByRole("button", { name: /^Bowl first/ }).click();
}

test("a human bowls from named targets with a live planned path and ball tracking", async ({ page }) => {
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  await page.setViewportSize({ width: 1440, height: 1100 });
  await page.goto("/new");
  await page.getByLabel("Match seed", { exact: true }).fill("7");
  await page.getByRole("button", { name: "Select playing XIs" }).click();
  await page.getByRole("button", { name: "Continue to preparation" }).click();
  await page.getByRole("button", { name: "Walk out for the toss" }).click();
  await bowlFirst(page);
  // Before the first ball, while the bowler is chosen, a field is already on the ground.
  await expect(page.getByRole("group", { name: /^Suggested field for the next over/ })).toBeVisible();
  const panel = page.getByRole("region", { name: "Bowling plan" });
  for (let i = 0; i < 10 && !(await panel.isVisible()); i++) {
    const auto = page.getByRole("button", { name: /^Auto/ });
    if ((await auto.isVisible()) && (await auto.isEnabled())) await auto.click();
    await page.waitForTimeout(300);
  }
  await expect(panel).toBeVisible();

  // The field is set on the ground and nowhere else; the Field tab only has the keeper.
  await expect(page.getByRole("group", { name: /^Your field for this ball/ })).toBeVisible();
  await expect(page.getByRole("button", { name: /^Move / })).toHaveCount(9);
  await panel.getByRole("tab", { name: "Field" }).click();
  await expect(panel.getByRole("checkbox", { name: "Keeper up" })).toBeVisible();
  await expect(panel.getByRole("combobox")).toHaveCount(0);
  await expect(panel.getByRole("button", { name: /^Move / })).toHaveCount(0);
  await panel.getByRole("tab", { name: "Delivery" }).click();

  // Named targets, not a free marker: a quick plan fills the controls in.
  await panel.locator(".quick-plan-details > summary").click();
  await panel.getByRole("button", { name: /Wide yorker/ }).click();
  await panel.getByRole("tab", { name: "Length & line" }).click();
  await expect(panel.getByRole("radiogroup", { name: /^Length/ }).getByRole("radio", { name: /^yorker/ })).toHaveAttribute("aria-checked", "true");
  await expect(panel.getByRole("radiogroup", { name: /^Line/ }).getByRole("radio", { name: /^wide outside off/ })).toHaveAttribute("aria-checked", "true");
  await expect(panel.locator(".plan-readout")).toContainText("(yorker)");

  // Changing the length re-plans the path through the engine.
  await panel.getByRole("radiogroup", { name: /^Length/ }).getByRole("radio", { name: /^bouncer/ }).click();
  await expect(panel.locator(".plan-readout")).toContainText("(bouncer)");
  // Whether it counts as a bouncer depends on the striker's height: dig it in
  // until it would pass their shoulder, and the over's bouncer count is shown.
  const warnings = panel.locator(".plan-warnings");
  for (let i = 0; i < 8 && !((await warnings.count()) && (await warnings.textContent())?.includes("bouncers")); i++) {
    await panel.getByRole("button", { name: "Shorter", exact: true }).click();
    await page.waitForTimeout(150);
  }
  await expect(warnings).toContainText("bouncers");
  await panel.getByRole("radio", { name: "Side-on" }).click();
  await expect(panel.getByRole("img", { name: /Planned path, side view/ })).toBeVisible();
  await panel.getByRole("tab", { name: "Delivery" }).click();
  // Effort and crease are dials, operable from the keyboard.
  const effort = panel.getByRole("slider", { name: "Effort" });
  await effort.focus();
  await page.keyboard.press("Home");
  await expect(effort).toHaveAttribute("aria-valuenow", "0.5");
  await page.keyboard.press("End");
  await expect(effort).toHaveAttribute("aria-valuetext", /^everything/);
  const crease = panel.getByRole("slider", { name: /^Crease position/ });
  await crease.focus();
  await page.keyboard.press("Home");
  await expect(crease).toHaveAttribute("aria-valuetext", /^close to the stumps/);
  await panel.getByRole("radio", { name: "Around", exact: true }).click();
  await expect(panel.locator(".plan-summary")).toContainText("around the wicket");

  await page.getByRole("button", { name: "Skip", exact: true }).click();
  await panel.getByRole("button", { name: "Bowl this plan" }).click();
  // The next plan can be compared with the last ball, aimed and bowled.
  await panel.getByRole("tab", { name: "Length & line" }).click();
  await expect(panel.getByRole("switch", { name: /^Compare last ball/ })).toBeChecked();
  await expect(panel.getByRole("img", { name: /with the last ball aimed and bowled/ })).toBeVisible();
  await expect(panel.locator(".compare-readout")).toContainText("Last ball:");
  await panel.getByRole("tab", { name: "Delivery" }).click();
  // The tab the captain was on is kept for the next ball.
  await expect(panel.getByRole("tab", { name: "Delivery" })).toHaveAttribute("aria-selected", "true");

  // The predicted path opens in a full window, against every ball of the over so far.
  await panel.getByRole("tab", { name: "Length & line" }).click();
  await panel.getByRole("button", { name: /Full window/ }).click();
  const full = page.getByRole("dialog", { name: "Predicted path" });
  await expect(full.getByRole("radio", { name: /^This over \(1\)/ })).toHaveAttribute("aria-checked", "true");
  for (const view of ["behind the bowler", "pitch map", "side-on"]) {
    await expect(full.getByRole("img", { name: new RegExp(`earlier balls, ${view} view`) })).toBeVisible();
  }
  await expect(full.locator(".plan-readout")).toContainText(/release \d\.\d\d m/);
  // Focus the first ball to see it aimed, bowled and planned together, then correct the plan.
  await full.getByRole("group", { name: "Balls to compare" }).getByRole("button", { name: /^1 / }).click();
  await expect(full.locator(".compare-readout")).toContainText("This plan");
  // Each ball and the new plan can be switched off; the keeper's view shows the release.
  const strip = full.getByRole("group", { name: "Balls to compare" });
  await strip.getByRole("checkbox", { name: "New plan" }).uncheck();
  await expect(full.locator(".over-tracking-views .track-plan")).toHaveCount(0);
  await strip.getByRole("checkbox", { name: "New plan" }).check();
  await strip.getByRole("button", { name: "Hide all" }).click();
  await expect(strip.getByRole("checkbox", { name: "Show ball 1" })).not.toBeChecked();
  await strip.getByRole("button", { name: "Show all" }).click();
  await expect(strip.getByRole("checkbox", { name: "Show ball 1" })).toBeChecked();
  await full.getByRole("radio", { name: "Keeper's view" }).click();
  await expect(full.getByRole("img", { name: /earlier balls, wicketkeeper's view/ })).toBeVisible();
  await expect(full.locator(".track-release-label").first()).toContainText(/release \d\.\d\d m/);
  const before = await full.locator(".plan-readout").textContent();
  await full.getByRole("button", { name: "Fuller", exact: true }).click();
  await expect(full.locator(".plan-readout")).not.toHaveText(before ?? "");
  await full.getByRole("button", { name: /^Close/ }).click();
  await expect(full).toBeHidden();
  await panel.getByRole("tab", { name: "Delivery" }).click();

  // After the ball, the whole over is tracked together, with each ball a click away.
  await page.getByRole("button", { name: "Ball tracking", exact: true }).click();
  const tracking = page.getByRole("region", { name: "Ball tracking of the over" });
  await expect(tracking).toContainText(/Aimed: seam-up, bouncer.*, wide outside off, around the wicket/);
  await expect(tracking).toContainText("km/h");
  for (const view of ["behind the bowler", "pitch map", "side-on"]) {
    await expect(tracking.getByRole("img", { name: new RegExp(`over 1, ${view} view`) })).toBeVisible();
  }
  await tracking.getByRole("button", { name: "Overview" }).click();
  await expect(tracking).toContainText("Choose a ball to see it bowled against where it was aimed.");
  expect(errors).toEqual([]);
});

test("a field the captain moves is saved and comes back for the same bowler and batter", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/new");
  await page.getByLabel("Match seed", { exact: true }).fill("7");
  await page.getByRole("button", { name: "Select playing XIs" }).click();
  await page.getByRole("button", { name: "Continue to preparation" }).click();
  await page.getByRole("button", { name: "Walk out for the toss" }).click();
  await bowlFirst(page);
  const panel = page.getByRole("region", { name: "Bowling plan" });
  await page.getByRole("button", { name: /^Auto/ }).first().click();
  await expect(panel).toBeVisible();
  await panel.getByRole("tab", { name: "Field" }).click();

  // Move a fielder with the keyboard, then bowl with that field.
  const fielder = page.getByRole("button", { name: /^Move / }).first();
  await fielder.focus();
  await page.keyboard.press("ArrowLeft");
  await expect(panel.locator(".plan-summary")).toContainText("custom");
  await page.getByRole("button", { name: "Skip", exact: true }).click();
  await panel.getByRole("button", { name: "Bowl this plan" }).click();

  // Next ball: whether the strike rotated or not, this bowler's saved field is back.
  await expect(panel.getByRole("button", { name: "Bowl this plan" })).toBeEnabled();
  await expect(panel.getByRole("tab", { name: "Field" })).toHaveAttribute("aria-selected", "true");
  await expect(page.getByRole("group", { name: /^Your field for this ball/ })).toBeVisible();
  await expect(panel.locator(".plan-summary")).toContainText("custom");
  // Saved for this bowler, batter and end, so it survives a reload too.
  const book = await page.evaluate(() => JSON.parse(localStorage.getItem("cricket-sim.field-book.v1") ?? "{}"));
  expect(book.book.entries).toHaveLength(1);
  expect(book.book.entries[0].field.name).toContain("custom");
});
