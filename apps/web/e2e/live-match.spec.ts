import { expect, test } from "@playwright/test";
import type { Page } from "@playwright/test";
import { callToss } from "./toss";

async function watchMatch(page: Page) {
  await page.goto("/new");
  await page.getByLabel("Match seed", { exact: true }).fill("7");
  await page.getByLabel("Your control", { exact: true }).selectOption("ai");
  await page.getByRole("button", { name: "Select playing XIs" }).click();
  await page.getByRole("button", { name: "Continue to preparation" }).click();
  await page.getByRole("button", { name: "Walk out for the toss" }).click();
  await expect(page).toHaveURL(/\/match\//);
}

test("simulate innings stops after the current innings", async ({ page }) => {
  await page.goto("/new");
  await page.getByLabel("Match seed", { exact: true }).fill("7");
  await page.getByRole("button", { name: "Select playing XIs" }).click();
  await page.getByRole("button", { name: "Continue to preparation" }).click();
  await page.getByRole("button", { name: "Walk out for the toss" }).click();
  await callToss(page);
  await page.getByRole("button", { name: /^Bat first/ }).click();
  await expect(page.getByRole("button", { name: "Simulate innings" })).toBeEnabled();
  await page.getByRole("button", { name: "Simulate innings" }).click();
  await expect(
    page.getByRole("status").filter({ hasText: /^↗ Simulated/ }),
  ).toContainText("Innings complete.", { timeout: 30_000 });
  await expect(page.getByRole("link", { name: "Play another match" })).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Simulate to end" })).toBeEnabled();
});

test("AI playback pauses, resumes and skips a resolved ball before batch simulation", async ({
  page,
}) => {
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  await watchMatch(page);
  const ground = page.getByTestId("ground");
  await expect(ground).toHaveAttribute("data-playback", "presenting");
  await expect(ground).toHaveAttribute("data-fielders", "11");
  await expect
    .poll(async () => Number(await ground.getAttribute("data-time")))
    .toBeGreaterThan(0.1);
  await page.getByRole("button", { name: "Ⅱ Pause", exact: true }).click();
  await expect(ground).toHaveAttribute("data-paused", "true");
  const time = await ground.getAttribute("data-time");
  // Observe a real pause across multiple browser frames.
  await page.waitForTimeout(150);
  await expect(ground).toHaveAttribute("data-time", time!);
  await page.getByRole("button", { name: "2×", exact: true }).click();
  await expect(
    page.getByRole("button", { name: "2×", exact: true }),
  ).toHaveAttribute("aria-pressed", "true");
  await page.getByRole("button", { name: "▶ Play", exact: true }).click();
  await expect
    .poll(async () => Number(await ground.getAttribute("data-time")))
    .toBeGreaterThan(Number(time));
  await page.getByRole("button", { name: "Ⅱ Pause", exact: true }).click();
  await page
    .getByRole("button", { name: "Skip this ball", exact: true })
    .click();
  await expect(
    page.getByRole("region", { name: "This over", exact: true }),
  ).toContainText("2");
  await expect(
    page.getByRole("region", { name: "Scoreboard", exact: true }),
  ).toContainText("2/0");
  await expect(
    page.getByRole("region", { name: "Commentary", exact: true }),
  ).toContainText("Lofted drive connects");
  await page
    .getByRole("button", { name: "Simulate to end", exact: true })
    .click();
  await expect(
    page.getByRole("heading", {
      name: "Deccan Thunder won 6 wickets (3 balls left)",
      exact: true,
    }),
  ).toBeVisible();
  await expect(page.getByTestId("match-hash")).toHaveText("1a11e9be84ef496f");
  await expect(
    page.getByRole("status").filter({ hasText: /^↗ Simulated/ }),
  ).toContainText("Match complete");
  expect(errors).toEqual([]);
});

test("reduced motion renders a full match as static trajectories", async ({
  page,
}) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await watchMatch(page);
  // Wickets and milestones still hold play briefly, so a full match takes some seconds.
  await expect(
    page.getByRole("heading", {
      name: "Deccan Thunder won 6 wickets (3 balls left)",
      exact: true,
    }),
  ).toBeVisible({ timeout: 45_000 });
  await expect(page.getByTestId("ground")).toHaveAttribute(
    "data-playback",
    "complete",
  );
  await expect(
    page.getByRole("region", { name: "Match playback" }),
  ).toContainText("Reduced motion");
  await expect(page.getByTestId("match-hash")).toHaveText("1a11e9be84ef496f");
});

test("animated live match fits a tablet and provides an accessible fielder list", async ({
  page,
}) => {
  await page.setViewportSize({ width: 768, height: 1024 });
  await watchMatch(page);
  await page.getByRole("button", { name: "Ⅱ Pause", exact: true }).click();
  expect(
    await page.evaluate(
      () => document.documentElement.scrollWidth <= innerWidth,
    ),
  ).toBe(true);
  await page
    .getByText("Player positions · 11 fielders", { exact: true })
    .click();
  await expect(page.locator(".field-positions li")).toHaveCount(11);
  await expect(page.locator(".field-positions")).toContainText("wicketkeeper");
  await expect(page.locator(".field-positions")).toContainText("bowler");
});

test("a wicket stops play with a highlight banner that Esc dismisses", async ({ page }) => {
  await watchMatch(page);
  await page.getByRole("button", { name: "Skip", exact: true }).click();
  const banner = page.getByTestId("highlight-banner").filter({ hasText: /^WICKET/ });
  await expect(banner).toBeVisible({ timeout: 45_000 });
  await expect(banner.getByRole("heading")).toHaveText(/Bowled|Caught|LBW|Stumped|Run out|Hit wicket/);
  await page.screenshot({ path: "test-results/highlight-wicket.png" });
  await page.keyboard.press("Escape");
  await expect(banner).toHaveCount(0);
});
