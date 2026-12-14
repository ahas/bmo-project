import { useI18n } from "vue-i18n";
import { relayCall } from "bmo-ui/app/domain/relay";
import { useIsland } from "bmo-ui/app/domain/island";

import { Refusal, createProjectApi } from "../domain/api";

import type { RelayOptions } from "bmo-ui/app/domain/relay";
import type { Call } from "../domain/api";
import type { Permission } from "../../shared/types";

// What every project screen holds: the service's calls through the console's relay to this unit alone, and the words
// for what went wrong, put on the console's message pill.

export const SERVICE = "project";

const relay: Call = <T>(path: string, options?: Parameters<Call>[1]) => relayCall<T>(SERVICE, path, options as RelayOptions);

const ORDER: Permission[] = ["read", "edit", "manage", "owner"];

/** Whether `held` reaches `need`. */
export function reaches(held: Permission | undefined, need: Permission): boolean {
  return held !== undefined && ORDER.indexOf(held) >= ORDER.indexOf(need);
}

export function useProject() {
  const { t, te } = useI18n();
  const island = useIsland(t);
  const api = createProjectApi(relay);

  /** Says a failed act on the pill: the act's own words for the code where it has them, else the pack's, else the
   *  service's sentence. */
  function failed(error: unknown, own: Record<string, string> = {}): void {
    const key = error instanceof Refusal ? (own[error.code] ?? `project.code.${error.code}`) : "";
    if (te(key)) {
      island.say({ tone: "error", title: t(key) });
      return;
    }
    island.fail(error, t("project.message.failed"));
  }

  /** Runs `act`, saying a failure; answers whether it went through. */
  async function attempt(act: () => Promise<unknown>, done?: string, own?: Record<string, string>): Promise<boolean> {
    try {
      await act();
      if (done) island.say({ tone: "success", title: done });
      return true;
    } catch (error) {
      failed(error, own);
      return false;
    }
  }

  return { api, failed, attempt };
}
