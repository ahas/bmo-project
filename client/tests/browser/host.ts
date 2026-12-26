import { join } from "node:path";

import { devHost } from "bmo-ui/bundle/dev-host.js";

import { standIn } from "./stand-in";

// The screens as a browser test reaches them: the bundle's dev host, its relay pointed at the stand-in of the
// project service. `down` ends the dev host with every process it started, and the stand-in.

const DEV_APP = join(import.meta.dirname, "..", "..", "dev-app");

export type Host = Omit<ReturnType<typeof standIn>, "address" | "stop"> & {
  address: string;
  down: () => Promise<void>;
};

/** Starts the stand-in and the dev host relaying to it, and waits until the project screen answers. */
export async function stoodUp(): Promise<Host> {
  const service = standIn();

  return {
    ...service,
    ...(await devHost({
      app: DEV_APP,
      env: { BMO_DEV_PROJECT_ADDRESS: service.address, BMO_DEV_PROJECT_TOKEN: "test-token" },
      base: "/bmo",
      screen: "/project",
      stop: () => service.stop()
    }))
  };
}
