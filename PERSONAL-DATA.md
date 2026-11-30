# Personal data

No personal data stands in this repository: not a person's name, handle or account id, not a mail address,
telephone number, home path under a person's account, host name, domain, device or private network address, and
not a line of an actual project. None of them stands in code, a comment, a document, a test fixture or a commit
message.

## What to write instead

- **A value belongs to the installation that holds it.** An address, a host, a path, a port and a credential are
  read from a settings file or the environment; the code that reads one never carries its value.
- **An example is neutral.** A person is `tester`, an account is a small number such as `2`, a project name is
  written for the test (`Launch`, `Migration`). A sample mail address, telephone number, home path or token is not
  written at all, even with a made-up value.
- **A credential is never committed.** A token, a key and a password are configuration.
