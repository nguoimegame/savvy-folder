# Security

If you find a vulnerability, **please do not open a public issue**. [Report it privately on GitHub](https://github.com/nguoimegame/savvy-folder/security/advisories/new) (**Security > Report a vulnerability**).

Include the version, steps to reproduce, and what an attacker could do. Only the latest release gets fixes. This project is maintained by an individual, so there is no promised response time.

Most useful to report:

- A file viewer escaping its sandbox, reaching the network or reading other files.
- A malicious file, archive or file name that runs commands or writes outside the target folder.
- AI access through `sfe mcp` reading outside the allowed folders.
- The app sending data out when the user has not turned that on.
