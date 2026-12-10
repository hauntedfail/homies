/**
 * Reads every stylesheet under `src/styles` as text.
 *
 * Two properties matter for CI parity:
 * - Line endings are normalised to `\n`, because a Windows checkout produces CRLF while the rules
 *   are asserted with LF-shaped regular expressions.
 * - The styles are read from disk rather than imported, because Vitest stubs CSS imports to an
 *   empty string (including `?raw`).
 *
 * `node:fs` / `node:path` are resolved dynamically so the browser-typed tsconfig stays clean.
 */

interface FsModule {
  readdirSync(dir: string): string[];
  readFileSync(filePath: string, encoding: "utf8"): string;
}

interface PathModule {
  join(...parts: string[]): string;
  resolve(...parts: string[]): string;
}

function moduleName(name: string): string {
  return ["node", name].join(":");
}

async function nodeModules(): Promise<{ fs: FsModule; path: PathModule }> {
  const fs = (await import(/* @vite-ignore */ moduleName("fs"))) as FsModule;
  const path = (await import(/* @vite-ignore */ moduleName("path"))) as PathModule;
  return { fs, path };
}

function runDir(): string {
  return (globalThis as { process?: { cwd?: () => string } }).process?.cwd?.() ?? ".";
}

/** Every stylesheet in `src/styles`, keyed by file name, with LF line endings. */
export async function readStyleSheets(dir = runDir()): Promise<Record<string, string>> {
  const { fs, path } = await nodeModules();
  const root = path.resolve(dir, "src/styles");
  const out: Record<string, string> = {};
  for (const name of fs.readdirSync(root)) {
    if (!name.endsWith(".css")) continue;
    out[name] = fs.readFileSync(path.join(root, name), "utf8").replace(/\r\n/g, "\n");
  }
  return out;
}

/** One stylesheet by file name, normalised the same way. Returns `""` when absent. */
export async function readStyleSheet(name: string, dir?: string): Promise<string> {
  return (await readStyleSheets(dir))[name] ?? "";
}
