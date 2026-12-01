import { inject, reactive } from "vue";

// The console's people directory (bmo-ui's `docs/console-bundles.md`, the people directory): the people of the
// reader's company found by words, and each account drawn by its name. Where the console offers none, an account
// stands as its key and nobody is found.

export interface Person {
  user: string;
  name: string;
  organization: string;
  jobTitle: string;
}

interface Directory {
  search: (words: string) => Person[] | Promise<Person[]>;
  person: (user: string) => Person | null | Promise<Person | null>;
}

/** The key the console offers its people directory under. */
const PEOPLE_KEY = "bmo-console-people";

export function usePeople() {
  const directory = inject<Directory | null>(PEOPLE_KEY, null);
  const names = reactive(new Map<string, string>());

  /** The name an account is drawn by, its key until the directory answers. */
  function nameOf(user: string): string {
    if (!names.has(user)) {
      names.set(user, user);
      if (directory !== null) {
        void Promise.resolve(directory.person(user)).then((person) => {
          if (person !== null) names.set(user, person.name);
        });
      }
    }
    return names.get(user) ?? user;
  }

  async function search(words: string): Promise<Person[]> {
    if (directory === null || words.trim().length === 0) return [];
    return await directory.search(words.trim());
  }

  return { offered: directory !== null, nameOf, search };
}
