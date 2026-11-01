import { expect, type Page } from "@playwright/test";

/**
 * Call the coin in the toss ceremony a human match opens with, wait for it to
 * land, and continue to the match.
 */
export async function callToss(page: Page, call: "Heads" | "Tails" = "Heads") {
  const ceremony = page.getByRole("dialog").filter({ hasText: "BEFORE THE FIRST BALL" });
  await expect(ceremony.getByRole("heading", { name: "Call the toss." })).toBeVisible({ timeout: 30_000 });
  await ceremony.getByRole("button", { name: call, exact: true }).click();
  await ceremony.getByRole("button", { name: /Continue to the match/ }).click();
  await expect(ceremony).toHaveCount(0);
}

/** Under IPL rules setup goes match → pitch; each side names its XI after the toss. */
export async function walkOut(page: Page) {
  await page.getByRole("button", { name: "Prepare the wicket" }).click();
  await page.getByRole("button", { name: "Walk out for the toss" }).click();
}

/** The team sheet dialog that opens once the toss is decided. */
export function teamSheet(page: Page) {
  return page.getByRole("dialog").filter({ hasText: "TEAM SHEET" });
}

/** Hand in the team sheet as it stands (the AI captain's suggestion unless edited). */
export async function handInSheet(page: Page) {
  const sheet = teamSheet(page);
  await expect(sheet).toBeVisible({ timeout: 30_000 });
  await sheet.getByRole("button", { name: /Hand in the team sheet/ }).click();
  await expect(sheet).toHaveCount(0);
}
