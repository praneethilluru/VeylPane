# Security Policy

Please do not report security vulnerabilities in public GitHub issues.

Report them privately through GitHub on the [Security tab](https://github.com/praneethilluru/VeylPane/security) (**Report a vulnerability**), or contact maintainer **Praneeth Reddy Illuru** (`@praneethilluru`). Include your **VeylPane** version (**Settings › About**), Windows version, architecture (`x64` or `x86`), and steps to reproduce.

## Official Downloads
Official builds of **VeylPane** are published only on [GitHub Releases](https://github.com/praneethilluru/VeylPane/releases). Always verify downloads against the matching `.sha256` checksum on the release page. Official VeylPane executables never request administrator privileges on first launch.

## Security Architecture
- **Zero telemetry:** VeylPane collects and sends no usage or file data.
- **Sandboxed shell extensions:** Third-party context menu shell extensions execute out-of-process (`--shell-host`).
- **Scoped persistence:** Optional Explorer replacement, search indexing service (`veylpane-indexd`), and stored SFTP/WebDAV credentials (via Windows Credential Manager, `%APPDATA%\VeylPane\known_hosts`) are strictly opt-in and cleanly removed by **Settings › About › Remove VeylPane from this PC**.
- **Release updates:** Update checks default to disabled until a repository release endpoint is configured and builds are verified before applying updates.
