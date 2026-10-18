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
