# Firefox companion

Underlines the learner's words on any page and collects new ones. They wait in the extension until Sapling's *Garden → Inbox* (`/words/inbox`) files them.

```sh
pnpm extension:build   # -> extension/dist/
pnpm extension:dev     # watch
```

To load it (Firefox 140 or later):

1. Open `about:debugging#/runtime/this-firefox`, choose **Load Temporary Add-on…** and pick `extension/dist/manifest.json`.
2. Open or reload Sapling in a tab, so the word list is cached.
3. On any other page, press the toolbar button to switch underlines on or off.

- A temporary add-on disappears on restart. After a rebuild, press **Reload** on it and reload the Sapling tab.
- If words never arrive, grant the Sapling origins under `about:addons` → Sapling → Permissions.
- It talks to `https://sapling.vanoverloop.xyz` and `http://localhost:5173`. To change that, edit `ORIGINS` in `extension/vite.config.ts` and rebuild.
