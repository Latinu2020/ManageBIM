# Security policy

## Supported versions

Fixes go into the latest stable release and the latest release candidate, both on the [Releases](https://github.com/Latinu2020/ManageBIM/releases) page. Older versions are not updated.

## Reporting a vulnerability

Please do not describe the problem in a public issue. Use [Report a vulnerability](https://github.com/Latinu2020/ManageBIM/security/advisories/new) on GitHub: only the maintainer sees the report. If that page is not available, open an issue that only asks for a private contact, with no details.

Please include:

- the ManageBIM version (**Help › About**) and the operating system;
- what an attacker could do, and the steps to reproduce it;
- a small sample file, if a file causes it. Do not send confidential project models.

You can write in English or Romanian. ManageBIM is maintained by one person, so there is no guaranteed response time.

## What matters most

- files that run code, read or write outside the expected folders, or corrupt memory when they are opened (IFC, NWD, DWG, BIMC, point clouds and the other formats);
- the local MCP connection and the links with the Revit, Navisworks and AutoCAD add-ins;
- the in-app updater and the installer;
- the exported web viewer (`.html`).

A crash with no other effect is an ordinary bug: please use the bug report form.
