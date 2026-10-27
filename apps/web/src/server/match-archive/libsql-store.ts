import { createClient, type Client, type InValue } from "@libsql/client";
import type { ArchivedMatch, ArchiveQuery, MatchArchiveStore } from "./store";

/** Plain SQL with no SQLite-only features, so another SQL adapter can reuse the schema. */
const SCHEMA = [
  `CREATE TABLE IF NOT EXISTS matches (
    match_id TEXT NOT NULL,
    state_hash TEXT NOT NULL,
    received_at TEXT NOT NULL,
    api_version INTEGER NOT NULL,
    engine_version TEXT NOT NULL,
    model_fingerprint TEXT NOT NULL,
    app_build TEXT NOT NULL,
    wasm_hash TEXT NOT NULL,
    team_a TEXT NOT NULL,
    team_b TEXT NOT NULL,
    result TEXT NOT NULL,
    legal_balls INTEGER NOT NULL,
    save_gzip BLOB NOT NULL,
    PRIMARY KEY (match_id, state_hash)
  )`,
  "CREATE INDEX IF NOT EXISTS matches_by_model ON matches (model_fingerprint, received_at)",
];

/** libSQL: Turso (`libsql://…`), or a local SQLite file (`file:…`) in development. */
export class LibsqlMatchArchiveStore implements MatchArchiveStore {
  private ready: Promise<void> | null = null;

  constructor(private readonly client: Client) {}

  static connect(url: string, authToken?: string): LibsqlMatchArchiveStore {
    return new LibsqlMatchArchiveStore(createClient({ url, authToken }));
  }

  private migrate(): Promise<void> {
    this.ready ??= this.client.batch(SCHEMA, "write").then(
      () => undefined,
      (error: unknown) => {
        this.ready = null;
        throw error;
      },
    );
    return this.ready;
  }

  async insert(match: ArchivedMatch): Promise<boolean> {
    await this.migrate();
    const result = await this.client.execute({
      sql: `INSERT INTO matches (match_id, state_hash, received_at, api_version, engine_version, model_fingerprint,
              app_build, wasm_hash, team_a, team_b, result, legal_balls, save_gzip)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT DO NOTHING`,
      args: [
        match.matchId,
        match.stateHash,
        match.receivedAt,
        match.apiVersion,
        match.engineVersion,
        match.modelFingerprint,
        match.appBuild,
        match.wasmHash,
        match.teams[0],
        match.teams[1],
        match.result,
        match.legalBalls,
        match.saveGzip,
      ],
    });
    return result.rowsAffected > 0;
  }

  async list({ modelFingerprint, after, limit }: ArchiveQuery): Promise<ArchivedMatch[]> {
    await this.migrate();
    const where: string[] = [];
    const args: InValue[] = [];
    if (modelFingerprint !== undefined) {
      where.push("model_fingerprint = ?");
      args.push(modelFingerprint);
    }
    if (after) {
      where.push("(received_at > ? OR (received_at = ? AND match_id > ?))");
      args.push(after.receivedAt, after.receivedAt, after.matchId);
    }
    const result = await this.client.execute({
      sql: `SELECT * FROM matches ${where.length ? `WHERE ${where.join(" AND ")}` : ""} ORDER BY received_at, match_id LIMIT ?`,
      args: [...args, limit],
    });
    return result.rows.map((row) => ({
      matchId: String(row.match_id),
      stateHash: String(row.state_hash),
      receivedAt: String(row.received_at),
      apiVersion: Number(row.api_version),
      engineVersion: String(row.engine_version),
      modelFingerprint: String(row.model_fingerprint),
      appBuild: String(row.app_build),
      wasmHash: String(row.wasm_hash),
      teams: [String(row.team_a), String(row.team_b)],
      result: String(row.result),
      legalBalls: Number(row.legal_balls),
      saveGzip: new Uint8Array(row.save_gzip as ArrayBuffer),
    }));
  }
}
