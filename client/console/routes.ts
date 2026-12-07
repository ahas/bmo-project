import Projects from "../app/pages/project/[[id]].vue";

import "./screens.css";

import type { ConsoleBundleModule } from "bmo-ui/shared/console-manifest";

// The console bundle's module (bmo-ui's `docs/console-bundles.md`): the projects the reader reads beside the chosen
// one's room, under the console's title bar. Both addresses stand on the one screen, kept as the reader moves between
// projects.
const bundle: ConsoleBundleModule = {
  routes: [
    { path: "/project", name: "project", component: Projects, meta: { key: "project", consoleTitleBar: true } },
    { path: "/project/:id", name: "project-one", component: Projects, meta: { key: "project", consoleTitleBar: true } }
  ]
};

export default bundle;
