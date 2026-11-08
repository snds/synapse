// `npm test` runs the page's tests in plain Node. @unicron/ui ships ESM for bundlers: its own
// imports leave off ".js" ("../../lib/utils"), which Node won't resolve. This hook adds the
// extension for relative imports inside @unicron/ui only, so a test can use unicron's real words
// (updateLine, updateWords) rather than a copy. Vite needs none of this.
import { registerHooks } from "node:module";

registerHooks({
  resolve(specifier, context, next) {
    try {
      return next(specifier, context);
    } catch (e) {
      const inUnicron = context.parentURL?.includes("/node_modules/@unicron/ui/");
      if (!inUnicron || !specifier.startsWith(".") || /\.[cm]?js$/.test(specifier)) throw e;
      return next(`${specifier}.js`, context);
    }
  },
});
