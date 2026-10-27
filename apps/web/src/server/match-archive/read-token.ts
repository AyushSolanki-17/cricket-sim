import { createHash, timingSafeEqual } from "node:crypto";

/** Whether an `Authorization` header carries `Bearer <token>`, compared in constant time. */
export function hasReadToken(header: string | null, token: string): boolean {
  const presented = header?.startsWith("Bearer ") ? header.slice("Bearer ".length) : "";
  const digest = (value: string) => createHash("sha256").update(value).digest();
  return presented.length > 0 && timingSafeEqual(digest(presented), digest(token));
}
