import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { dirname, join, resolve } from "node:path";
import { type Plugin, defineConfig, runnerImport } from "vite-plus";

const base = "/tools/ritsulint/";
const root = resolve(import.meta.dirname, "tools");
const outDir = resolve(import.meta.dirname, "dist-tools");

/** Write every page as complete HTML. The law pages work without a script. */
function prerender(): Plugin {
  const assets = new Map<string, string>();
  return {
    name: "prerender",
    apply: "build",
    async buildStart() {
      // Only the prerendered footer uses the icon, so no client module brings it in.
      const name = "icon.jpg";
      const source = await readFile(join(root, name));
      this.emitFile({ type: "asset", name, originalFileName: name, source });
    },
    writeBundle(_options, bundle) {
      for (const item of Object.values(bundle)) {
        if (item.type !== "asset") continue;
        for (const source of item.originalFileNames) assets.set(`/${source}`, base + item.fileName);
      }
    },
    closeBundle: {
      order: "post",
      sequential: true,
      async handler() {
        const { module } = await runnerImport<typeof import("./tools/prerender")>("/prerender.tsx", {
          root,
          configFile: false,
          mode: "production",
          logLevel: "error",
          plugins: [react()],
        });
        const template = await readFile(join(outDir, "index.html"), "utf8");
        for (const { file, text } of module.renderFiles(template)) {
          let output = text;
          for (const [source, url] of assets) output = output.replaceAll(`"${source}"`, `"${url}"`);
          await mkdir(dirname(join(outDir, file)), { recursive: true });
          await writeFile(join(outDir, file), output);
        }
      },
    },
  };
}

export default defineConfig({
  root,
  base,
  plugins: [react(), tailwindcss(), prerender()],
  build: { target: "esnext", outDir, emptyOutDir: true, assetsInlineLimit: 0 },
});
