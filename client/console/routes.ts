import ProjectList from "../app/pages/project/index.vue";
import ProjectOne from "../app/pages/project/[id].vue";

import "./screens.css";

import type { ConsoleBundleModule } from "bmo-ui/shared/console-manifest";

// The console bundle's module (bmo-ui's `docs/console-bundles.md`): the projects the reader reads, and one project
// with its views, under the console's title bar.
const bundle: ConsoleBundleModule = {
  routes: [
    { path: "/project", name: "project", component: ProjectList, meta: { key: "project", consoleTitleBar: true } },
    { path: "/project/:id", name: "project-one", component: ProjectOne, meta: { key: "project-one", consoleTitleBar: true } }
  ]
};

export default bundle;
