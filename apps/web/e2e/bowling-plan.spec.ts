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
  await expect(panel.locator(".plan-warnings")).toContainText("bouncers");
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
  await page.getByRole("button", { name: "Ball tracking", exact: true }).click();
  const tracking = page.getByRole("region", { name: "Ball tracking of the last delivery" });
  await expect(tracking).toContainText("Aimed: seam-up, bouncer, wide outside off, around the wicket");
  await expect(tracking).toContainText("km/h");
  for (const view of ["Side-on", "Pitch map", "Behind the bowler"]) {
    await tracking.getByRole("radio", { name: view }).click();
    await expect(tracking.getByRole("img", { name: /Ball tracking of delivery/ })).toBeVisible();
  }
  expect(errors).toEqual([]);
});

test("a field the captain moves is saved and comes back for the same bowler and batter", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/new");
  await page.getByLabel("Match seed", { exact: true }).fill("7");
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
